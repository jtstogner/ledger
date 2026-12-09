use crate::LedgerStorage;
use chrono::{Datelike, NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, AccountSubtype, AccountType, JournalEntry, LedgerError, LedgerResult,
    NewJournalEntryInput, NewJournalLineInput,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitLineInput {
    pub category_account_id: String,
    pub description: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSplitTransactionInput {
    pub entry_date: String,
    pub payee: String,
    pub memo: String,
    pub direction: String, // "OUTFLOW" (expense split) | "INFLOW" (income/paycheck split)
    pub payment_account_id: String,
    pub splits: Vec<SplitLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarScheduledItem {
    pub day: u32,
    pub date: String,
    pub item_kind: String, // "RECURRING" | "OPEN_BILL" | "OPEN_INVOICE"
    pub title: String,
    pub direction: String, // "INFLOW" | "OUTFLOW"
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillCalendarDay {
    pub day: u32,
    pub date: String,
    pub inflow_cents: i64,
    pub outflow_cents: i64,
    pub net_change_cents: i64,
    pub projected_cash_cents: i64,
    pub items: Vec<CalendarScheduledItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillCalendarReport {
    pub year: i32,
    pub month: u32,
    pub month_label: String,
    pub starting_cash_cents: i64,
    pub total_scheduled_inflow_cents: i64,
    pub total_scheduled_outflow_cents: i64,
    pub projected_ending_cash_cents: i64,
    pub days: Vec<BillCalendarDay>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvestmentHolding {
    pub id: String,
    pub account_id: Option<String>,
    pub account_name: Option<String>,
    pub symbol: String,
    pub name: String,
    pub asset_class: String,
    pub shares_micros: i64,
    pub cost_basis_cents: i64,
    pub current_price_cents: i64,
    pub manual_value_cents: i64,
    pub market_value_cents: i64,
    pub unrealized_gain_cents: i64,
    pub last_updated_date: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertInvestmentHoldingInput {
    pub id: Option<String>,
    pub account_id: Option<String>,
    pub symbol: String,
    pub name: String,
    pub asset_class: String,
    pub shares_micros: i64,
    pub cost_basis_cents: i64,
    pub current_price_cents: i64,
    pub manual_value_cents: i64,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetWorthSnapshot {
    pub snapshot_date: String,
    pub total_assets_cents: i64,
    pub total_liabilities_cents: i64,
    pub investment_value_cents: i64,
    pub net_worth_cents: i64,
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(30)
}

impl LedgerStorage {
    // =========================================================================
    // 1. Personal & Business Quick Split Transactions
    // =========================================================================

    pub fn create_split_transaction(
        &mut self,
        input: CreateSplitTransactionInput,
    ) -> LedgerResult<JournalEntry> {
        validate_iso_date(&input.entry_date)?;
        if input.splits.is_empty() {
            return Err(LedgerError::Validation(
                "Split transaction requires at least one category split line".to_string(),
            ));
        }

        let is_inflow = input.direction.trim().eq_ignore_ascii_case("INFLOW");
        let mut total_cents = 0i64;
        let mut lines = Vec::new();

        for s in &input.splits {
            if s.amount_cents <= 0 {
                return Err(LedgerError::Validation(
                    "Each split amount must be greater than $0.00".to_string(),
                ));
            }
            total_cents += s.amount_cents;
            let desc = if s.description.trim().is_empty() {
                format!("{} (Split)", input.payee.trim())
            } else {
                s.description.trim().to_string()
            };
            lines.push(NewJournalLineInput {
                account_id: s.category_account_id.clone(),
                description: desc,
                debit_cents: if is_inflow { 0 } else { s.amount_cents },
                credit_cents: if is_inflow { s.amount_cents } else { 0 },
            });
        }

        let summary_desc = if input.memo.trim().is_empty() {
            format!("{} ({} splits)", input.payee.trim(), input.splits.len())
        } else {
            format!("{} — {}", input.payee.trim(), input.memo.trim())
        };

        // Payment account offset line
        lines.insert(
            0,
            NewJournalLineInput {
                account_id: input.payment_account_id,
                description: summary_desc.clone(),
                debit_cents: if is_inflow { total_cents } else { 0 },
                credit_cents: if is_inflow { 0 } else { total_cents },
            },
        );

        self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.entry_date,
            memo: summary_desc,
            post_immediately: true,
            source_type: Some("SPLIT_TRANSACTION".to_string()),
            lines,
        })
    }

    // =========================================================================
    // 2. Bills & Subscriptions Monthly Calendar with Daily Cash Projection
    // =========================================================================

    pub fn get_bill_calendar(&self, year: i32, month: u32) -> LedgerResult<BillCalendarReport> {
        let m = month.clamp(1, 12);
        let max_days = days_in_month(year, m);
        let month_start = format!("{:04}-{:02}-01", year, m);
        let month_end = format!("{:04}-{:02}-{:02}", year, m, max_days);
        let month_label = NaiveDate::from_ymd_opt(year, m, 1)
            .map(|d| d.format("%B %Y").to_string())
            .unwrap_or_else(|| format!("{:04}-{:02}", year, m));

        // Current liquid Bank cash
        let accounts = self.list_accounts_with_balances(false, None)?;
        let starting_cash_cents: i64 = accounts
            .iter()
            .filter(|a| a.account.account_subtype == AccountSubtype::Bank)
            .map(|a| a.balance_cents)
            .sum();

        let bank_and_cc_ids: std::collections::HashSet<String> = accounts
            .iter()
            .filter(|a| {
                matches!(
                    a.account.account_subtype,
                    AccountSubtype::Bank | AccountSubtype::CreditCard
                )
            })
            .map(|a| a.account.id.clone())
            .collect();
        let rev_ids: std::collections::HashSet<String> = accounts
            .iter()
            .filter(|a| a.account.account_type == AccountType::Revenue)
            .map(|a| a.account.id.clone())
            .collect();

        let mut day_items: Vec<Vec<CalendarScheduledItem>> = vec![Vec::new(); (max_days + 1) as usize];

        // A. Open Vendor Bills due this month
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT bill_number, vendor_name, due_date, balance_due_cents
             FROM vendor_bills
             WHERE status IN ('OPEN', 'PARTIAL')
               AND balance_due_cents > 0
               AND due_date >= ?1 AND due_date <= ?2",
        ) {
            if let Ok(rows) = stmt.query_map(params![month_start, month_end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            }) {
                for (num, vendor, due, bal) in rows.flatten() {
                    if let Ok(nd) = NaiveDate::parse_from_str(&due, "%Y-%m-%d") {
                        let d = nd.day().min(max_days) as usize;
                        day_items[d].push(CalendarScheduledItem {
                            day: d as u32,
                            date: due,
                            item_kind: "OPEN_BILL".to_string(),
                            title: format!("{} ({})", vendor, num),
                            direction: "OUTFLOW".to_string(),
                            amount_cents: bal,
                        });
                    }
                }
            }
        }

        // B. Open Customer Invoices due this month
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT invoice_number, customer_name, due_date, balance_due_cents
             FROM invoices
             WHERE status IN ('OPEN', 'PARTIAL')
               AND balance_due_cents > 0
               AND due_date >= ?1 AND due_date <= ?2",
        ) {
            if let Ok(rows) = stmt.query_map(params![month_start, month_end], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            }) {
                for (num, cust, due, bal) in rows.flatten() {
                    if let Ok(nd) = NaiveDate::parse_from_str(&due, "%Y-%m-%d") {
                        let d = nd.day().min(max_days) as usize;
                        day_items[d].push(CalendarScheduledItem {
                            day: d as u32,
                            date: due,
                            item_kind: "OPEN_INVOICE".to_string(),
                            title: format!("{} ({})", cust, num),
                            direction: "INFLOW".to_string(),
                            amount_cents: bal,
                        });
                    }
                }
            }
        }

        // C. Active Memorized / Recurring Transactions projected onto matching day(s) of the month
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT name, frequency, next_due_date, lines_json
             FROM memorized_transactions WHERE is_active = 1",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            }) {
                for (name, freq, next_due, lines_json) in rows.flatten() {
                    let parsed_lines: Vec<NewJournalLineInput> =
                        serde_json::from_str(&lines_json).unwrap_or_default();
                    if parsed_lines.is_empty() {
                        continue;
                    }
                    // Determine amount & direction
                    let mut inflow_hint = false;
                    let mut bank_net = 0i64;
                    let mut total_dr = 0i64;
                    for l in &parsed_lines {
                        total_dr += l.debit_cents;
                        if bank_and_cc_ids.contains(&l.account_id) {
                            bank_net += l.debit_cents - l.credit_cents;
                        }
                        if rev_ids.contains(&l.account_id) && l.credit_cents > 0 {
                            inflow_hint = true;
                        }
                    }
                    let amount_cents = bank_net.abs().max(total_dr);
                    if amount_cents <= 0 {
                        continue;
                    }
                    let direction = if bank_net > 0 || inflow_hint {
                        "INFLOW"
                    } else {
                        "OUTFLOW"
                    };

                    let anchor = NaiveDate::parse_from_str(&next_due, "%Y-%m-%d")
                        .unwrap_or_else(|_| Utc::now().date_naive());
                    let anchor_day = anchor.day().min(max_days);
                    let freq_up = freq.to_uppercase();

                    let mut target_days = Vec::new();
                    if freq_up == "WEEKLY" {
                        let mut cur = anchor_day;
                        while cur > 7 {
                            cur -= 7;
                        }
                        while cur <= max_days {
                            target_days.push(cur);
                            cur += 7;
                        }
                    } else if freq_up == "BIWEEKLY" || freq_up == "BI-WEEKLY" {
                        let mut cur = anchor_day;
                        while cur > 14 {
                            cur -= 14;
                        }
                        while cur <= max_days {
                            target_days.push(cur);
                            cur += 14;
                        }
                    } else if freq_up == "QUARTERLY" || freq_up == "ANNUAL" {
                        if anchor.year() == year && anchor.month() == m {
                            target_days.push(anchor_day);
                        }
                    } else {
                        // MONTHLY (default)
                        target_days.push(anchor_day);
                    }

                    for d in target_days {
                        let date_str = format!("{:04}-{:02}-{:02}", year, m, d);
                        day_items[d as usize].push(CalendarScheduledItem {
                            day: d,
                            date: date_str,
                            item_kind: "RECURRING".to_string(),
                            title: name.clone(),
                            direction: direction.to_string(),
                            amount_cents,
                        });
                    }
                }
            }
        }

        let mut running_cash = starting_cash_cents;
        let mut total_inflow = 0i64;
        let mut total_outflow = 0i64;
        let mut days = Vec::with_capacity(max_days as usize);

        for d in 1..=max_days {
            let items = std::mem::take(&mut day_items[d as usize]);
            let inflow: i64 = items
                .iter()
                .filter(|it| it.direction == "INFLOW")
                .map(|it| it.amount_cents)
                .sum();
            let outflow: i64 = items
                .iter()
                .filter(|it| it.direction == "OUTFLOW")
                .map(|it| it.amount_cents)
                .sum();
            let net = inflow - outflow;
            running_cash += net;
            total_inflow += inflow;
            total_outflow += outflow;
            days.push(BillCalendarDay {
                day: d,
                date: format!("{:04}-{:02}-{:02}", year, m, d),
                inflow_cents: inflow,
                outflow_cents: outflow,
                net_change_cents: net,
                projected_cash_cents: running_cash,
                items,
            });
        }

        Ok(BillCalendarReport {
            year,
            month: m,
            month_label,
            starting_cash_cents,
            total_scheduled_inflow_cents: total_inflow,
            total_scheduled_outflow_cents: total_outflow,
            projected_ending_cash_cents: running_cash,
            days,
        })
    }

    // =========================================================================
    // 3. Investments & Net Worth History Tracker
    // =========================================================================

    pub fn list_investment_holdings(&self) -> LedgerResult<Vec<InvestmentHolding>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT h.id, h.account_id, a.name, h.symbol, h.name, h.asset_class,
                        h.shares_micros, h.cost_basis_cents, h.current_price_cents,
                        h.manual_value_cents, h.last_updated_date, h.notes, h.created_at
                 FROM investment_holdings h
                 LEFT JOIN accounts a ON a.id = h.account_id
                 ORDER BY h.asset_class ASC, h.symbol ASC, h.name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                let shares_micros: i64 = r.get(6)?;
                let cost_basis_cents: i64 = r.get(7)?;
                let current_price_cents: i64 = r.get(8)?;
                let manual_value_cents: i64 = r.get(9)?;
                let computed = if manual_value_cents > 0 {
                    manual_value_cents
                } else {
                    ((shares_micros as i128 * current_price_cents as i128) / 1_000_000i128) as i64
                };
                Ok(InvestmentHolding {
                    id: r.get(0)?,
                    account_id: r.get(1)?,
                    account_name: r.get(2)?,
                    symbol: r.get(3)?,
                    name: r.get(4)?,
                    asset_class: r.get(5)?,
                    shares_micros,
                    cost_basis_cents,
                    current_price_cents,
                    manual_value_cents,
                    market_value_cents: computed,
                    unrealized_gain_cents: computed - cost_basis_cents,
                    last_updated_date: r.get(10)?,
                    notes: r.get(11)?,
                    created_at: r.get(12)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_investment_holding(
        &mut self,
        input: UpsertInvestmentHoldingInput,
    ) -> LedgerResult<InvestmentHolding> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Holding name cannot be empty".to_string(),
            ));
        }
        let id = input
            .id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let now = Utc::now().to_rfc3339();
        let acct_id = input.account_id.filter(|s| !s.trim().is_empty());

        self.sqlite
            .execute(
                "INSERT INTO investment_holdings (
                    id, account_id, symbol, name, asset_class, shares_micros,
                    cost_basis_cents, current_price_cents, manual_value_cents,
                    last_updated_date, notes, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET
                   account_id = excluded.account_id,
                   symbol = excluded.symbol,
                   name = excluded.name,
                   asset_class = excluded.asset_class,
                   shares_micros = excluded.shares_micros,
                   cost_basis_cents = excluded.cost_basis_cents,
                   current_price_cents = excluded.current_price_cents,
                   manual_value_cents = excluded.manual_value_cents,
                   last_updated_date = excluded.last_updated_date,
                   notes = excluded.notes",
                params![
                    id,
                    acct_id,
                    input.symbol.trim().to_uppercase(),
                    name,
                    if input.asset_class.trim().is_empty() {
                        "EQUITY"
                    } else {
                        input.asset_class.trim()
                    },
                    input.shares_micros,
                    input.cost_basis_cents,
                    input.current_price_cents,
                    input.manual_value_cents,
                    today,
                    input.notes.trim(),
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_investment_holdings()?
            .into_iter()
            .find(|h| h.id == id)
            .ok_or_else(|| LedgerError::NotFound("Investment holding missing after save".to_string()))
    }

    pub fn delete_investment_holding(&mut self, id: &str) -> LedgerResult<()> {
        self.sqlite
            .execute("DELETE FROM investment_holdings WHERE id = ?1", params![id])
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn record_net_worth_snapshot(&mut self, snapshot_date: &str) -> LedgerResult<NetWorthSnapshot> {
        validate_iso_date(snapshot_date)?;
        let accounts = self.list_accounts_with_balances(false, Some(snapshot_date))?;
        let total_assets_cents: i64 = accounts
            .iter()
            .filter(|a| a.account.account_type == AccountType::Asset)
            .map(|a| a.balance_cents)
            .sum();
        let total_liabilities_cents: i64 = accounts
            .iter()
            .filter(|a| a.account.account_type == AccountType::Liability)
            .map(|a| a.balance_cents)
            .sum();
        let holdings = self.list_investment_holdings()?;
        let investment_value_cents: i64 = holdings.iter().map(|h| h.market_value_cents).sum();
        let net_worth_cents = total_assets_cents + investment_value_cents - total_liabilities_cents;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO net_worth_snapshots (
                    id, snapshot_date, total_assets_cents, total_liabilities_cents,
                    investment_value_cents, net_worth_cents, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(snapshot_date) DO UPDATE SET
                   total_assets_cents = excluded.total_assets_cents,
                   total_liabilities_cents = excluded.total_liabilities_cents,
                   investment_value_cents = excluded.investment_value_cents,
                   net_worth_cents = excluded.net_worth_cents",
                params![
                    id,
                    snapshot_date,
                    total_assets_cents,
                    total_liabilities_cents,
                    investment_value_cents,
                    net_worth_cents,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(NetWorthSnapshot {
            snapshot_date: snapshot_date.to_string(),
            total_assets_cents,
            total_liabilities_cents,
            investment_value_cents,
            net_worth_cents,
        })
    }

    pub fn get_net_worth_history(&self, months: usize) -> LedgerResult<Vec<NetWorthSnapshot>> {
        let m_count = months.clamp(2, 24);
        let today = Utc::now().date_naive();
        let holdings = self.list_investment_holdings()?;
        let inv_val: i64 = holdings.iter().map(|h| h.market_value_cents).sum();

        let mut stored_map = std::collections::HashMap::new();
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT snapshot_date, total_assets_cents, total_liabilities_cents, investment_value_cents, net_worth_cents
             FROM net_worth_snapshots",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok(NetWorthSnapshot {
                    snapshot_date: r.get(0)?,
                    total_assets_cents: r.get(1)?,
                    total_liabilities_cents: r.get(2)?,
                    investment_value_cents: r.get(3)?,
                    net_worth_cents: r.get(4)?,
                })
            }) {
                for s in rows.flatten() {
                    stored_map.insert(s.snapshot_date.clone(), s);
                }
            }
        }

        let mut out = Vec::new();
        for offset in (0..m_count).rev() {
            let mut y = today.year();
            let mut m = today.month() as i32 - offset as i32;
            while m <= 0 {
                m += 12;
                y -= 1;
            }
            let as_of = if offset == 0 {
                today.format("%Y-%m-%d").to_string()
            } else {
                let dmax = days_in_month(y, m as u32);
                format!("{:04}-{:02}-{:02}", y, m, dmax)
            };

            if let Some(snap) = stored_map.get(&as_of) {
                out.push(snap.clone());
            } else {
                let accts = self.list_accounts_with_balances(false, Some(&as_of))?;
                let assets: i64 = accts
                    .iter()
                    .filter(|a| a.account.account_type == AccountType::Asset)
                    .map(|a| a.balance_cents)
                    .sum();
                let liab: i64 = accts
                    .iter()
                    .filter(|a| a.account.account_type == AccountType::Liability)
                    .map(|a| a.balance_cents)
                    .sum();
                out.push(NetWorthSnapshot {
                    snapshot_date: as_of,
                    total_assets_cents: assets,
                    total_liabilities_cents: liab,
                    investment_value_cents: inv_val,
                    net_worth_cents: assets + inv_val - liab,
                });
            }
        }

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    #[test]
    fn test_personal_split_calendar_and_investments_net_worth() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Personal Wealth".to_string(),
                legal_name: "Personal Wealth".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::PersonalFinance,
                seed_sample_data: true,
            })
            .unwrap();

        let accts = storage.list_accounts_with_balances(false, None).unwrap();
        let checking_id = accts
            .iter()
            .find(|a| a.account.account_subtype == AccountSubtype::Bank)
            .unwrap()
            .account
            .id
            .clone();
        let exp_accts: Vec<_> = accts
            .iter()
            .filter(|a| a.account.account_type == AccountType::Expense)
            .collect();
        assert!(exp_accts.len() >= 2);

        let split_je = storage
            .create_split_transaction(CreateSplitTransactionInput {
                entry_date: Utc::now().format("%Y-%m-%d").to_string(),
                payee: "Costco Wholesale".to_string(),
                memo: "Weekly run".to_string(),
                direction: "OUTFLOW".to_string(),
                payment_account_id: checking_id,
                splits: vec![
                    SplitLineInput {
                        category_account_id: exp_accts[0].account.id.clone(),
                        description: "Groceries".to_string(),
                        amount_cents: 8_500,
                    },
                    SplitLineInput {
                        category_account_id: exp_accts[1].account.id.clone(),
                        description: "Household supplies".to_string(),
                        amount_cents: 3_500,
                    },
                ],
            })
            .unwrap();
        assert_eq!(split_je.lines.len(), 3);
        assert_eq!(split_je.total_debit_cents, 12_000);

        let now = Utc::now().date_naive();
        let cal = storage.get_bill_calendar(now.year(), now.month()).unwrap();
        assert!(!cal.days.is_empty());

        let holding = storage
            .upsert_investment_holding(UpsertInvestmentHoldingInput {
                id: None,
                account_id: None,
                symbol: "VTI".to_string(),
                name: "Vanguard Total Stock Market ETF".to_string(),
                asset_class: "EQUITY".to_string(),
                shares_micros: 100_000_000, // 100 shares
                cost_basis_cents: 2_200_000,
                current_price_cents: 28_500,
                manual_value_cents: 0,
                notes: "Taxable brokerage".to_string(),
            })
            .unwrap();
        assert_eq!(holding.market_value_cents, 2_850_000);
        assert_eq!(holding.unrealized_gain_cents, 650_000);

        let snap = storage
            .record_net_worth_snapshot(&now.format("%Y-%m-%d").to_string())
            .unwrap();
        assert!(snap.investment_value_cents == 2_850_000);

        let history = storage.get_net_worth_history(6).unwrap();
        assert_eq!(history.len(), 6);
    }
}
