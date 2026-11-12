use crate::LedgerStorage;
use chrono::{Datelike, NaiveDate, Utc};
use ledger_core::{
    validate_iso_date, AccountSubtype, AccountType, AccountingBasis, AuditTrailReport,
    AuditTrailRow, InventoryStockStatusReport, InventoryStockStatusRow, LedgerError, LedgerResult,
    MemorizedReport, NewMemorizedReportInput, OpenInvoiceRow, OpenInvoicesReport,
    PeriodGranularity, PnlByPeriodAccountRow, ProfitAndLossByPeriodReport, ReportEngine,
    SalesBreakdownReport, SalesBreakdownRow, TransactionListReport, TransactionListRow,
    UnbilledJobCostRow, UnbilledJobCostsReport, UnpaidBillRow, UnpaidBillsReport,
};
use rusqlite::params;
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

struct PeriodBucket {
    label: String,
    start: String,
    end: String,
}

fn build_period_buckets(
    start_date: &str,
    end_date: &str,
    granularity: PeriodGranularity,
) -> LedgerResult<Vec<PeriodBucket>> {
    let start = NaiveDate::parse_from_str(start_date, "%Y-%m-%d")
        .map_err(|e| LedgerError::Validation(format!("Invalid start_date: {}", e))).map_err(db_err)?;
    let end = NaiveDate::parse_from_str(end_date, "%Y-%m-%d")
        .map_err(|e| LedgerError::Validation(format!("Invalid end_date: {}", e))).map_err(db_err)?;

    if end < start {
        return Err(LedgerError::Validation(
            "end_date must be on or after start_date".into(),
        ));
    }

    let mut buckets = Vec::new();
    let mut cur_year = start.year();
    let mut cur_month = start.month();

    while (cur_year, cur_month) <= (end.year(), end.month()) {
        match granularity {
            PeriodGranularity::Monthly => {
                let first_day = NaiveDate::from_ymd_opt(cur_year, cur_month, 1).unwrap();
                let next_month = if cur_month == 12 {
                    NaiveDate::from_ymd_opt(cur_year + 1, 1, 1).unwrap()
                } else {
                    NaiveDate::from_ymd_opt(cur_year, cur_month + 1, 1).unwrap()
                };
                let last_day = next_month.pred_opt().unwrap();
                let bucket_start = if first_day < start { start } else { first_day };
                let bucket_end = if last_day > end { end } else { last_day };
                buckets.push(PeriodBucket {
                    label: first_day.format("%b %Y").to_string(),
                    start: bucket_start.format("%Y-%m-%d").to_string(),
                    end: bucket_end.format("%Y-%m-%d").to_string(),
                });
                if cur_month == 12 {
                    cur_year += 1;
                    cur_month = 1;
                } else {
                    cur_month += 1;
                }
            }
            PeriodGranularity::Quarterly => {
                let q = ((cur_month - 1) / 3) + 1;
                let q_start_month = (q - 1) * 3 + 1;
                let first_day = NaiveDate::from_ymd_opt(cur_year, q_start_month, 1).unwrap();
                let next_q = if q == 4 {
                    NaiveDate::from_ymd_opt(cur_year + 1, 1, 1).unwrap()
                } else {
                    NaiveDate::from_ymd_opt(cur_year, q_start_month + 3, 1).unwrap()
                };
                let last_day = next_q.pred_opt().unwrap();
                let bucket_start = if first_day < start { start } else { first_day };
                let bucket_end = if last_day > end { end } else { last_day };
                buckets.push(PeriodBucket {
                    label: format!("Q{} {}", q, cur_year),
                    start: bucket_start.format("%Y-%m-%d").to_string(),
                    end: bucket_end.format("%Y-%m-%d").to_string(),
                });
                if q == 4 {
                    cur_year += 1;
                    cur_month = 1;
                } else {
                    cur_month = q_start_month + 3;
                }
            }
        }
        if buckets.len() >= 36 {
            break;
        }
    }

    Ok(buckets)
}

impl LedgerStorage {
    pub fn get_profit_and_loss_by_period(
        &self,
        start_date: &str,
        end_date: &str,
        basis: AccountingBasis,
        granularity: PeriodGranularity,
        engine: ReportEngine,
    ) -> LedgerResult<ProfitAndLossByPeriodReport> {
        let start = if start_date.trim().is_empty() {
            "2026-01-01".to_string()
        } else {
            validate_iso_date(start_date).map_err(db_err)?;
            start_date.trim().to_string()
        };
        let end = if end_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(end_date).map_err(db_err)?;
            end_date.trim().to_string()
        };

        if engine == ReportEngine::DuckDb {
            self.sync_sqlite_to_duckdb().map_err(db_err)?;
        }

        let timer = Instant::now();
        let buckets = build_period_buckets(&start, &end, granularity).map_err(db_err)?;
        let n_periods = buckets.len();
        let period_labels: Vec<String> = buckets.iter().map(|b| b.label.clone()).collect();

        let mut account_map: BTreeMap<String, PnlByPeriodAccountRow> = BTreeMap::new();

        for (idx, bucket) in buckets.iter().enumerate() {
            let pnl = self.get_profit_and_loss(&bucket.start, &bucket.end, basis, engine).map_err(db_err)?;
            let all_rows = pnl
                .income_rows
                .into_iter()
                .chain(pnl.cogs_rows)
                .chain(pnl.expense_rows)
                .chain(pnl.other_income_rows)
                .chain(pnl.other_expense_rows);

            for r in all_rows {
                let key = format!("{}:{}", r.account_code, r.account_id);
                let entry = account_map.entry(key).or_insert_with(|| PnlByPeriodAccountRow {
                    account_id: r.account_id,
                    account_code: r.account_code,
                    account_name: r.account_name,
                    account_type: r.account_type,
                    account_subtype: r.account_subtype,
                    period_amounts_cents: vec![0; n_periods],
                    total_cents: 0,
                });
                entry.period_amounts_cents[idx] += r.amount_cents;
                entry.total_cents += r.amount_cents;
            }
        }

        let mut income_rows = Vec::new();
        let mut cogs_rows = Vec::new();
        let mut expense_rows = Vec::new();
        let mut period_income_totals = vec![0i64; n_periods];
        let mut period_cogs_totals = vec![0i64; n_periods];
        let mut period_expense_totals = vec![0i64; n_periods];

        for (_, row) in account_map {
            match row.account_subtype {
                AccountSubtype::Income | AccountSubtype::OtherIncome => {
                    for i in 0..n_periods {
                        period_income_totals[i] += row.period_amounts_cents[i];
                    }
                    income_rows.push(row);
                }
                AccountSubtype::CostOfGoodsSold => {
                    for i in 0..n_periods {
                        period_cogs_totals[i] += row.period_amounts_cents[i];
                    }
                    cogs_rows.push(row);
                }
                _ => {
                    if row.account_type == AccountType::Revenue {
                        for i in 0..n_periods {
                            period_income_totals[i] += row.period_amounts_cents[i];
                        }
                        income_rows.push(row);
                    } else {
                        for i in 0..n_periods {
                            period_expense_totals[i] += row.period_amounts_cents[i];
                        }
                        expense_rows.push(row);
                    }
                }
            }
        }

        let mut period_gross_profit = vec![0i64; n_periods];
        let mut period_net_income = vec![0i64; n_periods];
        for i in 0..n_periods {
            period_gross_profit[i] = period_income_totals[i] - period_cogs_totals[i];
            period_net_income[i] = period_gross_profit[i] - period_expense_totals[i];
        }

        let total_income_cents: i64 = period_income_totals.iter().sum();
        let total_cogs_cents: i64 = period_cogs_totals.iter().sum();
        let total_gross_profit_cents = total_income_cents - total_cogs_cents;
        let total_expense_cents: i64 = period_expense_totals.iter().sum();
        let total_net_income_cents = total_gross_profit_cents - total_expense_cents;

        Ok(ProfitAndLossByPeriodReport {
            engine,
            basis,
            granularity,
            start_date: start,
            end_date: end,
            execution_time_us: timer.elapsed().as_micros() as u64,
            period_labels,
            income_rows,
            cogs_rows,
            expense_rows,
            period_income_totals_cents: period_income_totals,
            total_income_cents,
            period_cogs_totals_cents: period_cogs_totals,
            total_cogs_cents,
            period_gross_profit_cents: period_gross_profit,
            total_gross_profit_cents,
            period_expense_totals_cents: period_expense_totals,
            total_expense_cents,
            period_net_income_cents: period_net_income,
            total_net_income_cents,
        })
    }

    pub fn get_sales_breakdown_report(
        &self,
        dimension: &str,
        start_date: &str,
        end_date: &str,
        engine: ReportEngine,
    ) -> LedgerResult<SalesBreakdownReport> {
        let start = if start_date.trim().is_empty() {
            "2026-01-01".to_string()
        } else {
            validate_iso_date(start_date).map_err(db_err)?;
            start_date.trim().to_string()
        };
        let end = if end_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(end_date).map_err(db_err)?;
            end_date.trim().to_string()
        };

        let dim = dimension.trim().to_uppercase();
        let timer = Instant::now();
        let mut rows = Vec::new();

        if dim == "ITEM" {
            let mut stmt = self.sqlite.prepare(
                "SELECT key_id, name, secondary_label, COUNT(DISTINCT doc_id), SUM(qty), SUM(amt)
                 FROM (
                     SELECT COALESCE(il.item_id, il.description) AS key_id,
                            COALESCE(i.name, il.item_name, il.description) AS name,
                            COALESCE(i.item_type, 'Service') AS secondary_label,
                            inv.id AS doc_id,
                            il.quantity AS qty,
                            il.amount_cents AS amt
                     FROM invoice_lines il
                     JOIN invoices inv ON inv.id = il.invoice_id
                     LEFT JOIN items i ON i.id = il.item_id
                     WHERE inv.status != 'VOIDED' AND inv.invoice_date BETWEEN ?1 AND ?2
                     UNION ALL
                     SELECT COALESCE(sl.item_id, sl.description) AS key_id,
                            COALESCE(i.name, sl.item_name, sl.description) AS name,
                            COALESCE(i.item_type, 'Service') AS secondary_label,
                            sr.id AS doc_id,
                            sl.quantity AS qty,
                            sl.amount_cents AS amt
                     FROM sales_receipt_lines sl
                     JOIN sales_receipts sr ON sr.id = sl.sales_receipt_id
                     LEFT JOIN items i ON i.id = sl.item_id
                     WHERE sr.receipt_date BETWEEN ?1 AND ?2
                 )
                 GROUP BY key_id, name, secondary_label
                 ORDER BY SUM(amt) DESC",
            ).map_err(db_err)?;
            let mapped = stmt.query_map(params![start, end], |r| {
                let tx_count: i64 = r.get(3)?;
                let total_cents: i64 = r.get(5)?;
                Ok(SalesBreakdownRow {
                    key_id: r.get(0)?,
                    name: r.get(1)?,
                    secondary_label: r.get(2)?,
                    transaction_count: tx_count,
                    quantity_sold: r.get(4)?,
                    total_cents,
                    pct_of_total_bps: 0,
                    average_cents: if tx_count > 0 { total_cents / tx_count } else { 0 },
                })
            }).map_err(db_err)?;
            for item in mapped {
                rows.push(item.map_err(db_err)?);
            }
        } else {
            let mut stmt = self.sqlite.prepare(
                "SELECT key_id, name, secondary_label, COUNT(*), SUM(qty), SUM(amt)
                 FROM (
                     SELECT inv.customer_id AS key_id,
                            inv.customer_name AS name,
                            COALESCE(c.company_name, '') AS secondary_label,
                            1 AS qty,
                            inv.total_cents AS amt
                     FROM invoices inv
                     LEFT JOIN customers c ON c.id = inv.customer_id
                     WHERE inv.status != 'VOIDED' AND inv.invoice_date BETWEEN ?1 AND ?2
                     UNION ALL
                     SELECT sr.customer_id AS key_id,
                            sr.customer_name AS name,
                            COALESCE(c.company_name, '') AS secondary_label,
                            1 AS qty,
                            sr.total_cents AS amt
                     FROM sales_receipts sr
                     LEFT JOIN customers c ON c.id = sr.customer_id
                     WHERE sr.receipt_date BETWEEN ?1 AND ?2
                 )
                 GROUP BY key_id, name, secondary_label
                 ORDER BY SUM(amt) DESC",
            ).map_err(db_err)?;
            let mapped = stmt.query_map(params![start, end], |r| {
                let tx_count: i64 = r.get(3)?;
                let total_cents: i64 = r.get(5)?;
                Ok(SalesBreakdownRow {
                    key_id: r.get(0)?,
                    name: r.get(1)?,
                    secondary_label: r.get(2)?,
                    transaction_count: tx_count,
                    quantity_sold: r.get(4)?,
                    total_cents,
                    pct_of_total_bps: 0,
                    average_cents: if tx_count > 0 { total_cents / tx_count } else { 0 },
                })
            }).map_err(db_err)?;
            for item in mapped {
                rows.push(item.map_err(db_err)?);
            }
        }

        let total_amount_cents: i64 = rows.iter().map(|r| r.total_cents).sum();
        let total_transactions: i64 = rows.iter().map(|r| r.transaction_count).sum();
        for r in &mut rows {
            r.pct_of_total_bps = if total_amount_cents != 0 {
                (r.total_cents * 10_000) / total_amount_cents
            } else {
                0
            };
        }

        Ok(SalesBreakdownReport {
            engine,
            dimension: if dim == "ITEM" { "ITEM".into() } else { "CUSTOMER".into() },
            start_date: start,
            end_date: end,
            execution_time_us: timer.elapsed().as_micros() as u64,
            rows,
            total_transactions,
            total_amount_cents,
        })
    }

    pub fn get_open_invoices_report(&self, as_of_date: &str) -> LedgerResult<OpenInvoicesReport> {
        let as_of = if as_of_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(as_of_date).map_err(db_err)?;
            as_of_date.trim().to_string()
        };
        let as_of_nd = NaiveDate::parse_from_str(&as_of, "%Y-%m-%d").unwrap();
        let timer = Instant::now();

        let mut stmt = self.sqlite.prepare(
            "SELECT id, invoice_number, customer_id, customer_name, invoice_date, due_date, terms, total_cents, balance_due_cents, status
             FROM invoices
             WHERE balance_due_cents > 0 AND status != 'VOIDED' AND invoice_date <= ?1
             ORDER BY due_date ASC, invoice_number ASC",
        ).map_err(db_err)?;

        let mut rows = Vec::new();
        let mut total_open = 0i64;
        let mut overdue = 0i64;
        let mapped = stmt.query_map(params![as_of], |r| {
            let due_date: String = r.get(5)?;
            let balance_due_cents: i64 = r.get(8)?;
            let days_past_due = NaiveDate::parse_from_str(&due_date, "%Y-%m-%d")
                .map(|d| (as_of_nd - d).num_days())
                .unwrap_or(0);
            Ok(OpenInvoiceRow {
                invoice_id: r.get(0)?,
                invoice_number: r.get(1)?,
                customer_id: r.get(2)?,
                customer_name: r.get(3)?,
                invoice_date: r.get(4)?,
                due_date,
                terms: r.get(6)?,
                days_past_due,
                total_cents: r.get(7)?,
                balance_due_cents,
                status: r.get(9)?,
            })
        }).map_err(db_err)?;

        for item in mapped {
            let row = item.map_err(db_err)?;
            total_open += row.balance_due_cents;
            if row.days_past_due > 0 {
                overdue += row.balance_due_cents;
            }
            rows.push(row);
        }

        Ok(OpenInvoicesReport {
            as_of_date: as_of,
            execution_time_us: timer.elapsed().as_micros() as u64,
            rows,
            total_open_balance_cents: total_open,
            overdue_balance_cents: overdue,
        })
    }

    pub fn get_unpaid_bills_report(&self, as_of_date: &str) -> LedgerResult<UnpaidBillsReport> {
        let as_of = if as_of_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(as_of_date).map_err(db_err)?;
            as_of_date.trim().to_string()
        };
        let as_of_nd = NaiveDate::parse_from_str(&as_of, "%Y-%m-%d").unwrap();
        let timer = Instant::now();

        let mut stmt = self.sqlite.prepare(
            "SELECT id, bill_number, ref_no, vendor_id, vendor_name, bill_date, due_date, total_cents, balance_due_cents, status
             FROM vendor_bills
             WHERE balance_due_cents > 0 AND status != 'VOIDED' AND bill_date <= ?1
             ORDER BY due_date ASC, bill_number ASC",
        ).map_err(db_err)?;

        let mut rows = Vec::new();
        let mut total_unpaid = 0i64;
        let mut overdue = 0i64;
        let mapped = stmt.query_map(params![as_of], |r| {
            let due_date: String = r.get(6)?;
            let balance_due_cents: i64 = r.get(8)?;
            let days_past_due = NaiveDate::parse_from_str(&due_date, "%Y-%m-%d")
                .map(|d| (as_of_nd - d).num_days())
                .unwrap_or(0);
            Ok(UnpaidBillRow {
                bill_id: r.get(0)?,
                bill_number: r.get(1)?,
                ref_no: r.get(2)?,
                vendor_id: r.get(3)?,
                vendor_name: r.get(4)?,
                bill_date: r.get(5)?,
                due_date,
                days_past_due,
                total_cents: r.get(7)?,
                balance_due_cents,
                status: r.get(9)?,
            })
        }).map_err(db_err)?;

        for item in mapped {
            let row = item.map_err(db_err)?;
            total_unpaid += row.balance_due_cents;
            if row.days_past_due > 0 {
                overdue += row.balance_due_cents;
            }
            rows.push(row);
        }

        Ok(UnpaidBillsReport {
            as_of_date: as_of,
            execution_time_us: timer.elapsed().as_micros() as u64,
            rows,
            total_unpaid_cents: total_unpaid,
            overdue_balance_cents: overdue,
        })
    }

    pub fn get_inventory_stock_status_report(
        &self,
        as_of_date: &str,
    ) -> LedgerResult<InventoryStockStatusReport> {
        let as_of = if as_of_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(as_of_date).map_err(db_err)?;
            as_of_date.trim().to_string()
        };
        let timer = Instant::now();

        let mut po_qty_map: HashMap<String, i64> = HashMap::new();
        {
            let mut stmt = self.sqlite.prepare(
                "SELECT pol.item_id, COALESCE(SUM(MAX(0, pol.quantity - pol.quantity_received)), 0)
                 FROM purchase_order_lines pol
                 JOIN purchase_orders po ON po.id = pol.po_id
                 WHERE pol.item_id IS NOT NULL AND po.status IN ('OPEN', 'PARTIAL')
                 GROUP BY pol.item_id",
            ).map_err(db_err)?;
            let mapped = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).map_err(db_err)?;
            for row in mapped {
                let (id, q) = row.map_err(db_err)?;
                po_qty_map.insert(id, q);
            }
        }

        let mut so_qty_map: HashMap<String, i64> = HashMap::new();
        {
            let mut stmt = self.sqlite.prepare(
                "SELECT sol.item_id, COALESCE(SUM(MAX(0, (sol.quantity_ordered_hundredths - sol.quantity_fulfilled_hundredths) / 100)), 0)
                 FROM sales_order_lines sol
                 JOIN sales_orders so ON so.id = sol.so_id
                 WHERE sol.item_id IS NOT NULL AND so.status IN ('OPEN', 'PARTIAL')
                 GROUP BY sol.item_id",
            ).map_err(db_err)?;
            let mapped = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).map_err(db_err)?;
            for row in mapped {
                let (id, q) = row.map_err(db_err)?;
                so_qty_map.insert(id, q);
            }
        }

        let mut stmt = self.sqlite.prepare(
            "SELECT i.id, '' AS sku, i.name, i.item_type,
                    COALESCE(s.quantity_on_hand, 0),
                    COALESCE(s.reorder_point, 5),
                    COALESCE(s.average_cost_cents, i.purchase_cost_cents),
                    i.sales_price_cents
             FROM items i
             LEFT JOIN inventory_item_stock s ON s.item_id = i.id
             WHERE i.is_active = 1 AND i.item_type IN ('INVENTORY_PART', 'INVENTORY_ASSEMBLY')
             ORDER BY i.name ASC",
        ).map_err(db_err)?;

        let mut rows = Vec::new();
        let mut total_asset_value_cents = 0i64;
        let mut reorder_alert_count = 0i64;

        let mapped = stmt.query_map([], |r| {
            let item_id: String = r.get(0)?;
            let qty_on_hand: i64 = r.get(4)?;
            let reorder_point: i64 = r.get(5)?;
            let avg_cost_cents: i64 = r.get(6)?;
            let sales_price_cents: i64 = r.get(7)?;
            let qty_on_po = *po_qty_map.get(&item_id).unwrap_or(&0);
            let qty_on_so = *so_qty_map.get(&item_id).unwrap_or(&0);
            let asset_value_cents = qty_on_hand * avg_cost_cents;
            let needs_reorder = qty_on_hand <= reorder_point;
            Ok(InventoryStockStatusRow {
                item_id,
                sku: r.get(1)?,
                name: r.get(2)?,
                item_type: r.get(3)?,
                qty_on_hand,
                reorder_point,
                qty_on_po,
                qty_on_so,
                avg_cost_cents,
                sales_price_cents,
                asset_value_cents,
                needs_reorder,
            })
        }).map_err(db_err)?;

        for item in mapped {
            let row = item.map_err(db_err)?;
            total_asset_value_cents += row.asset_value_cents;
            if row.needs_reorder {
                reorder_alert_count += 1;
            }
            rows.push(row);
        }

        Ok(InventoryStockStatusReport {
            as_of_date: as_of,
            execution_time_us: timer.elapsed().as_micros() as u64,
            rows,
            total_asset_value_cents,
            reorder_alert_count,
        })
    }

    pub fn get_unbilled_job_costs_report(
        &self,
        as_of_date: &str,
    ) -> LedgerResult<UnbilledJobCostsReport> {
        let as_of = if as_of_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(as_of_date).map_err(db_err)?;
            as_of_date.trim().to_string()
        };
        let timer = Instant::now();
        let mut rows = Vec::new();

        // 1. Billable Vendor Bill lines
        {
            let mut stmt = self.sqlite.prepare(
                "SELECT vb.id, vb.bill_number, vb.bill_date, vbl.customer_job_id,
                        COALESCE(vbl.customer_job_name, c.name, 'Customer'),
                        vb.vendor_name, vbl.description, vbl.amount_cents
                 FROM vendor_bill_lines vbl
                 JOIN vendor_bills vb ON vb.id = vbl.bill_id
                 LEFT JOIN customers c ON c.id = vbl.customer_job_id
                 WHERE vbl.is_billable = 1 AND vbl.customer_job_id IS NOT NULL
                   AND vb.status != 'VOIDED' AND vb.bill_date <= ?1
                 ORDER BY vb.bill_date DESC",
            ).map_err(db_err)?;
            let mapped = stmt.query_map(params![as_of], |r| {
                Ok(UnbilledJobCostRow {
                    source_type: "VENDOR_BILL".into(),
                    source_id: r.get(0)?,
                    doc_number: r.get(1)?,
                    tx_date: r.get(2)?,
                    customer_id: r.get(3)?,
                    customer_name: r.get(4)?,
                    vendor_or_worker: r.get(5)?,
                    description: r.get(6)?,
                    amount_cents: r.get(7)?,
                })
            }).map_err(db_err)?;
            for item in mapped {
                rows.push(item.map_err(db_err)?);
            }
        }

        // 2. Billable Direct Disbursement (Check / CC) lines
        {
            let mut stmt = self.sqlite.prepare(
                "SELECT dd.id, dd.doc_number, dd.disbursement_date, ddl.customer_job_id,
                        COALESCE(ddl.customer_job_name, c.name, 'Customer'),
                        dd.payee_name, ddl.description, ddl.amount_cents
                 FROM direct_disbursement_lines ddl
                 JOIN direct_disbursements dd ON dd.id = ddl.disbursement_id
                 LEFT JOIN customers c ON c.id = ddl.customer_job_id
                 WHERE ddl.is_billable = 1 AND ddl.customer_job_id IS NOT NULL
                   AND dd.disbursement_date <= ?1
                 ORDER BY dd.disbursement_date DESC",
            ).map_err(db_err)?;
            let mapped = stmt.query_map(params![as_of], |r| {
                Ok(UnbilledJobCostRow {
                    source_type: "CHECK_OR_CC".into(),
                    source_id: r.get(0)?,
                    doc_number: r.get(1)?,
                    tx_date: r.get(2)?,
                    customer_id: r.get(3)?,
                    customer_name: r.get(4)?,
                    vendor_or_worker: r.get(5)?,
                    description: r.get(6)?,
                    amount_cents: r.get(7)?,
                })
            }).map_err(db_err)?;
            for item in mapped {
                rows.push(item.map_err(db_err)?);
            }
        }

        // 3. Unbilled Time Entries
        {
            let mut stmt = self.sqlite.prepare(
                "SELECT t.id, t.activity_date, t.customer_id, c.name, t.worker_name,
                        t.description, (t.duration_minutes * t.hourly_rate_cents) / 60
                 FROM time_entries t
                 JOIN customers c ON c.id = t.customer_id
                 WHERE t.is_billable = 1 AND t.billing_status = 'UNBILLED' AND t.activity_date <= ?1
                 ORDER BY t.activity_date DESC",
            ).map_err(db_err)?;
            let mapped = stmt.query_map(params![as_of], |r| {
                Ok(UnbilledJobCostRow {
                    source_type: "TIME_ACTIVITY".into(),
                    source_id: r.get(0)?,
                    doc_number: "TIME".into(),
                    tx_date: r.get(1)?,
                    customer_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    vendor_or_worker: r.get(4)?,
                    description: r.get(5)?,
                    amount_cents: r.get(6)?,
                })
            }).map_err(db_err)?;
            for item in mapped {
                rows.push(item.map_err(db_err)?);
            }
        }

        rows.sort_by(|a, b| b.tx_date.cmp(&a.tx_date));
        let total_unbilled_cents: i64 = rows.iter().map(|r| r.amount_cents).sum();

        Ok(UnbilledJobCostsReport {
            as_of_date: as_of,
            execution_time_us: timer.elapsed().as_micros() as u64,
            rows,
            total_unbilled_cents,
        })
    }

    pub fn get_transaction_list_report(
        &self,
        start_date: &str,
        end_date: &str,
        include_voided_only: bool,
    ) -> LedgerResult<TransactionListReport> {
        let start = if start_date.trim().is_empty() {
            "2026-01-01".to_string()
        } else {
            validate_iso_date(start_date).map_err(db_err)?;
            start_date.trim().to_string()
        };
        let end = if end_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(end_date).map_err(db_err)?;
            end_date.trim().to_string()
        };
        let timer = Instant::now();

        let status_filter = if include_voided_only {
            "je.status = 'VOIDED'"
        } else {
            "je.status != 'DRAFT'"
        };

        let sql = format!(
            "SELECT je.id, je.entry_number, je.entry_date, je.source_type, je.status, je.memo,
                    COALESCE(GROUP_CONCAT(a.code || ' ' || a.name, ' · '), ''),
                    COALESCE(SUM(jl.debit_cents), 0),
                    COALESCE(SUM(jl.credit_cents), 0),
                    je.created_at
             FROM journal_entries je
             LEFT JOIN journal_lines jl ON jl.journal_entry_id = je.id
             LEFT JOIN accounts a ON a.id = jl.account_id
             WHERE {} AND je.entry_date BETWEEN ?1 AND ?2
             GROUP BY je.id
             ORDER BY je.entry_date DESC, je.entry_number DESC",
            status_filter
        );

        let mut stmt = self.sqlite.prepare(&sql).map_err(db_err)?;
        let mut rows = Vec::new();
        let mut total_amount_cents = 0i64;

        let mapped = stmt.query_map(params![start, end], |r| {
            Ok(TransactionListRow {
                journal_entry_id: r.get(0)?,
                entry_number: r.get(1)?,
                entry_date: r.get(2)?,
                source_type: r.get(3)?,
                status: r.get(4)?,
                memo: r.get(5)?,
                account_summary: r.get(6)?,
                total_debit_cents: r.get(7)?,
                total_credit_cents: r.get(8)?,
                created_at: r.get(9)?,
            })
        }).map_err(db_err)?;

        for item in mapped {
            let row = item.map_err(db_err)?;
            total_amount_cents += row.total_debit_cents;
            rows.push(row);
        }

        Ok(TransactionListReport {
            start_date: start,
            end_date: end,
            include_voided_only,
            execution_time_us: timer.elapsed().as_micros() as u64,
            rows,
            total_amount_cents,
        })
    }

    pub fn get_audit_trail_report(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<AuditTrailReport> {
        let start = if start_date.trim().is_empty() {
            "2026-01-01".to_string()
        } else {
            validate_iso_date(start_date).map_err(db_err)?;
            start_date.trim().to_string()
        };
        let end = if end_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(end_date).map_err(db_err)?;
            end_date.trim().to_string()
        };
        let timer = Instant::now();

        let mut stmt = self.sqlite.prepare(
            "SELECT id, event_type, entity_type, entity_id, summary, created_at
             FROM audit_log
             WHERE substr(created_at, 1, 10) BETWEEN ?1 AND ?2
             ORDER BY created_at DESC
             LIMIT 500",
        ).map_err(db_err)?;

        let mut rows = Vec::new();
        let mapped = stmt.query_map(params![start, end], |r| {
            Ok(AuditTrailRow {
                id: r.get(0)?,
                event_type: r.get(1)?,
                entity_type: r.get(2)?,
                entity_id: r.get(3)?,
                summary: r.get(4)?,
                created_at: r.get(5)?,
            })
        }).map_err(db_err)?;
        for item in mapped {
            rows.push(item.map_err(db_err)?);
        }

        Ok(AuditTrailReport {
            start_date: start,
            end_date: end,
            execution_time_us: timer.elapsed().as_micros() as u64,
            rows,
        })
    }

    pub fn list_memorized_reports(&self) -> LedgerResult<Vec<MemorizedReport>> {
        let mut stmt = self.sqlite.prepare(
            "SELECT id, name, group_name, report_type, basis, engine, start_date, end_date, as_of_date, notes, created_at
             FROM memorized_reports
             ORDER BY group_name ASC, name ASC",
        ).map_err(db_err)?;
        let mapped = stmt.query_map([], |r| {
            Ok(MemorizedReport {
                id: r.get(0)?,
                name: r.get(1)?,
                group_name: r.get(2)?,
                report_type: r.get(3)?,
                basis: r.get(4)?,
                engine: r.get(5)?,
                start_date: r.get(6)?,
                end_date: r.get(7)?,
                as_of_date: r.get(8)?,
                notes: r.get(9)?,
                created_at: r.get(10)?,
            })
        }).map_err(db_err)?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn save_memorized_report(
        &mut self,
        input: NewMemorizedReportInput,
    ) -> LedgerResult<MemorizedReport> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Memorized report name is required".into(),
            ));
        }
        let group_name = if input.group_name.trim().is_empty() {
            "General".to_string()
        } else {
            input.group_name.trim().to_string()
        };
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        self.sqlite.execute(
            "INSERT INTO memorized_reports (id, name, group_name, report_type, basis, engine, start_date, end_date, as_of_date, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(name) DO UPDATE SET
               group_name = excluded.group_name,
               report_type = excluded.report_type,
               basis = excluded.basis,
               engine = excluded.engine,
               start_date = excluded.start_date,
               end_date = excluded.end_date,
               as_of_date = excluded.as_of_date,
               notes = excluded.notes",
            params![
                id,
                name,
                group_name,
                input.report_type.trim(),
                input.basis.trim(),
                input.engine.trim(),
                input.start_date.trim(),
                input.end_date.trim(),
                input.as_of_date.trim(),
                input.notes.trim(),
                now
            ],
        ).map_err(db_err)?;

        let row = self.sqlite.query_row(
            "SELECT id, name, group_name, report_type, basis, engine, start_date, end_date, as_of_date, notes, created_at
             FROM memorized_reports WHERE name = ?1",
            params![name],
            |r| {
                Ok(MemorizedReport {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    group_name: r.get(2)?,
                    report_type: r.get(3)?,
                    basis: r.get(4)?,
                    engine: r.get(5)?,
                    start_date: r.get(6)?,
                    end_date: r.get(7)?,
                    as_of_date: r.get(8)?,
                    notes: r.get(9)?,
                    created_at: r.get(10)?,
                })
            },
        ).map_err(db_err)?;
        Ok(row)
    }

    pub fn delete_memorized_report(&mut self, id: &str) -> LedgerResult<()> {
        self.sqlite
            .execute("DELETE FROM memorized_reports WHERE id = ?1", params![id]).map_err(db_err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    #[test]
    fn test_extended_reports_and_memorized_reports() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Extended Reports Co".into(),
                legal_name: "Extended Reports Co LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        let pnl_period = storage
            .get_profit_and_loss_by_period(
                "2026-01-01",
                "2026-06-30",
                AccountingBasis::Accrual,
                PeriodGranularity::Quarterly,
                ReportEngine::DuckDb,
            )
            .unwrap();
        assert_eq!(pnl_period.period_labels, vec!["Q1 2026", "Q2 2026"]);

        let sales = storage
            .get_sales_breakdown_report("CUSTOMER", "2026-01-01", "2026-12-31", ReportEngine::Sqlite)
            .unwrap();
        assert_eq!(sales.dimension, "CUSTOMER");

        let open_inv = storage.get_open_invoices_report("2026-12-31").unwrap();
        assert!(open_inv.total_open_balance_cents >= 0);

        let unpaid_bills = storage.get_unpaid_bills_report("2026-12-31").unwrap();
        assert!(unpaid_bills.total_unpaid_cents >= 0);

        let stock = storage.get_inventory_stock_status_report("2026-12-31").unwrap();
        assert!(stock.total_asset_value_cents >= 0);

        let unbilled = storage.get_unbilled_job_costs_report("2026-12-31").unwrap();
        assert!(unbilled.total_unbilled_cents >= 0);

        let tx_list = storage
            .get_transaction_list_report("2026-01-01", "2026-12-31", false)
            .unwrap();
        assert!(!tx_list.rows.is_empty());

        let audit = storage
            .get_audit_trail_report("2020-01-01", "2030-12-31")
            .unwrap();
        assert!(!audit.rows.is_empty());

        let saved = storage
            .save_memorized_report(NewMemorizedReportInput {
                name: "Q1-Q2 P&L Quarterly".into(),
                group_name: "Month-End Close".into(),
                report_type: "PNL_PERIOD".into(),
                basis: "Accrual".into(),
                engine: "DuckDb".into(),
                start_date: "2026-01-01".into(),
                end_date: "2026-06-30".into(),
                as_of_date: "2026-06-30".into(),
                notes: "Quarterly board pack".into(),
            })
            .unwrap();
        let list = storage.list_memorized_reports().unwrap();
        assert_eq!(list.len(), 1);
        storage.delete_memorized_report(&saved.id).unwrap();
        assert!(storage.list_memorized_reports().unwrap().is_empty());
    }
}
