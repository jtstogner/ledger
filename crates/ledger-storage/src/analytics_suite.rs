use crate::LedgerStorage;
use chrono::{Datelike, Duration, NaiveDate, Utc};
use ledger_core::{DocumentAttachment, LedgerError, LedgerResult};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

fn hash_pin(pin: &str) -> String {
    let salted = format!("ledger-applock-v1::{pin}");
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for b in salted.as_bytes() {
        h1 ^= *b as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 = h2.wrapping_mul(0x100000001b3);
        h2 ^= (*b as u64).rotate_left(5);
    }
    format!("{h1:016x}{h2:016x}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashFlowEvent {
    pub date: String,
    pub label: String,
    pub source_type: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashFlowForecastPoint {
    pub date: String,
    pub balance_cents: i64,
    pub inflow_cents: i64,
    pub outflow_cents: i64,
    pub event_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashFlowForecastReport {
    pub horizon_days: i64,
    pub starting_cash_cents: i64,
    pub ending_cash_cents: i64,
    pub lowest_balance_cents: i64,
    pub lowest_balance_date: String,
    pub total_inflows_cents: i64,
    pub total_outflows_cents: i64,
    pub cash_dip_warning: bool,
    pub points: Vec<CashFlowForecastPoint>,
    pub events: Vec<CashFlowEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialGoal {
    pub id: String,
    pub name: String,
    pub goal_type: String,
    pub target_cents: i64,
    pub current_cents: i64,
    pub linked_account_id: Option<String>,
    pub linked_account_name: Option<String>,
    pub monthly_contribution_cents: i64,
    pub interest_rate_bps: i64,
    pub target_date: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertFinancialGoalInput {
    pub id: Option<String>,
    pub name: String,
    pub goal_type: String,
    pub target_cents: i64,
    pub current_cents: i64,
    pub linked_account_id: Option<String>,
    pub monthly_contribution_cents: i64,
    pub interest_rate_bps: i64,
    pub target_date: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtAccountPlanItem {
    pub name: String,
    pub balance_cents: i64,
    pub apr_bps: i64,
    pub min_payment_cents: i64,
    pub payoff_month: usize,
    pub interest_paid_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtPayoffSimulation {
    pub strategy: String,
    pub extra_monthly_cents: i64,
    pub total_debt_cents: i64,
    pub months_to_debt_free: usize,
    pub total_interest_cents: i64,
    pub alternate_strategy_interest_cents: i64,
    pub interest_saved_cents: i64,
    pub items: Vec<DebtAccountPlanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartAlert {
    pub id: String,
    pub severity: String,
    pub category: String,
    pub title: String,
    pub detail: String,
    pub action_tab: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionTag {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub tag: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagUsageSummary {
    pub tag: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaggedEntrySummary {
    pub entity_type: String,
    pub entity_id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub memo: String,
    pub amount_cents: i64,
    pub tags: Vec<String>,
}

fn step_memorized_date(cur: NaiveDate, frequency: &str) -> NaiveDate {
    match frequency.trim().to_uppercase().as_str() {
        "WEEKLY" => cur + Duration::days(7),
        "BIWEEKLY" => cur + Duration::days(14),
        "QUARTERLY" => {
            let mut m = cur.month() + 3;
            let mut y = cur.year();
            while m > 12 {
                m -= 12;
                y += 1;
            }
            NaiveDate::from_ymd_opt(y, m, cur.day().min(28)).unwrap_or(cur + Duration::days(90))
        }
        "ANNUALLY" | "YEARLY" => {
            NaiveDate::from_ymd_opt(cur.year() + 1, cur.month(), cur.day().min(28))
                .unwrap_or(cur + Duration::days(365))
        }
        _ => {
            let mut m = cur.month() + 1;
            let mut y = cur.year();
            if m > 12 {
                m = 1;
                y += 1;
            }
            NaiveDate::from_ymd_opt(y, m, cur.day().min(28)).unwrap_or(cur + Duration::days(30))
        }
    }
}

fn simulate_payoff(
    debts: &[(String, i64, i64, i64)],
    extra_monthly_cents: i64,
    avalanchesort: bool,
) -> (usize, i64, Vec<DebtAccountPlanItem>) {
    if debts.is_empty() {
        return (0, 0, Vec::new());
    }
    let mut order: Vec<usize> = (0..debts.len()).collect();
    if avalanchesort {
        order.sort_by(|&a, &b| debts[b].2.cmp(&debts[a].2).then(debts[a].1.cmp(&debts[b].1)));
    } else {
        order.sort_by(|&a, &b| debts[a].1.cmp(&debts[b].1).then(debts[b].2.cmp(&debts[a].2)));
    }

    let mut balances: Vec<i64> = debts.iter().map(|d| d.1).collect();
    let mut interest_acc: Vec<i64> = vec![0; debts.len()];
    let mut payoff_months: Vec<usize> = vec![0; debts.len()];
    let mut month = 0usize;

    while month < 360 && balances.iter().any(|&b| b > 0) {
        month += 1;
        for i in 0..debts.len() {
            if balances[i] <= 0 {
                continue;
            }
            let monthly_interest =
                ((balances[i] as i128 * debts[i].2 as i128) / 120_000) as i64;
            let int_c = monthly_interest.max(0);
            balances[i] += int_c;
            interest_acc[i] += int_c;
        }

        let mut snowball_pool = extra_monthly_cents.max(0);
        for &idx in &order {
            if balances[idx] <= 0 {
                snowball_pool += debts[idx].3;
                continue;
            }
            let min_pay = debts[idx].3.min(balances[idx]);
            balances[idx] -= min_pay;
            if balances[idx] == 0 && payoff_months[idx] == 0 {
                payoff_months[idx] = month;
            }
        }

        for &idx in &order {
            if snowball_pool <= 0 {
                break;
            }
            if balances[idx] <= 0 {
                continue;
            }
            let pay = snowball_pool.min(balances[idx]);
            balances[idx] -= pay;
            snowball_pool -= pay;
            if balances[idx] == 0 && payoff_months[idx] == 0 {
                payoff_months[idx] = month;
            }
        }
    }

    let total_interest: i64 = interest_acc.iter().sum();
    let mut items = Vec::with_capacity(debts.len());
    for &idx in &order {
        items.push(DebtAccountPlanItem {
            name: debts[idx].0.clone(),
            balance_cents: debts[idx].1,
            apr_bps: debts[idx].2,
            min_payment_cents: debts[idx].3,
            payoff_month: if payoff_months[idx] == 0 {
                month
            } else {
                payoff_months[idx]
            },
            interest_paid_cents: interest_acc[idx],
        });
    }
    (month, total_interest, items)
}

impl LedgerStorage {
    pub fn get_cash_flow_forecast(&self, days: i64) -> LedgerResult<CashFlowForecastReport> {
        let horizon_days = days.clamp(7, 365);
        let today = Utc::now().date_naive();
        let end_date = today + Duration::days(horizon_days);
        let today_str = today.format("%Y-%m-%d").to_string();
        let end_str = end_date.format("%Y-%m-%d").to_string();

        let accounts = self.list_accounts_with_balances(false, None)?;
        let starting_cash_cents: i64 = accounts
            .iter()
            .filter(|a| a.account.account_subtype == ledger_core::AccountSubtype::Bank)
            .map(|a| a.balance_cents)
            .sum();

        let mut events: Vec<CashFlowEvent> = Vec::new();

        // 1. Open AR Invoices expected cash inflows
        let mut inv_stmt = self
            .sqlite
            .prepare(
                "SELECT invoice_number, customer_name, due_date, balance_due_cents
                 FROM invoices
                 WHERE status IN ('OPEN', 'PARTIAL') AND balance_due_cents > 0",
            )
            .map_err(db_err)?;
        let inv_rows = inv_stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })
            .map_err(db_err)?;
        for r in inv_rows {
            let (num, cust, due, bal) = r.map_err(db_err)?;
            let eff_date = if due <= today_str {
                today_str.clone()
            } else {
                due
            };
            if eff_date <= end_str {
                events.push(CashFlowEvent {
                    date: eff_date,
                    label: format!("Invoice {num} ({cust})"),
                    source_type: "INVOICE".into(),
                    amount_cents: bal,
                });
            }
        }
        drop(inv_stmt);

        // 2. Open Vendor Bills expected cash outflows
        let mut bill_stmt = self
            .sqlite
            .prepare(
                "SELECT bill_number, vendor_name, due_date, balance_due_cents
                 FROM vendor_bills
                 WHERE status IN ('OPEN', 'PARTIAL') AND balance_due_cents > 0",
            )
            .map_err(db_err)?;
        let bill_rows = bill_stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })
            .map_err(db_err)?;
        for r in bill_rows {
            let (num, vend, due, bal) = r.map_err(db_err)?;
            let eff_date = if due <= today_str {
                today_str.clone()
            } else {
                due
            };
            if eff_date <= end_str {
                events.push(CashFlowEvent {
                    date: eff_date,
                    label: format!("Bill {num} ({vend})"),
                    source_type: "BILL".into(),
                    amount_cents: -bal,
                });
            }
        }
        drop(bill_stmt);

        // 3. Active Memorized Transactions projected forward
        for mem in self.list_memorized_transactions()? {
            if !mem.is_active || mem.total_amount_cents <= 0 {
                continue;
            }
            let (name, freq, next_due, stype, amt) = (
                mem.name,
                mem.frequency,
                mem.next_due_date,
                mem.source_type,
                mem.total_amount_cents,
            );
            let mut cur = NaiveDate::parse_from_str(&next_due, "%Y-%m-%d").unwrap_or(today);
            while cur < today {
                let advanced = step_memorized_date(cur, &freq);
                if advanced <= cur {
                    break;
                }
                cur = advanced;
            }
            let is_inflow = stype.contains("INCOME")
                || stype.contains("INVOICE")
                || stype.contains("DEPOSIT")
                || stype.contains("RECEIPT");
            let signed = if is_inflow { amt } else { -amt };
            let mut guard = 0usize;
            while cur <= end_date && guard < 60 {
                events.push(CashFlowEvent {
                    date: cur.format("%Y-%m-%d").to_string(),
                    label: format!("Recurring: {name}"),
                    source_type: "RECURRING".into(),
                    amount_cents: signed,
                });
                let next = step_memorized_date(cur, &freq);
                if next <= cur {
                    break;
                }
                cur = next;
                guard += 1;
            }
        }

        events.sort_by(|a, b| a.date.cmp(&b.date).then(a.label.cmp(&b.label)));

        let mut by_date: HashMap<String, (i64, i64, usize)> = HashMap::new();
        let mut total_inflows_cents = 0i64;
        let mut total_outflows_cents = 0i64;
        for ev in &events {
            let entry = by_date.entry(ev.date.clone()).or_insert((0, 0, 0));
            if ev.amount_cents >= 0 {
                entry.0 += ev.amount_cents;
                total_inflows_cents += ev.amount_cents;
            } else {
                entry.1 += ev.amount_cents.abs();
                total_outflows_cents += ev.amount_cents.abs();
            }
            entry.2 += 1;
        }

        let mut points = Vec::new();
        let mut running = starting_cash_cents;
        let mut lowest_balance_cents = starting_cash_cents;
        let mut lowest_balance_date = today_str.clone();

        for d in 0..=horizon_days {
            let cur_d = (today + Duration::days(d)).format("%Y-%m-%d").to_string();
            let (inc, out, ev_cnt) = by_date.get(&cur_d).copied().unwrap_or((0, 0, 0));
            running += inc - out;
            if running < lowest_balance_cents {
                lowest_balance_cents = running;
                lowest_balance_date = cur_d.clone();
            }
            // Emit points on day 0, final day, every 5th day, or any day with cash events
            if d == 0 || d == horizon_days || d % 5 == 0 || ev_cnt > 0 {
                points.push(CashFlowForecastPoint {
                    date: cur_d,
                    balance_cents: running,
                    inflow_cents: inc,
                    outflow_cents: out,
                    event_count: ev_cnt,
                });
            }
        }

        Ok(CashFlowForecastReport {
            horizon_days,
            starting_cash_cents,
            ending_cash_cents: running,
            lowest_balance_cents,
            lowest_balance_date,
            total_inflows_cents,
            total_outflows_cents,
            cash_dip_warning: lowest_balance_cents < 0,
            points,
            events,
        })
    }

    pub fn list_financial_goals(&self) -> LedgerResult<Vec<FinancialGoal>> {
        let mut bal_by_acct: HashMap<String, (String, i64)> = HashMap::new();
        for a in self.list_accounts_with_balances(false, None)? {
            bal_by_acct.insert(a.account.id.clone(), (a.account.name.clone(), a.balance_cents));
        }

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, goal_type, target_cents, current_cents, linked_account_id,
                        monthly_contribution_cents, interest_rate_bps, target_date, notes, created_at
                 FROM financial_goals
                 ORDER BY goal_type ASC, created_at ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                let linked_id: Option<String> = r.get(5)?;
                let manual_cur: i64 = r.get(4)?;
                let (linked_name, synced_cur) = match &linked_id {
                    Some(lid) => match bal_by_acct.get(lid) {
                        Some((nm, bal)) => (Some(nm.clone()), *bal),
                        None => (None, manual_cur),
                    },
                    None => (None, manual_cur),
                };
                Ok(FinancialGoal {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    goal_type: r.get(2)?,
                    target_cents: r.get(3)?,
                    current_cents: synced_cur,
                    linked_account_id: linked_id,
                    linked_account_name: linked_name,
                    monthly_contribution_cents: r.get(6)?,
                    interest_rate_bps: r.get(7)?,
                    target_date: r.get(8)?,
                    notes: r.get(9)?,
                    created_at: r.get(10)?,
                })
            })
            .map_err(db_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_err)
    }

    pub fn upsert_financial_goal(
        &mut self,
        input: UpsertFinancialGoalInput,
    ) -> LedgerResult<FinancialGoal> {
        if input.name.trim().is_empty() {
            return Err(LedgerError::Validation("Goal name is required".into()));
        }
        let gtype = if input.goal_type.trim().eq_ignore_ascii_case("DEBT") {
            "DEBT"
        } else {
            "SAVINGS"
        };
        let linked = input
            .linked_account_id
            .filter(|s| !s.trim().is_empty());
        let now = Utc::now().to_rfc3339();
        let goal_id = if let Some(eid) = input.id.filter(|s| !s.trim().is_empty()) {
            self.sqlite
                .execute(
                    "UPDATE financial_goals
                     SET name = ?1, goal_type = ?2, target_cents = ?3, current_cents = ?4,
                         linked_account_id = ?5, monthly_contribution_cents = ?6,
                         interest_rate_bps = ?7, target_date = ?8, notes = ?9
                     WHERE id = ?10",
                    params![
                        input.name.trim(),
                        gtype,
                        input.target_cents.max(0),
                        input.current_cents.max(0),
                        linked,
                        input.monthly_contribution_cents.max(0),
                        input.interest_rate_bps.max(0),
                        input.target_date.trim(),
                        input.notes.trim(),
                        eid
                    ],
                )
                .map_err(db_err)?;
            eid
        } else {
            let id = Uuid::new_v4().to_string();
            self.sqlite
                .execute(
                    "INSERT INTO financial_goals (
                        id, name, goal_type, target_cents, current_cents, linked_account_id,
                        monthly_contribution_cents, interest_rate_bps, target_date, notes, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        id,
                        input.name.trim(),
                        gtype,
                        input.target_cents.max(0),
                        input.current_cents.max(0),
                        linked,
                        input.monthly_contribution_cents.max(0),
                        input.interest_rate_bps.max(0),
                        input.target_date.trim(),
                        input.notes.trim(),
                        now
                    ],
                )
                .map_err(db_err)?;
            id
        };

        self.list_financial_goals()?
            .into_iter()
            .find(|g| g.id == goal_id)
            .ok_or_else(|| LedgerError::NotFound("Goal missing after save".into()))
    }

    pub fn delete_financial_goal(&mut self, id: &str) -> LedgerResult<()> {
        self.sqlite
            .execute("DELETE FROM financial_goals WHERE id = ?1", params![id])
            .map_err(db_err)?;
        Ok(())
    }

    pub fn calculate_debt_payoff_plan(
        &self,
        extra_monthly_cents: i64,
        strategy: &str,
    ) -> LedgerResult<DebtPayoffSimulation> {
        let mut debts: Vec<(String, i64, i64, i64)> = Vec::new();
        let goals = self.list_financial_goals()?;
        let mut covered_accounts: HashMap<String, bool> = HashMap::new();

        for g in &goals {
            if g.goal_type == "DEBT" && g.current_cents > 0 {
                if let Some(ref lid) = g.linked_account_id {
                    covered_accounts.insert(lid.clone(), true);
                }
                let apr = if g.interest_rate_bps > 0 {
                    g.interest_rate_bps
                } else {
                    1899
                };
                let min_pay = if g.monthly_contribution_cents > 0 {
                    g.monthly_contribution_cents
                } else {
                    ((g.current_cents * 3) / 100).max(2_500)
                };
                debts.push((g.name.clone(), g.current_cents, apr, min_pay));
            }
        }

        for a in self.list_accounts_with_balances(false, None)? {
            if !a.account.is_active || a.balance_cents <= 0 {
                continue;
            }
            if covered_accounts.contains_key(&a.account.id) {
                continue;
            }
            let apr = match a.account.account_subtype {
                ledger_core::AccountSubtype::CreditCard => 1999,
                ledger_core::AccountSubtype::LongTermLiability => 650,
                _ => continue,
            };
            let min_pay = ((a.balance_cents * 3) / 100).max(2_500);
            debts.push((a.account.name, a.balance_cents, apr, min_pay));
        }

        let is_avalanche = strategy.trim().eq_ignore_ascii_case("AVALANCHE");
        let total_debt_cents: i64 = debts.iter().map(|d| d.1).sum();
        let (months_sel, int_sel, items) =
            simulate_payoff(&debts, extra_monthly_cents, is_avalanche);
        let (_, int_alt, _) = simulate_payoff(&debts, extra_monthly_cents, !is_avalanche);

        Ok(DebtPayoffSimulation {
            strategy: if is_avalanche {
                "AVALANCHE".into()
            } else {
                "SNOWBALL".into()
            },
            extra_monthly_cents: extra_monthly_cents.max(0),
            total_debt_cents,
            months_to_debt_free: months_sel,
            total_interest_cents: int_sel,
            alternate_strategy_interest_cents: int_alt,
            interest_saved_cents: int_alt - int_sel,
            items,
        })
    }

    pub fn get_smart_alerts(&self) -> LedgerResult<Vec<SmartAlert>> {
        let mut alerts = Vec::new();
        let today = Utc::now().date_naive();
        let today_str = today.format("%Y-%m-%d").to_string();
        let week_ahead = (today + Duration::days(7)).format("%Y-%m-%d").to_string();

        // 1. Unreviewed Bank Feeds
        let unreviewed: i64 = self
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM bank_feed_items WHERE status = 'FOR_REVIEW'",
                [],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if unreviewed > 0 {
            alerts.push(SmartAlert {
                id: "bank_feed_review".into(),
                severity: "INFO".into(),
                category: "Bank Feeds".into(),
                title: format!("{unreviewed} downloaded bank transaction(s) awaiting review"),
                detail: "Accept or auto-match downloaded Bank Feed items to keep cash up to date."
                    .into(),
                action_tab: "BANKING".into(),
            });
        }

        // 2. Overdue Invoices
        let (overdue_cnt, overdue_cents): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(balance_due_cents), 0)
                 FROM invoices
                 WHERE status IN ('OPEN', 'PARTIAL') AND balance_due_cents > 0 AND due_date < ?1",
                params![today_str],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        if overdue_cnt > 0 {
            alerts.push(SmartAlert {
                id: "overdue_invoices".into(),
                severity: "WARNING".into(),
                category: "Receivables".into(),
                title: format!("{overdue_cnt} overdue customer invoice(s)"),
                detail: format!(
                    "${:.2} past due — send statements or record payments.",
                    overdue_cents as f64 / 100.0
                ),
                action_tab: "CUSTOMERS_AR".into(),
            });
        }

        // 3. Vendor Bills Due Soon or Past Due
        let (bills_cnt, bills_cents): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(balance_due_cents), 0)
                 FROM vendor_bills
                 WHERE status IN ('OPEN', 'PARTIAL') AND balance_due_cents > 0 AND due_date <= ?1",
                params![week_ahead],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        if bills_cnt > 0 {
            alerts.push(SmartAlert {
                id: "bills_due_soon".into(),
                severity: "WARNING".into(),
                category: "Payables".into(),
                title: format!("{bills_cnt} bill(s) due within 7 days or past due"),
                detail: format!("Total due: ${:.2}.", bills_cents as f64 / 100.0),
                action_tab: "VENDORS_AP".into(),
            });
        }

        // 4. Potential Duplicate Charges (same amount within 3 days on posted entries)
        let mut dup_stmt = self
            .sqlite
            .prepare(
                "SELECT je.entry_number, je.entry_date, je.memo, COALESCE(SUM(jl.debit_cents), 0) as amt
                 FROM journal_entries je
                 JOIN journal_lines jl ON jl.journal_entry_id = je.id
                 WHERE je.status = 'POSTED'
                 GROUP BY je.id
                 HAVING amt > 0
                 ORDER BY amt ASC, je.entry_date ASC",
            )
            .map_err(db_err)?;
        let entries_list: Vec<(String, String, String, i64)> = dup_stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        for win in entries_list.windows(2) {
            let (n1, d1, m1, a1) = &win[0];
            let (n2, d2, m2, a2) = &win[1];
            if a1 == a2 {
                if let (Ok(nd1), Ok(nd2)) = (
                    NaiveDate::parse_from_str(d1, "%Y-%m-%d"),
                    NaiveDate::parse_from_str(d2, "%Y-%m-%d"),
                ) {
                    if (nd2 - nd1).num_days().abs() <= 3
                        && !m1.trim().is_empty()
                        && m1.eq_ignore_ascii_case(m2)
                    {
                        alerts.push(SmartAlert {
                            id: format!("dup_{n1}_{n2}"),
                            severity: "ALERT".into(),
                            category: "Duplicate Check".into(),
                            title: format!("Possible duplicate transaction (${:.2})", *a1 as f64 / 100.0),
                            detail: format!("{n1} ({d1}) & {n2} ({d2}) share memo \"{m1}\"."),
                            action_tab: "JOURNAL_ENTRIES".into(),
                        });
                    }
                }
            }
        }

        // 5. Spending Category Anomaly (Current month > 135% of prior 3-mo avg and >= $100)
        let cur_ym = today.format("%Y-%m").to_string();
        let prev_start = (today - Duration::days(95)).format("%Y-%m-%d").to_string();
        let mut sp_stmt = self
            .sqlite
            .prepare(
                "SELECT a.name,
                        COALESCE(SUM(CASE WHEN substr(je.entry_date, 1, 7) = ?1 THEN jl.debit_cents - jl.credit_cents ELSE 0 END), 0) as cur_amt,
                        COALESCE(SUM(CASE WHEN substr(je.entry_date, 1, 7) < ?1 THEN jl.debit_cents - jl.credit_cents ELSE 0 END), 0) as prior_amt
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 JOIN accounts a ON a.id = jl.account_id
                 WHERE je.status = 'POSTED' AND a.account_type = 'EXPENSE' AND je.entry_date >= ?2
                 GROUP BY a.id, a.name",
            )
            .map_err(db_err)?;
        let sp_rows = sp_stmt
            .query_map(params![cur_ym, prev_start], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
            })
            .map_err(db_err)?;
        for r in sp_rows {
            let (acct_name, cur_amt, prior_amt) = r.map_err(db_err)?;
            let prior_avg = prior_amt / 3;
            if prior_avg > 2_000 && cur_amt >= 10_000 && (cur_amt * 100) > (prior_avg * 135) {
                alerts.push(SmartAlert {
                    id: format!("spike_{acct_name}"),
                    severity: "WARNING".into(),
                    category: "Spending Spike".into(),
                    title: format!("{acct_name} spending is above 3-month average"),
                    detail: format!(
                        "This month: ${:.2} vs. prior monthly avg ${:.2}.",
                        cur_amt as f64 / 100.0,
                        prior_avg as f64 / 100.0
                    ),
                    action_tab: "REPORTS".into(),
                });
            }
        }

        Ok(alerts)
    }

    pub fn list_all_tags(&self) -> LedgerResult<Vec<TagUsageSummary>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT tag, COUNT(*) FROM transaction_tags GROUP BY tag ORDER BY COUNT(*) DESC, tag ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(TagUsageSummary {
                    tag: r.get(0)?,
                    count: r.get::<_, i64>(1)? as usize,
                })
            })
            .map_err(db_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_err)
    }

    pub fn list_entity_tags(
        &self,
        entity_type: &str,
        entity_id: &str,
    ) -> LedgerResult<Vec<TransactionTag>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, entity_type, entity_id, tag, created_at
                 FROM transaction_tags
                 WHERE entity_type = ?1 AND entity_id = ?2
                 ORDER BY tag ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![entity_type, entity_id], |r| {
                Ok(TransactionTag {
                    id: r.get(0)?,
                    entity_type: r.get(1)?,
                    entity_id: r.get(2)?,
                    tag: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })
            .map_err(db_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_err)
    }

    pub fn add_transaction_tag(
        &mut self,
        entity_type: &str,
        entity_id: &str,
        tag: &str,
    ) -> LedgerResult<TransactionTag> {
        let clean = tag.trim().trim_start_matches('#').to_lowercase();
        if clean.is_empty() {
            return Err(LedgerError::Validation("Tag cannot be empty".into()));
        }
        let now = Utc::now().to_rfc3339();
        let id = Uuid::new_v4().to_string();
        self.sqlite
            .execute(
                "INSERT INTO transaction_tags (id, entity_type, entity_id, tag, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(entity_type, entity_id, tag) DO NOTHING",
                params![id, entity_type.trim(), entity_id.trim(), clean, now],
            )
            .map_err(db_err)?;
        self.sqlite
            .query_row(
                "SELECT id, entity_type, entity_id, tag, created_at
                 FROM transaction_tags
                 WHERE entity_type = ?1 AND entity_id = ?2 AND tag = ?3",
                params![entity_type.trim(), entity_id.trim(), clean],
                |r| {
                    Ok(TransactionTag {
                        id: r.get(0)?,
                        entity_type: r.get(1)?,
                        entity_id: r.get(2)?,
                        tag: r.get(3)?,
                        created_at: r.get(4)?,
                    })
                },
            )
            .map_err(db_err)
    }

    pub fn remove_transaction_tag(&mut self, tag_id: &str) -> LedgerResult<()> {
        self.sqlite
            .execute("DELETE FROM transaction_tags WHERE id = ?1", params![tag_id])
            .map_err(db_err)?;
        Ok(())
    }

    pub fn search_transactions_by_tag(&self, tag: &str) -> LedgerResult<Vec<TaggedEntrySummary>> {
        let clean = tag.trim().trim_start_matches('#').to_lowercase();
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT t.entity_type, t.entity_id,
                        COALESCE(je.entry_number, t.entity_id),
                        COALESCE(je.entry_date, substr(t.created_at, 1, 10)),
                        COALESCE(je.memo, 'Tagged Item'),
                        COALESCE((SELECT SUM(jl.debit_cents) FROM journal_lines jl WHERE jl.journal_entry_id = je.id), 0)
                 FROM transaction_tags t
                 LEFT JOIN journal_entries je ON t.entity_type = 'JOURNAL_ENTRY' AND je.id = t.entity_id
                 WHERE (?1 = '' OR t.tag = ?1)
                 GROUP BY t.entity_type, t.entity_id
                 ORDER BY 4 DESC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map(params![clean], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for (etype, eid, num, dt, memo, amt) in rows {
            let tags = self
                .list_entity_tags(&etype, &eid)?
                .into_iter()
                .map(|t| t.tag)
                .collect();
            out.push(TaggedEntrySummary {
                entity_type: etype,
                entity_id: eid,
                entry_number: num,
                entry_date: dt,
                memo,
                amount_cents: amt,
                tags,
            });
        }
        Ok(out)
    }

    pub fn list_all_attachments(&self) -> LedgerResult<Vec<DocumentAttachment>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, entity_type, entity_id, file_name, mime_type, size_bytes, notes, created_at
                 FROM document_attachments
                 ORDER BY created_at DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(DocumentAttachment {
                    id: r.get(0)?,
                    entity_type: r.get(1)?,
                    entity_id: r.get(2)?,
                    file_name: r.get(3)?,
                    mime_type: r.get(4)?,
                    size_bytes: r.get(5)?,
                    content_base64: String::new(),
                    notes: r.get(6)?,
                    created_at: r.get(7)?,
                })
            })
            .map_err(db_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_err)
    }

    pub fn get_attachment_base64(&self, id: &str) -> LedgerResult<DocumentAttachment> {
        self.sqlite
            .query_row(
                "SELECT id, entity_type, entity_id, file_name, mime_type, size_bytes, content_base64, notes, created_at
                 FROM document_attachments WHERE id = ?1",
                params![id],
                |r| {
                    Ok(DocumentAttachment {
                        id: r.get(0)?,
                        entity_type: r.get(1)?,
                        entity_id: r.get(2)?,
                        file_name: r.get(3)?,
                        mime_type: r.get(4)?,
                        size_bytes: r.get(5)?,
                        content_base64: r.get(6)?,
                        notes: r.get(7)?,
                        created_at: r.get(8)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Attachment {id} not found")))
    }

    pub fn set_app_lock_pin(&self, pin: &str) -> LedgerResult<()> {
        let now = Utc::now().to_rfc3339();
        let clean = pin.trim();
        let hash = if clean.is_empty() {
            String::new()
        } else {
            hash_pin(clean)
        };
        self.sqlite
            .execute(
                "INSERT INTO app_lock_config (id, pin_hash, updated_at)
                 VALUES ('default', ?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET pin_hash = excluded.pin_hash, updated_at = excluded.updated_at",
                params![hash, now],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn has_app_lock_pin(&self) -> LedgerResult<bool> {
        let hash: Option<String> = self
            .sqlite
            .query_row(
                "SELECT pin_hash FROM app_lock_config WHERE id = 'default'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        Ok(hash.map(|h| !h.is_empty()).unwrap_or(false))
    }

    pub fn verify_app_lock_pin(&self, pin: &str) -> LedgerResult<bool> {
        let hash: Option<String> = self
            .sqlite
            .query_row(
                "SELECT pin_hash FROM app_lock_config WHERE id = 'default'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match hash {
            Some(h) if !h.is_empty() => Ok(h == hash_pin(pin.trim())),
            _ => Ok(true),
        }
    }

    pub fn vacuum_backup_to(&self, dest_path: &Path) -> LedgerResult<()> {
        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent).map_err(db_err)?;
        }
        let dest_str = dest_path.to_string_lossy().to_string();
        self.sqlite
            .execute("VACUUM INTO ?1", params![dest_str])
            .map_err(db_err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    #[test]
    fn test_forecast_goals_debt_alerts_tags_and_app_lock() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Robust Test".into(),
                legal_name: "Robust Test LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::PersonalFinance,
                seed_sample_data: true,
            })
            .unwrap();

        let forecast = storage.get_cash_flow_forecast(60).unwrap();
        assert_eq!(forecast.horizon_days, 60);
        assert!(forecast.starting_cash_cents > 0);
        assert!(!forecast.points.is_empty());

        let goal = storage
            .upsert_financial_goal(UpsertFinancialGoalInput {
                id: None,
                name: "Emergency Fund".into(),
                goal_type: "SAVINGS".into(),
                target_cents: 2_500_000,
                current_cents: 1_000_000,
                linked_account_id: None,
                monthly_contribution_cents: 50_000,
                interest_rate_bps: 0,
                target_date: "2027-06-01".into(),
                notes: "".into(),
            })
            .unwrap();
        assert_eq!(storage.list_financial_goals().unwrap().len(), 1);

        let debt_avalanche = storage.calculate_debt_payoff_plan(20_000, "AVALANCHE").unwrap();
        assert_eq!(debt_avalanche.strategy, "AVALANCHE");
        assert!(debt_avalanche.total_debt_cents > 0);

        let alerts = storage.get_smart_alerts().unwrap();
        let _ = alerts.len();

        let je_id = storage.list_journal_entries(None, None).unwrap()[0].id.clone();
        let t = storage
            .add_transaction_tag("JOURNAL_ENTRY", &je_id, "#TaxDeductible")
            .unwrap();
        assert_eq!(t.tag, "taxdeductible");
        let hits = storage.search_transactions_by_tag("taxdeductible").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(storage.list_all_tags().unwrap()[0].count, 1);
        storage.remove_transaction_tag(&t.id).unwrap();

        storage.set_app_lock_pin("4242").unwrap();
        assert!(storage.has_app_lock_pin().unwrap());
        assert!(storage.verify_app_lock_pin("4242").unwrap());
        assert!(!storage.verify_app_lock_pin("0000").unwrap());

        storage.delete_financial_goal(&goal.id).unwrap();
    }
}
