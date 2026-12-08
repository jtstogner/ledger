use crate::LedgerStorage;
use chrono::{Datelike, NaiveDate, Utc};
use ledger_core::{LedgerError, LedgerResult};
use rusqlite::{params, types::ValueRef, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardWidget {
    pub id: String,
    pub dashboard_id: String,
    pub title: String,
    pub widget_type: String,
    pub size: String,
    pub sort_order: i64,
    pub config_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomDashboard {
    pub id: String,
    pub name: String,
    pub view_mode: String,
    pub description: String,
    pub is_default: bool,
    pub created_at: String,
    pub widgets: Vec<DashboardWidget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewDashboardInput {
    pub name: String,
    pub view_mode: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertWidgetInput {
    pub id: Option<String>,
    pub dashboard_id: String,
    pub title: String,
    pub widget_type: String,
    pub size: String,
    pub sort_order: i64,
    pub config_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetQueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub row_count: usize,
    pub elapsed_us: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyTrendPoint {
    pub month: String,
    pub income_cents: i64,
    pub expense_cents: i64,
    pub net_cents: i64,
}

impl LedgerStorage {
    fn seed_default_dashboards(&mut self) -> LedgerResult<()> {
        let now = Utc::now().to_rfc3339();
        let biz_id = Uuid::new_v4().to_string();
        let pers_id = Uuid::new_v4().to_string();

        self.sqlite
            .execute(
                "INSERT INTO custom_dashboards (id, name, view_mode, description, is_default, created_at)
                 VALUES (?1, 'Executive Business Dashboard', 'BUSINESS', 'Cash runway, net worth, 6-month trend, cash forecast & alerts', 1, ?2)",
                params![biz_id, now],
            )
            .map_err(db_err)?;

        let biz_widgets = [
            ("Cash & Runway", "CASH_RUNWAY", "SMALL", 0, "{}"),
            ("Net Worth Snapshot", "NET_WORTH_SNAPSHOT", "SMALL", 1, "{}"),
            ("Action Needed Queue", "ACTION_QUEUE", "SMALL", 2, "{}"),
            ("6-Month Income vs. Expense", "INCOME_EXPENSE_TREND", "WIDE", 3, "{\"months\":6}"),
            ("60-Day Cash Flow Forecast", "CASH_FORECAST_CHART", "WIDE", 4, "{\"days\":60}"),
            ("Top Spending Categories", "CATEGORY_BREAKDOWN", "SMALL", 5, "{}"),
            ("Smart Alerts & Anomalies", "ANOMALY_ALERTS", "SMALL", 6, "{}"),
        ];
        for (title, wtype, size, ord, cfg) in biz_widgets {
            self.sqlite
                .execute(
                    "INSERT INTO dashboard_widgets (id, dashboard_id, title, widget_type, size, sort_order, config_json, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![Uuid::new_v4().to_string(), biz_id, title, wtype, size, ord, cfg, now],
                )
                .map_err(db_err)?;
        }

        self.sqlite
            .execute(
                "INSERT INTO custom_dashboards (id, name, view_mode, description, is_default, created_at)
                 VALUES (?1, 'Personal Wealth & Budget', 'PERSONAL', 'Net worth, savings goals, monthly spending breakdown & account watchlist', 1, ?2)",
                params![pers_id, now],
            )
            .map_err(db_err)?;

        let pers_widgets = [
            ("Personal Net Worth", "NET_WORTH_SNAPSHOT", "SMALL", 0, "{}"),
            ("Savings & Debt Goals", "GOALS_TRACKER", "SMALL", 1, "{}"),
            ("Monthly Budget Health", "BUDGET_HEALTH", "SMALL", 2, "{}"),
            ("6-Month Cash Flow Trend", "INCOME_EXPENSE_TREND", "WIDE", 3, "{\"months\":6}"),
            ("Spending by Category", "CATEGORY_BREAKDOWN", "SMALL", 4, "{}"),
            ("Pinned Accounts Watchlist", "ACCOUNT_WATCHLIST", "SMALL", 5, "{}"),
        ];
        for (title, wtype, size, ord, cfg) in pers_widgets {
            self.sqlite
                .execute(
                    "INSERT INTO dashboard_widgets (id, dashboard_id, title, widget_type, size, sort_order, config_json, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![Uuid::new_v4().to_string(), pers_id, title, wtype, size, ord, cfg, now],
                )
                .map_err(db_err)?;
        }

        Ok(())
    }

    pub fn list_dashboards(&mut self) -> LedgerResult<Vec<CustomDashboard>> {
        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM custom_dashboards", [], |r| r.get(0))
            .map_err(db_err)?;
        if count == 0 {
            self.seed_default_dashboards()?;
        }

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, view_mode, description, is_default, created_at
                 FROM custom_dashboards
                 ORDER BY is_default DESC, created_at ASC",
            )
            .map_err(db_err)?;
        let dashboards = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)? != 0,
                    r.get::<_, String>(5)?,
                ))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let mut wstmt = self
            .sqlite
            .prepare(
                "SELECT id, dashboard_id, title, widget_type, size, sort_order, config_json, created_at
                 FROM dashboard_widgets
                 ORDER BY sort_order ASC, created_at ASC",
            )
            .map_err(db_err)?;
        let widgets = wstmt
            .query_map([], |r| {
                Ok(DashboardWidget {
                    id: r.get(0)?,
                    dashboard_id: r.get(1)?,
                    title: r.get(2)?,
                    widget_type: r.get(3)?,
                    size: r.get(4)?,
                    sort_order: r.get(5)?,
                    config_json: r.get(6)?,
                    created_at: r.get(7)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let mut by_dash: HashMap<String, Vec<DashboardWidget>> = HashMap::new();
        for w in widgets {
            by_dash.entry(w.dashboard_id.clone()).or_default().push(w);
        }

        Ok(dashboards
            .into_iter()
            .map(|(id, name, view_mode, description, is_default, created_at)| {
                let widgets = by_dash.remove(&id).unwrap_or_default();
                CustomDashboard {
                    id,
                    name,
                    view_mode,
                    description,
                    is_default,
                    created_at,
                    widgets,
                }
            })
            .collect())
    }

    pub fn create_dashboard(&mut self, input: NewDashboardInput) -> LedgerResult<CustomDashboard> {
        if input.name.trim().is_empty() {
            return Err(LedgerError::Validation("Dashboard name is required".into()));
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let vm = if input.view_mode.trim().eq_ignore_ascii_case("PERSONAL") {
            "PERSONAL"
        } else {
            "BUSINESS"
        };
        self.sqlite
            .execute(
                "INSERT INTO custom_dashboards (id, name, view_mode, description, is_default, created_at)
                 VALUES (?1, ?2, ?3, ?4, 0, ?5)",
                params![id, input.name.trim(), vm, input.description.trim(), now],
            )
            .map_err(db_err)?;
        self.list_dashboards()?
            .into_iter()
            .find(|d| d.id == id)
            .ok_or_else(|| LedgerError::NotFound("Created dashboard not found".into()))
    }

    pub fn delete_dashboard(&mut self, dashboard_id: &str) -> LedgerResult<()> {
        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM custom_dashboards", [], |r| r.get(0))
            .map_err(db_err)?;
        if count <= 1 {
            return Err(LedgerError::Validation(
                "At least one dashboard must remain".into(),
            ));
        }
        self.sqlite
            .execute(
                "DELETE FROM custom_dashboards WHERE id = ?1",
                params![dashboard_id],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn upsert_dashboard_widget(
        &mut self,
        input: UpsertWidgetInput,
    ) -> LedgerResult<DashboardWidget> {
        if input.title.trim().is_empty() {
            return Err(LedgerError::Validation("Widget title is required".into()));
        }
        let exists: bool = self
            .sqlite
            .query_row(
                "SELECT 1 FROM custom_dashboards WHERE id = ?1",
                params![input.dashboard_id],
                |_| Ok(true),
            )
            .optional()
            .map_err(db_err)?
            .unwrap_or(false);
        if !exists {
            return Err(LedgerError::NotFound("Target dashboard not found".into()));
        }
        let size = match input.size.trim().to_uppercase().as_str() {
            "WIDE" => "WIDE",
            "FULL" => "FULL",
            _ => "SMALL",
        };
        let now = Utc::now().to_rfc3339();
        let cfg = if input.config_json.trim().is_empty() {
            "{}".to_string()
        } else {
            input.config_json.trim().to_string()
        };

        let widget_id = if let Some(existing_id) = input.id.filter(|s| !s.trim().is_empty()) {
            self.sqlite
                .execute(
                    "UPDATE dashboard_widgets
                     SET title = ?1, widget_type = ?2, size = ?3, sort_order = ?4, config_json = ?5
                     WHERE id = ?6 AND dashboard_id = ?7",
                    params![
                        input.title.trim(),
                        input.widget_type.trim(),
                        size,
                        input.sort_order,
                        cfg,
                        existing_id,
                        input.dashboard_id
                    ],
                )
                .map_err(db_err)?;
            existing_id
        } else {
            let new_id = Uuid::new_v4().to_string();
            self.sqlite
                .execute(
                    "INSERT INTO dashboard_widgets (id, dashboard_id, title, widget_type, size, sort_order, config_json, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        new_id,
                        input.dashboard_id,
                        input.title.trim(),
                        input.widget_type.trim(),
                        size,
                        input.sort_order,
                        cfg,
                        now
                    ],
                )
                .map_err(db_err)?;
            new_id
        };

        self.sqlite
            .query_row(
                "SELECT id, dashboard_id, title, widget_type, size, sort_order, config_json, created_at
                 FROM dashboard_widgets WHERE id = ?1",
                params![widget_id],
                |r| {
                    Ok(DashboardWidget {
                        id: r.get(0)?,
                        dashboard_id: r.get(1)?,
                        title: r.get(2)?,
                        widget_type: r.get(3)?,
                        size: r.get(4)?,
                        sort_order: r.get(5)?,
                        config_json: r.get(6)?,
                        created_at: r.get(7)?,
                    })
                },
            )
            .map_err(db_err)
    }

    pub fn delete_dashboard_widget(&mut self, widget_id: &str) -> LedgerResult<()> {
        self.sqlite
            .execute(
                "DELETE FROM dashboard_widgets WHERE id = ?1",
                params![widget_id],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn reorder_dashboard_widgets(
        &mut self,
        dashboard_id: &str,
        ordered_ids: Vec<String>,
    ) -> LedgerResult<()> {
        for (idx, wid) in ordered_ids.iter().enumerate() {
            self.sqlite
                .execute(
                    "UPDATE dashboard_widgets SET sort_order = ?1 WHERE id = ?2 AND dashboard_id = ?3",
                    params![idx as i64, wid, dashboard_id],
                )
                .map_err(db_err)?;
        }
        Ok(())
    }

    pub fn run_readonly_widget_sql(&self, sql: &str) -> LedgerResult<WidgetQueryResult> {
        let trimmed = sql.trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            return Err(LedgerError::Validation("SQL query cannot be empty".into()));
        }
        if trimmed.contains(';') {
            return Err(LedgerError::Validation(
                "Multiple SQL statements are not allowed in custom widgets".into(),
            ));
        }
        let upper = trimmed.to_uppercase();
        if !upper.starts_with("SELECT") && !upper.starts_with("WITH") {
            return Err(LedgerError::Validation(
                "Custom widget SQL must be a read-only SELECT or WITH query".into(),
            ));
        }
        let forbidden = [
            "INSERT", "UPDATE", "DELETE", "DROP", "ALTER", "CREATE", "REPLACE", "PRAGMA",
            "ATTACH", "DETACH", "VACUUM", "REINDEX",
        ];
        for tok in upper.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            if forbidden.contains(&tok) {
                return Err(LedgerError::Validation(format!(
                    "Forbidden SQL keyword '{tok}' in read-only widget query"
                )));
            }
        }

        let start = Instant::now();
        let mut stmt = self.sqlite.prepare(trimmed).map_err(db_err)?;
        let col_count = stmt.column_count();
        let columns: Vec<String> = stmt
            .column_names()
            .into_iter()
            .map(str::to_string)
            .collect();

        let mut rows = Vec::new();
        let mut qrows = stmt.query([]).map_err(db_err)?;
        while let Some(row) = qrows.next().map_err(db_err)? {
            let mut vals = Vec::with_capacity(col_count);
            for i in 0..col_count {
                let s = match row.get_ref(i).map_err(db_err)? {
                    ValueRef::Null => "".to_string(),
                    ValueRef::Integer(n) => n.to_string(),
                    ValueRef::Real(f) => format!("{f:.2}"),
                    ValueRef::Text(t) => String::from_utf8_lossy(t).to_string(),
                    ValueRef::Blob(b) => format!("<{} bytes>", b.len()),
                };
                vals.push(s);
            }
            rows.push(vals);
            if rows.len() >= 100 {
                break;
            }
        }
        let elapsed_us = start.elapsed().as_micros() as u64;
        let row_count = rows.len();
        Ok(WidgetQueryResult {
            columns,
            rows,
            row_count,
            elapsed_us,
        })
    }

    pub fn get_dashboard_monthly_trend(&self, months: i64) -> LedgerResult<Vec<MonthlyTrendPoint>> {
        let count = months.clamp(3, 24);
        let today = Utc::now().date_naive();
        let mut cur_y = today.year();
        let mut cur_m = today.month() as i32;
        let mut month_keys = Vec::with_capacity(count as usize);
        for _ in 0..count {
            month_keys.push(format!("{cur_y:04}-{cur_m:02}"));
            cur_m -= 1;
            if cur_m <= 0 {
                cur_m = 12;
                cur_y -= 1;
            }
        }
        month_keys.reverse();
        let start_date = format!("{}-01", month_keys[0]);

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT substr(je.entry_date, 1, 7) as ym,
                        COALESCE(SUM(CASE WHEN a.account_type = 'REVENUE' THEN jl.credit_cents - jl.debit_cents ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN a.account_type = 'EXPENSE' THEN jl.debit_cents - jl.credit_cents ELSE 0 END), 0)
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 JOIN accounts a ON a.id = jl.account_id
                 WHERE je.status = 'POSTED'
                   AND je.entry_date >= ?1
                 GROUP BY ym",
            )
            .map_err(db_err)?;

        let mut by_month: HashMap<String, (i64, i64)> = HashMap::new();
        let rows = stmt
            .query_map(params![start_date], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
            })
            .map_err(db_err)?;
        for r in rows {
            let (ym, inc, exp) = r.map_err(db_err)?;
            by_month.insert(ym, (inc, exp));
        }

        // Fallback check on NaiveDate validity isn't strictly needed; return clean ordered points
        let _ = NaiveDate::from_ymd_opt(today.year(), today.month(), 1);
        Ok(month_keys
            .into_iter()
            .map(|m| {
                let (inc, exp) = by_month.get(&m).copied().unwrap_or((0, 0));
                MonthlyTrendPoint {
                    month: m,
                    income_cents: inc,
                    expense_cents: exp,
                    net_cents: inc - exp,
                }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    #[test]
    fn test_dashboards_crud_reorder_and_readonly_sql_guard() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Dash Test".into(),
                legal_name: "Dash Test LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        let initial = storage.list_dashboards().unwrap();
        assert_eq!(initial.len(), 2);

        let custom = storage
            .create_dashboard(NewDashboardInput {
                name: "Cash Watch".into(),
                view_mode: "BUSINESS".into(),
                description: "Custom cash KPIs".into(),
            })
            .unwrap();

        let w1 = storage
            .upsert_dashboard_widget(UpsertWidgetInput {
                id: None,
                dashboard_id: custom.id.clone(),
                title: "Widget A".into(),
                widget_type: "CUSTOM_KPI".into(),
                size: "SMALL".into(),
                sort_order: 0,
                config_json: "{}".into(),
            })
            .unwrap();
        let w2 = storage
            .upsert_dashboard_widget(UpsertWidgetInput {
                id: None,
                dashboard_id: custom.id.clone(),
                title: "Widget B".into(),
                widget_type: "CUSTOM_SQL".into(),
                size: "WIDE".into(),
                sort_order: 1,
                config_json: "{}".into(),
            })
            .unwrap();

        storage
            .reorder_dashboard_widgets(&custom.id, vec![w2.id.clone(), w1.id.clone()])
            .unwrap();
        let updated = storage
            .list_dashboards()
            .unwrap()
            .into_iter()
            .find(|d| d.id == custom.id)
            .unwrap();
        assert_eq!(updated.widgets[0].id, w2.id);

        let ok_res = storage
            .run_readonly_widget_sql("SELECT code, name FROM accounts LIMIT 5")
            .unwrap();
        assert_eq!(ok_res.columns, vec!["code", "name"]);
        assert_eq!(ok_res.row_count, 5);

        assert!(storage
            .run_readonly_widget_sql("DELETE FROM accounts")
            .is_err());
        assert!(storage
            .run_readonly_widget_sql("SELECT 1; DROP TABLE accounts")
            .is_err());

        let trend = storage.get_dashboard_monthly_trend(6).unwrap();
        assert_eq!(trend.len(), 6);

        storage.delete_dashboard(&custom.id).unwrap();
    }
}
