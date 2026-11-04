use crate::LedgerStorage;
use chrono::{Datelike, NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, AccountSubtype, AccountType, AccountingBasis, BalanceSheetReport,
    CashFlowReport, LedgerError, LedgerResult, NormalBalance, ProfitAndLossReport, ReportEngine,
    StatementAccountRow,
};
use rusqlite::params;
use std::str::FromStr;
use std::time::Instant;

struct RawAccountActivity {
    id: String,
    code: String,
    name: String,
    account_type: AccountType,
    account_subtype: AccountSubtype,
    normal_balance: NormalBalance,
    parent_id: Option<String>,
    debit_cents: i64,
    credit_cents: i64,
}

impl LedgerStorage {
    /// Generates a Profit & Loss (Income Statement) report across `[start_date, end_date]`
    /// using either `ReportEngine::Sqlite` or `ReportEngine::DuckDb` and `AccountingBasis::Accrual` or `AccountingBasis::Cash`.
    pub fn get_profit_and_loss(
        &self,
        start_date: &str,
        end_date: &str,
        basis: AccountingBasis,
        engine: ReportEngine,
    ) -> LedgerResult<ProfitAndLossReport> {
        let start = if start_date.trim().is_empty() {
            "2026-01-01".to_string()
        } else {
            validate_iso_date(start_date)?;
            start_date.trim().to_string()
        };
        let end = if end_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(end_date)?;
            end_date.trim().to_string()
        };

        if engine == ReportEngine::DuckDb {
            self.sync_sqlite_to_duckdb()?;
        }

        let timer = Instant::now();
        let activities = self.query_period_activity(&start, &end, basis, engine)?;

        let mut income_rows = Vec::new();
        let mut cogs_rows = Vec::new();
        let mut expense_rows = Vec::new();
        let mut other_income_rows = Vec::new();
        let mut other_expense_rows = Vec::new();

        for act in activities {
            if act.account_type != AccountType::Revenue && act.account_type != AccountType::Expense
            {
                continue;
            }
            let amount_cents = act
                .normal_balance
                .compute_balance(act.debit_cents, act.credit_cents);
            if amount_cents == 0 {
                continue;
            }

            let row = StatementAccountRow {
                account_id: act.id,
                account_code: act.code,
                account_name: act.name,
                account_type: act.account_type,
                account_subtype: act.account_subtype,
                parent_id: act.parent_id,
                amount_cents,
                pct_of_income_bps: 0,
            };

            match act.account_subtype {
                AccountSubtype::Income => income_rows.push(row),
                AccountSubtype::CostOfGoodsSold => cogs_rows.push(row),
                AccountSubtype::Expense => expense_rows.push(row),
                AccountSubtype::OtherIncome => other_income_rows.push(row),
                AccountSubtype::OtherExpense => other_expense_rows.push(row),
                _ => {
                    if act.account_type == AccountType::Revenue {
                        income_rows.push(row);
                    } else {
                        expense_rows.push(row);
                    }
                }
            }
        }

        let total_income_cents: i64 = income_rows.iter().map(|r| r.amount_cents).sum();
        let total_cogs_cents: i64 = cogs_rows.iter().map(|r| r.amount_cents).sum();
        let gross_profit_cents = total_income_cents - total_cogs_cents;
        let total_expense_cents: i64 = expense_rows.iter().map(|r| r.amount_cents).sum();
        let net_ordinary_income_cents = gross_profit_cents - total_expense_cents;
        let total_other_income_cents: i64 = other_income_rows.iter().map(|r| r.amount_cents).sum();
        let total_other_expense_cents: i64 =
            other_expense_rows.iter().map(|r| r.amount_cents).sum();
        let net_other_income_cents = total_other_income_cents - total_other_expense_cents;
        let net_income_cents = net_ordinary_income_cents + net_other_income_cents;

        let compute_bps = |amt: i64| -> i64 {
            if total_income_cents == 0 {
                0
            } else {
                (amt * 10_000) / total_income_cents
            }
        };

        for r in &mut income_rows {
            r.pct_of_income_bps = compute_bps(r.amount_cents);
        }
        for r in &mut cogs_rows {
            r.pct_of_income_bps = compute_bps(r.amount_cents);
        }
        for r in &mut expense_rows {
            r.pct_of_income_bps = compute_bps(r.amount_cents);
        }
        for r in &mut other_income_rows {
            r.pct_of_income_bps = compute_bps(r.amount_cents);
        }
        for r in &mut other_expense_rows {
            r.pct_of_income_bps = compute_bps(r.amount_cents);
        }

        let execution_time_us = timer.elapsed().as_micros() as u64;

        Ok(ProfitAndLossReport {
            engine,
            basis,
            start_date: start,
            end_date: end,
            execution_time_us,
            income_rows,
            total_income_cents,
            cogs_rows,
            total_cogs_cents,
            gross_profit_cents,
            expense_rows,
            total_expense_cents,
            net_ordinary_income_cents,
            other_income_rows,
            total_other_income_cents,
            other_expense_rows,
            total_other_expense_cents,
            net_other_income_cents,
            net_income_cents,
        })
    }

    /// Generates a Balance Sheet report as of `as_of_date` with QuickBooks-standard
    /// dynamic Retained Earnings & current-fiscal-year Net Income roll-in.
    pub fn get_balance_sheet(
        &self,
        as_of_date: &str,
        basis: AccountingBasis,
        engine: ReportEngine,
    ) -> LedgerResult<BalanceSheetReport> {
        let end = if as_of_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(as_of_date)?;
            as_of_date.trim().to_string()
        };

        let parsed_end = validate_iso_date(&end)?;
        let fy_start_month = self
            .get_company_metadata()?
            .map(|m| m.fiscal_year_start_month.clamp(1, 12) as u32)
            .unwrap_or(1);

        let fy_year = if parsed_end.month() >= fy_start_month {
            parsed_end.year()
        } else {
            parsed_end.year() - 1
        };
        let fy_start_date = NaiveDate::from_ymd_opt(fy_year, fy_start_month, 1)
            .unwrap_or(parsed_end)
            .format("%Y-%m-%d")
            .to_string();
        let prior_fy_end_date = NaiveDate::from_ymd_opt(fy_year, fy_start_month, 1)
            .and_then(|d| d.pred_opt())
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| "0000-01-01".to_string());

        if engine == ReportEngine::DuckDb {
            self.sync_sqlite_to_duckdb()?;
        }

        let timer = Instant::now();

        // 1. Cumulative balances from inception through `end`
        let cumulative = self.query_period_activity("0000-01-01", &end, basis, engine)?;

        // 2. Prior fiscal years' net income (before fy_start_date)
        let prior_activities =
            self.query_period_activity("0000-01-01", &prior_fy_end_date, basis, engine)?;
        let mut prior_retained_earnings_cents = 0i64;
        for act in prior_activities {
            match act.account_type {
                AccountType::Revenue => {
                    prior_retained_earnings_cents += act
                        .normal_balance
                        .compute_balance(act.debit_cents, act.credit_cents);
                }
                AccountType::Expense => {
                    prior_retained_earnings_cents -= act
                        .normal_balance
                        .compute_balance(act.debit_cents, act.credit_cents);
                }
                _ => {}
            }
        }

        // 3. Current fiscal year-to-date net income ([fy_start_date, end])
        let ytd_activities =
            self.query_period_activity(&fy_start_date, &end, basis, engine)?;
        let mut net_income_ytd_cents = 0i64;
        for act in ytd_activities {
            match act.account_type {
                AccountType::Revenue => {
                    net_income_ytd_cents += act
                        .normal_balance
                        .compute_balance(act.debit_cents, act.credit_cents);
                }
                AccountType::Expense => {
                    net_income_ytd_cents -= act
                        .normal_balance
                        .compute_balance(act.debit_cents, act.credit_cents);
                }
                _ => {}
            }
        }

        let mut current_asset_rows = Vec::new();
        let mut fixed_asset_rows = Vec::new();
        let mut other_asset_rows = Vec::new();
        let mut current_liability_rows = Vec::new();
        let mut long_term_liability_rows = Vec::new();
        let mut equity_rows = Vec::new();

        for act in cumulative {
            let amount_cents = act
                .normal_balance
                .compute_balance(act.debit_cents, act.credit_cents);
            if amount_cents == 0 {
                continue;
            }

            let row = StatementAccountRow {
                account_id: act.id,
                account_code: act.code,
                account_name: act.name,
                account_type: act.account_type,
                account_subtype: act.account_subtype,
                parent_id: act.parent_id,
                amount_cents,
                pct_of_income_bps: 0,
            };

            match act.account_type {
                AccountType::Asset => match act.account_subtype {
                    AccountSubtype::FixedAsset => fixed_asset_rows.push(row),
                    AccountSubtype::OtherAsset => other_asset_rows.push(row),
                    _ => current_asset_rows.push(row),
                },
                AccountType::Liability => match act.account_subtype {
                    AccountSubtype::LongTermLiability => long_term_liability_rows.push(row),
                    _ => current_liability_rows.push(row),
                },
                AccountType::Equity => equity_rows.push(row),
                _ => {}
            }
        }

        let total_current_assets_cents: i64 =
            current_asset_rows.iter().map(|r| r.amount_cents).sum();
        let total_fixed_assets_cents: i64 = fixed_asset_rows.iter().map(|r| r.amount_cents).sum();
        let total_other_assets_cents: i64 = other_asset_rows.iter().map(|r| r.amount_cents).sum();
        let total_assets_cents =
            total_current_assets_cents + total_fixed_assets_cents + total_other_assets_cents;

        let total_current_liabilities_cents: i64 =
            current_liability_rows.iter().map(|r| r.amount_cents).sum();
        let total_long_term_liabilities_cents: i64 = long_term_liability_rows
            .iter()
            .map(|r| r.amount_cents)
            .sum();
        let total_liabilities_cents =
            total_current_liabilities_cents + total_long_term_liabilities_cents;

        let posted_equity_cents: i64 = equity_rows.iter().map(|r| r.amount_cents).sum();
        let total_equity_cents =
            posted_equity_cents + prior_retained_earnings_cents + net_income_ytd_cents;
        let total_liabilities_and_equity_cents = total_liabilities_cents + total_equity_cents;

        let execution_time_us = timer.elapsed().as_micros() as u64;

        Ok(BalanceSheetReport {
            engine,
            basis,
            as_of_date: end,
            execution_time_us,
            current_asset_rows,
            total_current_assets_cents,
            fixed_asset_rows,
            total_fixed_assets_cents,
            other_asset_rows,
            total_other_assets_cents,
            total_assets_cents,
            current_liability_rows,
            total_current_liabilities_cents,
            long_term_liability_rows,
            total_long_term_liabilities_cents,
            total_liabilities_cents,
            equity_rows,
            prior_retained_earnings_cents,
            net_income_ytd_cents,
            total_equity_cents,
            total_liabilities_and_equity_cents,
            is_balanced: total_assets_cents == total_liabilities_and_equity_cents,
        })
    }

    /// Generates an Indirect-Method Statement of Cash Flows across `[start_date, end_date]`
    /// using either SQLite or DuckDB.
    pub fn get_cash_flow_statement(
        &self,
        start_date: &str,
        end_date: &str,
        engine: ReportEngine,
    ) -> LedgerResult<CashFlowReport> {
        let start = if start_date.trim().is_empty() {
            "2026-01-01".to_string()
        } else {
            validate_iso_date(start_date)?;
            start_date.trim().to_string()
        };
        let end = if end_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(end_date)?;
            end_date.trim().to_string()
        };

        let parsed_start = validate_iso_date(&start)?;
        let prior_date = parsed_start
            .pred_opt()
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| "0000-01-01".to_string());

        if engine == ReportEngine::DuckDb {
            self.sync_sqlite_to_duckdb()?;
        }

        let timer = Instant::now();

        let period_activities =
            self.query_period_activity(&start, &end, AccountingBasis::Accrual, engine)?;
        let prior_activities = self.query_period_activity(
            "0000-01-01",
            &prior_date,
            AccountingBasis::Accrual,
            engine,
        )?;

        let mut beginning_cash_cents = 0i64;
        for act in prior_activities {
            if act.account_subtype == AccountSubtype::Bank {
                beginning_cash_cents += act
                    .normal_balance
                    .compute_balance(act.debit_cents, act.credit_cents);
            }
        }

        let mut net_income_cents = 0i64;
        let mut period_cash_delta_cents = 0i64;
        let mut operating_adjustments = Vec::new();
        let mut investing_activities = Vec::new();
        let mut financing_activities = Vec::new();

        for act in period_activities {
            let net_normal_change = act
                .normal_balance
                .compute_balance(act.debit_cents, act.credit_cents);
            if net_normal_change == 0 {
                continue;
            }

            match act.account_type {
                AccountType::Revenue => {
                    net_income_cents += net_normal_change;
                }
                AccountType::Expense => {
                    net_income_cents -= net_normal_change;
                }
                AccountType::Asset => match act.account_subtype {
                    AccountSubtype::Bank => {
                        period_cash_delta_cents += net_normal_change;
                    }
                    AccountSubtype::AccountsReceivable
                    | AccountSubtype::OtherCurrentAsset
                    | AccountSubtype::Inventory => {
                        // Increase in non-cash working capital asset reduces cash (-net_normal_change)
                        operating_adjustments.push(StatementAccountRow {
                            account_id: act.id,
                            account_code: act.code,
                            account_name: act.name,
                            account_type: act.account_type,
                            account_subtype: act.account_subtype,
                            parent_id: act.parent_id,
                            amount_cents: -net_normal_change,
                            pct_of_income_bps: 0,
                        });
                    }
                    AccountSubtype::FixedAsset | AccountSubtype::OtherAsset => {
                        // Accumulated depreciation (contra-asset) is an operating non-cash adjustment if code == 1590 / name contains Depreciation
                        if act.name.to_lowercase().contains("depreciation") {
                            operating_adjustments.push(StatementAccountRow {
                                account_id: act.id,
                                account_code: act.code,
                                account_name: act.name,
                                account_type: act.account_type,
                                account_subtype: act.account_subtype,
                                parent_id: act.parent_id,
                                amount_cents: -net_normal_change,
                                pct_of_income_bps: 0,
                            });
                        } else {
                            investing_activities.push(StatementAccountRow {
                                account_id: act.id,
                                account_code: act.code,
                                account_name: act.name,
                                account_type: act.account_type,
                                account_subtype: act.account_subtype,
                                parent_id: act.parent_id,
                                amount_cents: -net_normal_change,
                                pct_of_income_bps: 0,
                            });
                        }
                    }
                    _ => {}
                },
                AccountType::Liability => match act.account_subtype {
                    AccountSubtype::AccountsPayable
                    | AccountSubtype::CreditCard
                    | AccountSubtype::OtherCurrentLiability => {
                        // Increase in current liability increases operating cash (+net_normal_change)
                        operating_adjustments.push(StatementAccountRow {
                            account_id: act.id,
                            account_code: act.code,
                            account_name: act.name,
                            account_type: act.account_type,
                            account_subtype: act.account_subtype,
                            parent_id: act.parent_id,
                            amount_cents: net_normal_change,
                            pct_of_income_bps: 0,
                        });
                    }
                    AccountSubtype::LongTermLiability => {
                        financing_activities.push(StatementAccountRow {
                            account_id: act.id,
                            account_code: act.code,
                            account_name: act.name,
                            account_type: act.account_type,
                            account_subtype: act.account_subtype,
                            parent_id: act.parent_id,
                            amount_cents: net_normal_change,
                            pct_of_income_bps: 0,
                        });
                    }
                    _ => {}
                },
                AccountType::Equity => {
                    financing_activities.push(StatementAccountRow {
                        account_id: act.id,
                        account_code: act.code,
                        account_name: act.name,
                        account_type: act.account_type,
                        account_subtype: act.account_subtype,
                        parent_id: act.parent_id,
                        amount_cents: net_normal_change,
                        pct_of_income_bps: 0,
                    });
                }
            }
        }

        let op_adj_total: i64 = operating_adjustments.iter().map(|r| r.amount_cents).sum();
        let net_cash_from_operating_cents = net_income_cents + op_adj_total;
        let net_cash_from_investing_cents: i64 =
            investing_activities.iter().map(|r| r.amount_cents).sum();
        let net_cash_from_financing_cents: i64 =
            financing_activities.iter().map(|r| r.amount_cents).sum();
        let net_cash_change_cents = net_cash_from_operating_cents
            + net_cash_from_investing_cents
            + net_cash_from_financing_cents;
        let ending_cash_cents = beginning_cash_cents + period_cash_delta_cents;

        let execution_time_us = timer.elapsed().as_micros() as u64;

        Ok(CashFlowReport {
            engine,
            start_date: start,
            end_date: end,
            execution_time_us,
            net_income_cents,
            operating_adjustments,
            net_cash_from_operating_cents,
            investing_activities,
            net_cash_from_investing_cents,
            financing_activities,
            net_cash_from_financing_cents,
            net_cash_change_cents,
            beginning_cash_cents,
            ending_cash_cents,
        })
    }

    fn query_period_activity(
        &self,
        start_date: &str,
        end_date: &str,
        basis: AccountingBasis,
        engine: ReportEngine,
    ) -> LedgerResult<Vec<RawAccountActivity>> {
        let cash_only = basis == AccountingBasis::Cash;

        match engine {
            ReportEngine::Sqlite => {
                let sql = "
                    SELECT
                        a.id,
                        a.code,
                        a.name,
                        a.account_type,
                        a.account_subtype,
                        a.normal_balance,
                        a.parent_id,
                        COALESCE(SUM(CASE
                            WHEN je.status = 'POSTED'
                             AND je.entry_date >= ?1
                             AND je.entry_date <= ?2
                             AND (?3 = 0 OR je.source_type NOT IN ('INVOICE', 'BILL'))
                            THEN jl.debit_cents ELSE 0 END), 0) AS debits,
                        COALESCE(SUM(CASE
                            WHEN je.status = 'POSTED'
                             AND je.entry_date >= ?1
                             AND je.entry_date <= ?2
                             AND (?3 = 0 OR je.source_type NOT IN ('INVOICE', 'BILL'))
                            THEN jl.credit_cents ELSE 0 END), 0) AS credits
                    FROM accounts a
                    LEFT JOIN journal_lines jl ON jl.account_id = a.id
                    LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
                    GROUP BY a.id
                    ORDER BY a.code ASC
                ";

                let mut stmt = self
                    .sqlite
                    .prepare(sql)
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;

                let rows = stmt
                    .query_map(
                        params![start_date, end_date, if cash_only { 1 } else { 0 }],
                        |row| {
                            let account_type_str: String = row.get(3)?;
                            let account_subtype_str: String = row.get(4)?;
                            let normal_balance_str: String = row.get(5)?;
                            let account_type = AccountType::from_str(&account_type_str)
                                .unwrap_or(AccountType::Asset);
                            let account_subtype = AccountSubtype::from_str(&account_subtype_str)
                                .unwrap_or(AccountSubtype::Bank);
                            let normal_balance = NormalBalance::from_str(&normal_balance_str)
                                .unwrap_or_else(|_| account_type.normal_balance());

                            Ok(RawAccountActivity {
                                id: row.get(0)?,
                                code: row.get(1)?,
                                name: row.get(2)?,
                                account_type,
                                account_subtype,
                                normal_balance,
                                parent_id: row.get(6)?,
                                debit_cents: row.get(7)?,
                                credit_cents: row.get(8)?,
                            })
                        },
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;

                let mut out = Vec::new();
                for r in rows {
                    out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
                }
                Ok(out)
            }
            ReportEngine::DuckDb => {
                let sql = if cash_only {
                    "
                    SELECT
                        a.id,
                        a.code,
                        a.name,
                        a.account_type,
                        a.account_subtype,
                        a.normal_balance,
                        a.parent_id,
                        CAST(COALESCE(SUM(jl.debit_cents) FILTER (WHERE je.status = 'POSTED' AND je.entry_date >= ? AND je.entry_date <= ? AND je.source_type NOT IN ('INVOICE', 'BILL')), 0) AS BIGINT) AS debits,
                        CAST(COALESCE(SUM(jl.credit_cents) FILTER (WHERE je.status = 'POSTED' AND je.entry_date >= ? AND je.entry_date <= ? AND je.source_type NOT IN ('INVOICE', 'BILL')), 0) AS BIGINT) AS credits
                    FROM accounts a
                    LEFT JOIN journal_lines jl ON jl.account_id = a.id
                    LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
                    GROUP BY a.id, a.code, a.name, a.account_type, a.account_subtype, a.normal_balance, a.parent_id
                    ORDER BY a.code ASC
                    "
                } else {
                    "
                    SELECT
                        a.id,
                        a.code,
                        a.name,
                        a.account_type,
                        a.account_subtype,
                        a.normal_balance,
                        a.parent_id,
                        CAST(COALESCE(SUM(jl.debit_cents) FILTER (WHERE je.status = 'POSTED' AND je.entry_date >= ? AND je.entry_date <= ?), 0) AS BIGINT) AS debits,
                        CAST(COALESCE(SUM(jl.credit_cents) FILTER (WHERE je.status = 'POSTED' AND je.entry_date >= ? AND je.entry_date <= ?), 0) AS BIGINT) AS credits
                    FROM accounts a
                    LEFT JOIN journal_lines jl ON jl.account_id = a.id
                    LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
                    GROUP BY a.id, a.code, a.name, a.account_type, a.account_subtype, a.normal_balance, a.parent_id
                    ORDER BY a.code ASC
                    "
                };

                let mut stmt = self
                    .duckdb
                    .prepare(sql)
                    .map_err(|e| LedgerError::Storage(format!("DuckDB prepare failed: {}", e)))?;

                let rows = stmt
                    .query_map(
                        duckdb::params![start_date, end_date, start_date, end_date],
                        |row| {
                            let account_type_str: String = row.get(3)?;
                            let account_subtype_str: String = row.get(4)?;
                            let normal_balance_str: String = row.get(5)?;
                            let account_type = AccountType::from_str(&account_type_str)
                                .unwrap_or(AccountType::Asset);
                            let account_subtype = AccountSubtype::from_str(&account_subtype_str)
                                .unwrap_or(AccountSubtype::Bank);
                            let normal_balance = NormalBalance::from_str(&normal_balance_str)
                                .unwrap_or_else(|_| account_type.normal_balance());

                            Ok(RawAccountActivity {
                                id: row.get(0)?,
                                code: row.get(1)?,
                                name: row.get(2)?,
                                account_type,
                                account_subtype,
                                normal_balance,
                                parent_id: row.get(6)?,
                                debit_cents: row.get(7)?,
                                credit_cents: row.get(8)?,
                            })
                        },
                    )
                    .map_err(|e| LedgerError::Storage(format!("DuckDB query failed: {}", e)))?;

                let mut out = Vec::new();
                for r in rows {
                    out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
                }
                Ok(out)
            }
        }
    }
}

