use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{
    validate_iso_date, AccountSubtype, AccountType, CreditMemo, CreditMemoLine, Estimate,
    EstimateLine, GlobalFindResultRow, Invoice, JobProfitabilityReport, JobProfitabilityRow,
    LedgerError, LedgerResult, NewCreditMemoInput, NewEstimateInput, NewInvoiceInput,
    NewInvoiceLineInput, NewJournalEntryInput, NewJournalLineInput, NewPurchaseOrderInput,
    NewPurchaseOrderLineInput, NewSalesReceiptInput, NewVendorBillInput, NewVendorBillLineInput,
    NewVendorCreditInput, PnlByClassAccountRow, ProfitAndLossByClassReport, PurchaseOrder,
    PurchaseOrderLine, ReportEngine, SalesReceipt, SalesReceiptLine, VendorBill, VendorCredit,
    VendorCreditLine,
};
use rusqlite::{params, OptionalExtension};
use std::collections::{BTreeSet, HashMap};
use std::str::FromStr;
use std::time::Instant;
use uuid::Uuid;

impl LedgerStorage {
    pub(crate) fn next_doc_number(&self, table: &str, column: &str, prefix: &str) -> LedgerResult<String> {
        let count_sql = format!("SELECT COUNT(*) FROM {}", table);
        let count: i64 = self
            .sqlite
            .query_row(&count_sql, [], |r| r.get(0))
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let check_sql = format!("SELECT id FROM {} WHERE {} = ?1", table, column);
        let mut candidate_num = 1001 + count;
        loop {
            let candidate = format!("{}-{}", prefix, candidate_num);
            let exists: Option<String> = self
                .sqlite
                .query_row(&check_sql, params![candidate], |r| r.get(0))
                .optional()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            if exists.is_none() {
                return Ok(candidate);
            }
            candidate_num += 1;
        }
    }

    /// Ensures existing sample companies created prior to Phase 8 automatically receive sample
    /// Estimates, Sales Receipts, Credit Memos, Purchase Orders, and Vendor Credits.
    pub fn ensure_phase8_sample_data_seeded(&mut self) -> LedgerResult<()> {
        let est_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM estimates", [], |r| r.get(0))
            .unwrap_or(0);
        let po_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM purchase_orders", [], |r| r.get(0))
            .unwrap_or(0);
        if est_count > 0 || po_count > 0 {
            return Ok(());
        }
        let inv_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM invoices", [], |r| r.get(0))
            .unwrap_or(0);
        if inv_count > 0 {
            let _ = self.seed_sample_commercial_data();
        }
        Ok(())
    }

    pub fn seed_sample_commercial_data(&mut self) -> LedgerResult<()> {
        let customers = self.list_customers()?;
        let vendors = self.list_vendors()?;
        let items = self.list_items()?;
        if customers.is_empty() || vendors.is_empty() {
            return Ok(());
        }

        let cust1 = &customers[0];
        let cust2 = customers.get(1).unwrap_or(cust1);
        let vend1 = &vendors[0];
        let vend2 = vendors.get(1).unwrap_or(vend1);

        let default_item_name = items
            .first()
            .map(|i| i.name.clone())
            .unwrap_or_else(|| "Consulting & Engineering".to_string());
        let default_item_id = items.first().map(|i| i.id.clone());

        let inc_id = self.resolve_or_create_system_account(
            "4000",
            "Service & Consulting Revenue",
            AccountSubtype::Income,
        )?;
        let exp_id = self.resolve_or_create_system_account(
            "6100",
            "Contractors & Professional Fees",
            AccountSubtype::Expense,
        )?;
        let cloud_exp_id = self
            .sqlite
            .query_row(
                "SELECT id FROM accounts WHERE code = '6700' LIMIT 1",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| exp_id.clone());

        let est_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM estimates", [], |r| r.get(0))
            .unwrap_or(0);
        if est_count == 0 {
            let _ = self.create_estimate(NewEstimateInput {
                estimate_number: Some("EST-1001".to_string()),
                customer_id: cust1.id.clone(),
                estimate_date: "2026-11-01".to_string(),
                expiration_date: "2026-12-01".to_string(),
                memo: "2027 Phase 1 Enterprise Platform Modernization Proposal".to_string(),
                customer_message:
                    "Proposal valid for 30 days. Includes architecture blueprint & rollout."
                        .to_string(),
                tax_rate_bps: 0,
                lines: vec![
                    NewInvoiceLineInput {
                        item_id: default_item_id.clone(),
                        item_name: default_item_name.clone(),
                        description:
                            "Enterprise Discovery & High-Availability Architecture Blueprint"
                                .to_string(),
                        quantity_hundredths: 100,
                        unit_price_cents: 1_450_000,
                        amount_cents: 1_450_000,
                        income_account_id: Some(inc_id.clone()),
                        class_name: Some("Enterprise".to_string()),
                        is_taxable: false,
                    },
                    NewInvoiceLineInput {
                        item_id: None,
                        item_name: "Zero-Downtime Migration Sprint".to_string(),
                        description: "40 hrs @ $225.00/hr".to_string(),
                        quantity_hundredths: 4000,
                        unit_price_cents: 22_500,
                        amount_cents: 900_000,
                        income_account_id: Some(inc_id.clone()),
                        class_name: Some("Enterprise".to_string()),
                        is_taxable: false,
                    },
                ],
            });

            let _ = self.create_estimate(NewEstimateInput {
                estimate_number: Some("EST-1002".to_string()),
                customer_id: cust2.id.clone(),
                estimate_date: "2026-11-03".to_string(),
                expiration_date: "2026-12-03".to_string(),
                memo: "Telemetry & Real-Time Analytics Pipeline Quote".to_string(),
                customer_message: "Looking forward to partnering on your Q4 data platform."
                    .to_string(),
                tax_rate_bps: 0,
                lines: vec![NewInvoiceLineInput {
                    item_id: default_item_id.clone(),
                    item_name: default_item_name.clone(),
                    description: "DuckDB + Rust Streaming Telemetry Integration".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 680_000,
                    amount_cents: 680_000,
                    income_account_id: Some(inc_id.clone()),
                    class_name: Some("Commercial".to_string()),
                    is_taxable: false,
                }],
            });
        }

        let sr_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM sales_receipts", [], |r| r.get(0))
            .unwrap_or(0);
        if sr_count == 0 {
            let _ = self.create_sales_receipt(NewSalesReceiptInput {
                receipt_number: Some("SR-1001".to_string()),
                customer_id: cust2.id.clone(),
                receipt_date: "2026-11-03".to_string(),
                payment_method: "CREDIT_CARD".to_string(),
                reference_number: "STRIPE-9941".to_string(),
                deposit_to_account_id: None, // defaults to 1200 Undeposited Funds
                memo: "On-site Architecture Workshop & Emergency Diagnostics (Point-of-Sale)"
                    .to_string(),
                tax_rate_bps: 0,
                lines: vec![NewInvoiceLineInput {
                    item_id: default_item_id.clone(),
                    item_name: default_item_name.clone(),
                    description: "Full-Day Executive Technical Workshop".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 175_000,
                    amount_cents: 175_000,
                    income_account_id: Some(inc_id.clone()),
                    class_name: Some("Commercial".to_string()),
                    is_taxable: false,
                }],
            });
        }

        let cm_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM credit_memos", [], |r| r.get(0))
            .unwrap_or(0);
        if cm_count == 0 {
            let _ = self.create_credit_memo(NewCreditMemoInput {
                credit_memo_number: Some("CM-1001".to_string()),
                customer_id: cust1.id.clone(),
                credit_date: "2026-11-04".to_string(),
                ar_account_id: None,
                memo: "Courtesy SLA Service Credit — Maintenance Window Adjustment".to_string(),
                tax_rate_bps: 0,
                apply_to_invoice_id: None,
                lines: vec![NewInvoiceLineInput {
                    item_id: default_item_id.clone(),
                    item_name: default_item_name.clone(),
                    description: "Courtesy promotional credit on Q4 retainer".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 50_000,
                    amount_cents: 50_000,
                    income_account_id: Some(inc_id),
                    class_name: Some("Enterprise".to_string()),
                    is_taxable: false,
                }],
            });
        }

        let po_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM purchase_orders", [], |r| r.get(0))
            .unwrap_or(0);
        if po_count == 0 {
            let _ = self.create_purchase_order(NewPurchaseOrderInput {
                po_number: Some("PO-1001".to_string()),
                vendor_id: vend1.id.clone(),
                po_date: "2026-11-02".to_string(),
                expected_date: "2026-11-18".to_string(),
                memo: "Dedicated GPU Build Nodes & NVMe Storage Array".to_string(),
                lines: vec![NewPurchaseOrderLineInput {
                    expense_account_id: cloud_exp_id.clone(),
                    item_id: default_item_id.clone(),
                    item_name: Some("Enterprise Build Cluster Hardware".to_string()),
                    description: "2x Rackmount Compute Nodes + High-IOPS NVMe Array".to_string(),
                    quantity: 2,
                    unit_cost_cents: 185_000,
                    amount_cents: 370_000,
                    customer_job_id: Some(cust1.id.clone()),
                    class_name: Some("Enterprise".to_string()),
                }],
            });

            let _ = self.create_purchase_order(NewPurchaseOrderInput {
                po_number: Some("PO-1002".to_string()),
                vendor_id: vend2.id.clone(),
                po_date: "2026-11-04".to_string(),
                expected_date: "2026-11-25".to_string(),
                memo: "Q4 Print & Packaging Collateral".to_string(),
                lines: vec![NewPurchaseOrderLineInput {
                    expense_account_id: exp_id,
                    item_id: default_item_id,
                    item_name: Some("Design & Print Production".to_string()),
                    description: "Trade show booth graphics & technical data sheets".to_string(),
                    quantity: 1,
                    unit_cost_cents: 120_000,
                    amount_cents: 120_000,
                    customer_job_id: Some(cust2.id.clone()),
                    class_name: Some("Commercial".to_string()),
                }],
            });
        }

        let vc_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM vendor_credits", [], |r| r.get(0))
            .unwrap_or(0);
        if vc_count == 0 {
            let _ = self.create_vendor_credit(NewVendorCreditInput {
                credit_number: Some("VC-1001".to_string()),
                vendor_id: vend1.id.clone(),
                ref_no: "CR-AWS-1104".to_string(),
                credit_date: "2026-11-04".to_string(),
                ap_account_id: None,
                memo: "Reserved Instance Volume Discount Credit".to_string(),
                apply_to_bill_id: None,
                lines: vec![NewVendorBillLineInput {
                    expense_account_id: cloud_exp_id,
                    item_id: None,
                    item_name: None,
                    description: "November committed-use discount credit".to_string(),
                    amount_cents: 25_000,
                    customer_job_id: None,
                    is_billable: false,
                    class_name: Some("Enterprise".to_string()),
                }],
            });
        }

        Ok(())
    }

    // =========================================================================
    // 1. Customer Estimates (Non-Posting Quotes -> 1-Click Convert to Invoice)
    // =========================================================================

    pub fn list_estimates(&mut self) -> LedgerResult<Vec<Estimate>> {
        let _ = self.ensure_phase8_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT e.id, e.estimate_number, e.customer_id, e.customer_name,
                        e.estimate_date, e.expiration_date, e.status, e.memo,
                        e.customer_message, e.subtotal_cents, e.tax_rate_bps,
                        e.tax_cents, e.total_cents, e.converted_invoice_id,
                        inv.invoice_number, e.created_at
                 FROM estimates e
                 LEFT JOIN invoices inv ON inv.id = e.converted_invoice_id
                 ORDER BY e.estimate_date DESC, e.estimate_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(Estimate {
                    id: row.get(0)?,
                    estimate_number: row.get(1)?,
                    customer_id: row.get(2)?,
                    customer_name: row.get(3)?,
                    estimate_date: row.get(4)?,
                    expiration_date: row.get(5)?,
                    status: row.get(6)?,
                    memo: row.get(7)?,
                    customer_message: row.get(8)?,
                    subtotal_cents: row.get(9)?,
                    tax_rate_bps: row.get(10)?,
                    tax_cents: row.get(11)?,
                    total_cents: row.get(12)?,
                    converted_invoice_id: row.get(13)?,
                    converted_invoice_number: row.get(14)?,
                    created_at: row.get(15)?,
                    lines: Vec::new(),
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut estimates = Vec::new();
        for r in rows {
            estimates.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        let mut line_stmt = self
            .sqlite
            .prepare(
                "SELECT id, estimate_id, line_number, item_id, item_name, description,
                        quantity_hundredths, unit_price_cents, amount_cents,
                        income_account_id, class_name, is_taxable
                 FROM estimate_lines
                 WHERE estimate_id = ?1
                 ORDER BY line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        for est in &mut estimates {
            let line_rows = line_stmt
                .query_map(params![est.id], |row| {
                    Ok(EstimateLine {
                        id: row.get(0)?,
                        estimate_id: row.get(1)?,
                        line_number: row.get::<_, i64>(2)? as usize,
                        item_id: row.get(3)?,
                        item_name: row.get(4)?,
                        description: row.get(5)?,
                        quantity_hundredths: row.get(6)?,
                        unit_price_cents: row.get(7)?,
                        amount_cents: row.get(8)?,
                        income_account_id: row.get(9)?,
                        class_name: row.get(10)?,
                        is_taxable: row.get::<_, i64>(11)? != 0,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for lr in line_rows {
                est.lines
                    .push(lr.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        Ok(estimates)
    }

    pub fn create_estimate(&mut self, input: NewEstimateInput) -> LedgerResult<Estimate> {
        validate_iso_date(&input.estimate_date)?;
        if !input.expiration_date.trim().is_empty() {
            validate_iso_date(&input.expiration_date)?;
        }
        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Estimate must contain at least one line item".to_string(),
            ));
        }

        let customer: (String, String) = self
            .sqlite
            .query_row(
                "SELECT id, name FROM customers WHERE id = ?1",
                params![input.customer_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Customer '{}' not found", input.customer_id))
            })?;

        let estimate_number = match input.estimate_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_doc_number("estimates", "estimate_number", "EST")?,
        };

        let default_income_id = self.resolve_or_create_system_account(
            "4000",
            "Service & Consulting Revenue",
            AccountSubtype::Income,
        )?;

        let mut subtotal_cents = 0i64;
        let mut taxable_subtotal_cents = 0i64;
        let mut resolved_lines = Vec::with_capacity(input.lines.len());

        for line in &input.lines {
            let amt = if line.amount_cents != 0 {
                line.amount_cents
            } else {
                (line.quantity_hundredths * line.unit_price_cents) / 100
            };
            if amt <= 0 {
                return Err(LedgerError::Validation(
                    "Estimate line amount must be greater than $0.00".to_string(),
                ));
            }
            subtotal_cents += amt;
            if line.is_taxable {
                taxable_subtotal_cents += amt;
            }
            let inc_acc_id = line
                .income_account_id
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| default_income_id.clone());
            resolved_lines.push((line.clone(), amt, inc_acc_id));
        }

        let tax_rate_bps = input.tax_rate_bps.max(0);
        let tax_cents = (taxable_subtotal_cents * tax_rate_bps + 5000) / 10_000;
        let total_cents = subtotal_cents + tax_cents;
        let estimate_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let exp_date = if input.expiration_date.trim().is_empty() {
            input.estimate_date.trim().to_string()
        } else {
            input.expiration_date.trim().to_string()
        };

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO estimates (
                    id, estimate_number, customer_id, customer_name, estimate_date,
                    expiration_date, status, memo, customer_message, subtotal_cents,
                    tax_rate_bps, tax_cents, total_cents, converted_invoice_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'ACTIVE', ?7, ?8, ?9, ?10, ?11, ?12, NULL, ?13)",
                params![
                    estimate_id,
                    estimate_number,
                    customer.0,
                    customer.1,
                    input.estimate_date.trim(),
                    exp_date,
                    input.memo.trim(),
                    input.customer_message.trim(),
                    subtotal_cents,
                    tax_rate_bps,
                    tax_cents,
                    total_cents,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to insert estimate: {}", e)))?;

            for (idx, (line, amt, inc_acc_id)) in resolved_lines.iter().enumerate() {
                tx.execute(
                    "INSERT INTO estimate_lines (
                        id, estimate_id, line_number, item_id, item_name, description,
                        quantity_hundredths, unit_price_cents, amount_cents,
                        income_account_id, class_name, is_taxable
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        Uuid::new_v4().to_string(),
                        estimate_id,
                        (idx + 1) as i64,
                        line.item_id,
                        line.item_name.trim(),
                        line.description.trim(),
                        line.quantity_hundredths.max(1),
                        line.unit_price_cents,
                        amt,
                        inc_acc_id,
                        line.class_name,
                        if line.is_taxable { 1 } else { 0 }
                    ],
                )
                .map_err(|e| {
                    LedgerError::Storage(format!("Failed to insert estimate line: {}", e))
                })?;
            }

            Self::record_audit(
                &tx,
                "ESTIMATE_CREATED",
                "ESTIMATE",
                &estimate_id,
                &format!(
                    "Created Estimate {} for {} (${:.2})",
                    estimate_number,
                    customer.1,
                    total_cents as f64 / 100.0
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        self.list_estimates()?
            .into_iter()
            .find(|e| e.id == estimate_id)
            .ok_or_else(|| LedgerError::NotFound("Estimate missing after creation".to_string()))
    }

    pub fn convert_estimate_to_invoice(&mut self, estimate_id: &str) -> LedgerResult<Invoice> {
        let est = self
            .list_estimates()?
            .into_iter()
            .find(|e| e.id == estimate_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Estimate '{}' not found", estimate_id))
            })?;

        if est.status == "CONVERTED" {
            return Err(LedgerError::Validation(format!(
                "Estimate {} has already been converted to Invoice {}",
                est.estimate_number,
                est.converted_invoice_number
                    .unwrap_or_else(|| "UNKNOWN".to_string())
            )));
        }

        let invoice_lines: Vec<NewInvoiceLineInput> = est
            .lines
            .iter()
            .map(|l| NewInvoiceLineInput {
                item_id: l.item_id.clone(),
                item_name: l.item_name.clone(),
                description: l.description.clone(),
                quantity_hundredths: l.quantity_hundredths,
                unit_price_cents: l.unit_price_cents,
                amount_cents: l.amount_cents,
                income_account_id: Some(l.income_account_id.clone()),
                class_name: l.class_name.clone(),
                is_taxable: l.is_taxable,
            })
            .collect();

        let memo = if est.memo.trim().is_empty() {
            format!("Converted from Estimate {}", est.estimate_number)
        } else {
            format!("{} (From {})", est.memo.trim(), est.estimate_number)
        };

        let invoice = self.create_invoice(NewInvoiceInput {
            invoice_number: None,
            customer_id: est.customer_id.clone(),
            invoice_date: est.estimate_date.clone(),
            due_date: est.expiration_date.clone(),
            terms: "Net 15".to_string(),
            ar_account_id: None,
            memo,
            customer_message: est.customer_message.clone(),
            tax_rate_bps: est.tax_rate_bps,
            post_immediately: true,
            lines: invoice_lines,
        })?;

        self.sqlite
            .execute(
                "UPDATE estimates
                 SET status = 'CONVERTED', converted_invoice_id = ?1
                 WHERE id = ?2",
                params![invoice.id, est.id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(invoice)
    }

    // =========================================================================
    // 2. Customer Sales Receipts (Immediate Point-of-Sale Payment -> Deposit/UF)
    // =========================================================================

    pub fn list_sales_receipts(&mut self) -> LedgerResult<Vec<SalesReceipt>> {
        let _ = self.ensure_phase8_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT sr.id, sr.receipt_number, sr.customer_id, sr.customer_name,
                        sr.receipt_date, sr.payment_method, sr.reference_number,
                        sr.deposit_to_account_id, COALESCE(a.name, 'Undeposited Funds'),
                        sr.memo, sr.subtotal_cents, sr.tax_rate_bps, sr.tax_cents,
                        sr.total_cents, sr.journal_entry_id, sr.created_at
                 FROM sales_receipts sr
                 LEFT JOIN accounts a ON a.id = sr.deposit_to_account_id
                 ORDER BY sr.receipt_date DESC, sr.receipt_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(SalesReceipt {
                    id: row.get(0)?,
                    receipt_number: row.get(1)?,
                    customer_id: row.get(2)?,
                    customer_name: row.get(3)?,
                    receipt_date: row.get(4)?,
                    payment_method: row.get(5)?,
                    reference_number: row.get(6)?,
                    deposit_to_account_id: row.get(7)?,
                    deposit_to_account_name: row.get(8)?,
                    memo: row.get(9)?,
                    subtotal_cents: row.get(10)?,
                    tax_rate_bps: row.get(11)?,
                    tax_cents: row.get(12)?,
                    total_cents: row.get(13)?,
                    journal_entry_id: row.get(14)?,
                    created_at: row.get(15)?,
                    lines: Vec::new(),
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut receipts = Vec::new();
        for r in rows {
            receipts.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        let mut line_stmt = self
            .sqlite
            .prepare(
                "SELECT id, receipt_id, line_number, item_id, item_name, description,
                        quantity_hundredths, unit_price_cents, amount_cents,
                        income_account_id, class_name, is_taxable
                 FROM sales_receipt_lines
                 WHERE receipt_id = ?1
                 ORDER BY line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        for sr in &mut receipts {
            let line_rows = line_stmt
                .query_map(params![sr.id], |row| {
                    Ok(SalesReceiptLine {
                        id: row.get(0)?,
                        receipt_id: row.get(1)?,
                        line_number: row.get::<_, i64>(2)? as usize,
                        item_id: row.get(3)?,
                        item_name: row.get(4)?,
                        description: row.get(5)?,
                        quantity_hundredths: row.get(6)?,
                        unit_price_cents: row.get(7)?,
                        amount_cents: row.get(8)?,
                        income_account_id: row.get(9)?,
                        class_name: row.get(10)?,
                        is_taxable: row.get::<_, i64>(11)? != 0,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for lr in line_rows {
                sr.lines
                    .push(lr.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        Ok(receipts)
    }

    pub fn create_sales_receipt(
        &mut self,
        input: NewSalesReceiptInput,
    ) -> LedgerResult<SalesReceipt> {
        validate_iso_date(&input.receipt_date)?;
        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Sales Receipt must contain at least one line item".to_string(),
            ));
        }

        let customer: (String, String) = self
            .sqlite
            .query_row(
                "SELECT id, name FROM customers WHERE id = ?1",
                params![input.customer_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Customer '{}' not found", input.customer_id))
            })?;

        let receipt_number = match input.receipt_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_doc_number("sales_receipts", "receipt_number", "SR")?,
        };

        let deposit_to_account_id = match input.deposit_to_account_id {
            Some(ref id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => self.resolve_or_create_system_account(
                "1200",
                "Undeposited Funds",
                AccountSubtype::OtherCurrentAsset,
            )?,
        };

        let default_income_id = self.resolve_or_create_system_account(
            "4000",
            "Service & Consulting Revenue",
            AccountSubtype::Income,
        )?;

        let mut subtotal_cents = 0i64;
        let mut taxable_subtotal_cents = 0i64;
        let mut resolved_lines = Vec::with_capacity(input.lines.len());

        for line in &input.lines {
            let amt = if line.amount_cents != 0 {
                line.amount_cents
            } else {
                (line.quantity_hundredths * line.unit_price_cents) / 100
            };
            if amt <= 0 {
                return Err(LedgerError::Validation(
                    "Sales Receipt line amount must be greater than $0.00".to_string(),
                ));
            }
            subtotal_cents += amt;
            if line.is_taxable {
                taxable_subtotal_cents += amt;
            }
            let inc_acc_id = line
                .income_account_id
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| default_income_id.clone());
            resolved_lines.push((line.clone(), amt, inc_acc_id));
        }

        let tax_rate_bps = input.tax_rate_bps.max(0);
        let tax_cents = (taxable_subtotal_cents * tax_rate_bps + 5000) / 10_000;
        let total_cents = subtotal_cents + tax_cents;

        let mut je_lines = Vec::with_capacity(resolved_lines.len() + 2);
        je_lines.push(NewJournalLineInput {
            account_id: deposit_to_account_id.clone(),
            description: format!("Sales Receipt {} — {}", receipt_number, customer.1),
            debit_cents: total_cents,
            credit_cents: 0,
        });

        for (line, amt, inc_acc_id) in &resolved_lines {
            let desc = if !line.description.trim().is_empty() {
                format!("{} — {}", line.item_name.trim(), line.description.trim())
            } else {
                line.item_name.trim().to_string()
            };
            je_lines.push(NewJournalLineInput {
                account_id: inc_acc_id.clone(),
                description: desc,
                debit_cents: 0,
                credit_cents: *amt,
            });
        }

        if tax_cents > 0 {
            let sales_tax_acc_id = self.resolve_or_create_system_account(
                "2200",
                "Sales Tax Payable",
                AccountSubtype::OtherCurrentLiability,
            )?;
            je_lines.push(NewJournalLineInput {
                account_id: sales_tax_acc_id,
                description: format!("Sales tax on {}", receipt_number),
                debit_cents: 0,
                credit_cents: tax_cents,
            });
        }

        let memo = if input.memo.trim().is_empty() {
            format!("Sales Receipt {} — {}", receipt_number, customer.1)
        } else {
            format!(
                "Sales Receipt {} — {} ({})",
                receipt_number,
                customer.1,
                input.memo.trim()
            )
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.receipt_date.trim().to_string(),
            memo,
            post_immediately: true,
            source_type: Some("SALES_RECEIPT".to_string()),
            lines: je_lines,
        })?;

        let receipt_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let method = if input.payment_method.trim().is_empty() {
            "CREDIT_CARD"
        } else {
            input.payment_method.trim()
        };

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO sales_receipts (
                    id, receipt_number, customer_id, customer_name, receipt_date,
                    payment_method, reference_number, deposit_to_account_id, memo,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    receipt_id,
                    receipt_number,
                    customer.0,
                    customer.1,
                    input.receipt_date.trim(),
                    method,
                    input.reference_number.trim(),
                    deposit_to_account_id,
                    input.memo.trim(),
                    subtotal_cents,
                    tax_rate_bps,
                    tax_cents,
                    total_cents,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to insert sales receipt: {}", e)))?;

            for (idx, (line, amt, inc_acc_id)) in resolved_lines.iter().enumerate() {
                tx.execute(
                    "INSERT INTO sales_receipt_lines (
                        id, receipt_id, line_number, item_id, item_name, description,
                        quantity_hundredths, unit_price_cents, amount_cents,
                        income_account_id, class_name, is_taxable
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        Uuid::new_v4().to_string(),
                        receipt_id,
                        (idx + 1) as i64,
                        line.item_id,
                        line.item_name.trim(),
                        line.description.trim(),
                        line.quantity_hundredths.max(1),
                        line.unit_price_cents,
                        amt,
                        inc_acc_id,
                        line.class_name,
                        if line.is_taxable { 1 } else { 0 }
                    ],
                )
                .map_err(|e| {
                    LedgerError::Storage(format!("Failed to insert sales receipt line: {}", e))
                })?;
            }

            Self::record_audit(
                &tx,
                "SALES_RECEIPT_CREATED",
                "SALES_RECEIPT",
                &receipt_id,
                &format!(
                    "Recorded Sales Receipt {} for {} (${:.2})",
                    receipt_number,
                    customer.1,
                    total_cents as f64 / 100.0
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        self.list_sales_receipts()?
            .into_iter()
            .find(|r| r.id == receipt_id)
            .ok_or_else(|| {
                LedgerError::NotFound("Sales Receipt missing after creation".to_string())
            })
    }

    // =========================================================================
    // 3. Customer Credit Memos (Reverses A/R & Applies Against Open Invoices)
    // =========================================================================

    pub fn list_credit_memos(&mut self) -> LedgerResult<Vec<CreditMemo>> {
        let _ = self.ensure_phase8_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT cm.id, cm.credit_memo_number, cm.customer_id, cm.customer_name,
                        cm.credit_date, cm.ar_account_id, cm.memo, cm.subtotal_cents,
                        cm.tax_rate_bps, cm.tax_cents, cm.total_cents,
                        cm.remaining_credit_cents, cm.status, cm.applied_invoice_id,
                        inv.invoice_number, cm.journal_entry_id, cm.created_at
                 FROM credit_memos cm
                 LEFT JOIN invoices inv ON inv.id = cm.applied_invoice_id
                 ORDER BY cm.credit_date DESC, cm.credit_memo_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(CreditMemo {
                    id: row.get(0)?,
                    credit_memo_number: row.get(1)?,
                    customer_id: row.get(2)?,
                    customer_name: row.get(3)?,
                    credit_date: row.get(4)?,
                    ar_account_id: row.get(5)?,
                    memo: row.get(6)?,
                    subtotal_cents: row.get(7)?,
                    tax_rate_bps: row.get(8)?,
                    tax_cents: row.get(9)?,
                    total_cents: row.get(10)?,
                    remaining_credit_cents: row.get(11)?,
                    status: row.get(12)?,
                    applied_invoice_id: row.get(13)?,
                    applied_invoice_number: row.get(14)?,
                    journal_entry_id: row.get(15)?,
                    created_at: row.get(16)?,
                    lines: Vec::new(),
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut memos = Vec::new();
        for r in rows {
            memos.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        let mut line_stmt = self
            .sqlite
            .prepare(
                "SELECT id, credit_memo_id, line_number, item_id, item_name, description,
                        quantity_hundredths, unit_price_cents, amount_cents,
                        income_account_id, class_name, is_taxable
                 FROM credit_memo_lines
                 WHERE credit_memo_id = ?1
                 ORDER BY line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        for cm in &mut memos {
            let line_rows = line_stmt
                .query_map(params![cm.id], |row| {
                    Ok(CreditMemoLine {
                        id: row.get(0)?,
                        credit_memo_id: row.get(1)?,
                        line_number: row.get::<_, i64>(2)? as usize,
                        item_id: row.get(3)?,
                        item_name: row.get(4)?,
                        description: row.get(5)?,
                        quantity_hundredths: row.get(6)?,
                        unit_price_cents: row.get(7)?,
                        amount_cents: row.get(8)?,
                        income_account_id: row.get(9)?,
                        class_name: row.get(10)?,
                        is_taxable: row.get::<_, i64>(11)? != 0,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for lr in line_rows {
                cm.lines
                    .push(lr.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        Ok(memos)
    }

    pub fn create_credit_memo(&mut self, input: NewCreditMemoInput) -> LedgerResult<CreditMemo> {
        validate_iso_date(&input.credit_date)?;
        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Credit Memo must contain at least one line item".to_string(),
            ));
        }

        let customer: (String, String) = self
            .sqlite
            .query_row(
                "SELECT id, name FROM customers WHERE id = ?1",
                params![input.customer_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Customer '{}' not found", input.customer_id))
            })?;

        let credit_memo_number = match input.credit_memo_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_doc_number("credit_memos", "credit_memo_number", "CM")?,
        };

        let ar_account_id = match input.ar_account_id {
            Some(ref id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => self.resolve_or_create_system_account(
                "1100",
                "Accounts Receivable (A/R)",
                AccountSubtype::AccountsReceivable,
            )?,
        };

        let default_income_id = self.resolve_or_create_system_account(
            "4000",
            "Service & Consulting Revenue",
            AccountSubtype::Income,
        )?;

        let mut subtotal_cents = 0i64;
        let mut taxable_subtotal_cents = 0i64;
        let mut resolved_lines = Vec::with_capacity(input.lines.len());

        for line in &input.lines {
            let amt = if line.amount_cents != 0 {
                line.amount_cents
            } else {
                (line.quantity_hundredths * line.unit_price_cents) / 100
            };
            if amt <= 0 {
                return Err(LedgerError::Validation(
                    "Credit Memo line amount must be greater than $0.00".to_string(),
                ));
            }
            subtotal_cents += amt;
            if line.is_taxable {
                taxable_subtotal_cents += amt;
            }
            let inc_acc_id = line
                .income_account_id
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| default_income_id.clone());
            resolved_lines.push((line.clone(), amt, inc_acc_id));
        }

        let tax_rate_bps = input.tax_rate_bps.max(0);
        let tax_cents = (taxable_subtotal_cents * tax_rate_bps + 5000) / 10_000;
        let total_cents = subtotal_cents + tax_cents;

        // Post balanced CREDIT_MEMO Journal Entry:
        // DEBIT Revenue (and Sales Tax Payable if any), CREDIT Accounts Receivable
        let mut je_lines = Vec::with_capacity(resolved_lines.len() + 2);
        for (line, amt, inc_acc_id) in &resolved_lines {
            let desc = if !line.description.trim().is_empty() {
                format!("{} — {}", line.item_name.trim(), line.description.trim())
            } else {
                line.item_name.trim().to_string()
            };
            je_lines.push(NewJournalLineInput {
                account_id: inc_acc_id.clone(),
                description: desc,
                debit_cents: *amt,
                credit_cents: 0,
            });
        }

        if tax_cents > 0 {
            let sales_tax_acc_id = self.resolve_or_create_system_account(
                "2200",
                "Sales Tax Payable",
                AccountSubtype::OtherCurrentLiability,
            )?;
            je_lines.push(NewJournalLineInput {
                account_id: sales_tax_acc_id,
                description: format!("Sales tax reversal on {}", credit_memo_number),
                debit_cents: tax_cents,
                credit_cents: 0,
            });
        }

        je_lines.push(NewJournalLineInput {
            account_id: ar_account_id.clone(),
            description: format!("Credit Memo {} — {}", credit_memo_number, customer.1),
            debit_cents: 0,
            credit_cents: total_cents,
        });

        let memo = if input.memo.trim().is_empty() {
            format!("Credit Memo {} — {}", credit_memo_number, customer.1)
        } else {
            format!(
                "Credit Memo {} — {} ({})",
                credit_memo_number,
                customer.1,
                input.memo.trim()
            )
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.credit_date.trim().to_string(),
            memo,
            post_immediately: true,
            source_type: Some("CREDIT_MEMO".to_string()),
            lines: je_lines,
        })?;

        let cm_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO credit_memos (
                    id, credit_memo_number, customer_id, customer_name, credit_date,
                    ar_account_id, memo, subtotal_cents, tax_rate_bps,
                    tax_cents, total_cents, remaining_credit_cents,
                    status, applied_invoice_id, journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, 'OPEN', NULL, ?12, ?13)",
                params![
                    cm_id,
                    credit_memo_number,
                    customer.0,
                    customer.1,
                    input.credit_date.trim(),
                    ar_account_id,
                    input.memo.trim(),
                    subtotal_cents,
                    tax_rate_bps,
                    tax_cents,
                    total_cents,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to insert credit memo: {}", e)))?;

            for (idx, (line, amt, inc_acc_id)) in resolved_lines.iter().enumerate() {
                tx.execute(
                    "INSERT INTO credit_memo_lines (
                        id, credit_memo_id, line_number, item_id, item_name, description,
                        quantity_hundredths, unit_price_cents, amount_cents,
                        income_account_id, class_name, is_taxable
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        Uuid::new_v4().to_string(),
                        cm_id,
                        (idx + 1) as i64,
                        line.item_id,
                        line.item_name.trim(),
                        line.description.trim(),
                        line.quantity_hundredths.max(1),
                        line.unit_price_cents,
                        amt,
                        inc_acc_id,
                        line.class_name,
                        if line.is_taxable { 1 } else { 0 }
                    ],
                )
                .map_err(|e| {
                    LedgerError::Storage(format!("Failed to insert credit memo line: {}", e))
                })?;
            }

            Self::record_audit(
                &tx,
                "CREDIT_MEMO_CREATED",
                "CREDIT_MEMO",
                &cm_id,
                &format!(
                    "Issued Credit Memo {} to {} (${:.2})",
                    credit_memo_number,
                    customer.1,
                    total_cents as f64 / 100.0
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        if let Some(ref inv_id) = input
            .apply_to_invoice_id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            return self.apply_credit_memo_to_invoice(&cm_id, inv_id);
        }

        self.list_credit_memos()?
            .into_iter()
            .find(|c| c.id == cm_id)
            .ok_or_else(|| LedgerError::NotFound("Credit Memo missing after creation".to_string()))
    }

    pub fn apply_credit_memo_to_invoice(
        &mut self,
        credit_memo_id: &str,
        invoice_id: &str,
    ) -> LedgerResult<CreditMemo> {
        let cm = self
            .list_credit_memos()?
            .into_iter()
            .find(|c| c.id == credit_memo_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Credit Memo '{}' not found", credit_memo_id))
            })?;

        if cm.remaining_credit_cents <= 0 {
            return Err(LedgerError::Validation(format!(
                "Credit Memo {} has no remaining credit to apply",
                cm.credit_memo_number
            )));
        }

        let inv: (String, String, i64, i64, i64) = self
            .sqlite
            .query_row(
                "SELECT id, invoice_number, total_cents, amount_paid_cents, balance_due_cents
                 FROM invoices WHERE id = ?1",
                params![invoice_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| LedgerError::NotFound(format!("Invoice '{}' not found", invoice_id)))?;

        if inv.4 <= 0 {
            return Err(LedgerError::Validation(format!(
                "Invoice {} has no open balance due",
                inv.1
            )));
        }

        let apply_amt = cm.remaining_credit_cents.min(inv.4);
        let new_cm_rem = cm.remaining_credit_cents - apply_amt;
        let new_cm_status = if new_cm_rem <= 0 { "APPLIED" } else { "OPEN" };

        let new_inv_paid = inv.3 + apply_amt;
        let new_inv_bal = inv.2 - new_inv_paid;
        let new_inv_status = if new_inv_bal <= 0 { "PAID" } else { "PARTIAL" };

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "UPDATE credit_memos
                 SET status = ?1, remaining_credit_cents = ?2, applied_invoice_id = ?3
                 WHERE id = ?4",
                params![new_cm_status, new_cm_rem, inv.0, cm.id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "UPDATE invoices
                 SET status = ?1, amount_paid_cents = ?2, balance_due_cents = ?3
                 WHERE id = ?4",
                params![new_inv_status, new_inv_paid, new_inv_bal, inv.0],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

            Self::record_audit(
                &tx,
                "CREDIT_MEMO_APPLIED",
                "CREDIT_MEMO",
                &cm.id,
                &format!(
                    "Applied ${:.2} from {} to Invoice {}",
                    apply_amt as f64 / 100.0,
                    cm.credit_memo_number,
                    inv.1
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        let _ = self.duckdb.execute(
            "UPDATE invoices SET status = ?, amount_paid_cents = ?, balance_due_cents = ? WHERE id = ?",
            duckdb::params![new_inv_status, new_inv_paid, new_inv_bal, inv.0],
        );

        self.list_credit_memos()?
            .into_iter()
            .find(|c| c.id == cm.id)
            .ok_or_else(|| LedgerError::NotFound("Credit Memo missing after apply".to_string()))
    }

    // =========================================================================
    // 4. Vendor Purchase Orders (Non-Posting PO -> 1-Click Receive Into Bill)
    // =========================================================================

    pub fn list_purchase_orders(&mut self) -> LedgerResult<Vec<PurchaseOrder>> {
        let _ = self.ensure_phase8_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT po.id, po.po_number, po.vendor_id, po.vendor_name,
                        po.po_date, po.expected_date, po.status, po.memo,
                        po.total_cents, po.converted_bill_id, vb.bill_number,
                        po.created_at
                 FROM purchase_orders po
                 LEFT JOIN vendor_bills vb ON vb.id = po.converted_bill_id
                 ORDER BY po.po_date DESC, po.po_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(PurchaseOrder {
                    id: row.get(0)?,
                    po_number: row.get(1)?,
                    vendor_id: row.get(2)?,
                    vendor_name: row.get(3)?,
                    po_date: row.get(4)?,
                    expected_date: row.get(5)?,
                    status: row.get(6)?,
                    memo: row.get(7)?,
                    total_cents: row.get(8)?,
                    converted_bill_id: row.get(9)?,
                    converted_bill_number: row.get(10)?,
                    created_at: row.get(11)?,
                    lines: Vec::new(),
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut pos = Vec::new();
        for r in rows {
            pos.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        let mut line_stmt = self
            .sqlite
            .prepare(
                "SELECT id, po_id, line_number, expense_account_id, item_id, item_name,
                        description, quantity, COALESCE(quantity_received, 0),
                        unit_cost_cents, amount_cents,
                        customer_job_id, customer_job_name, class_name
                 FROM purchase_order_lines
                 WHERE po_id = ?1
                 ORDER BY line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        for po in &mut pos {
            let line_rows = line_stmt
                .query_map(params![po.id], |row| {
                    Ok(PurchaseOrderLine {
                        id: row.get(0)?,
                        po_id: row.get(1)?,
                        line_number: row.get::<_, i64>(2)? as usize,
                        expense_account_id: row.get(3)?,
                        item_id: row.get(4)?,
                        item_name: row.get(5)?,
                        description: row.get(6)?,
                        quantity: row.get(7)?,
                        quantity_received: row.get(8)?,
                        unit_cost_cents: row.get(9)?,
                        amount_cents: row.get(10)?,
                        customer_job_id: row.get(11)?,
                        customer_job_name: row.get(12)?,
                        class_name: row.get(13)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for lr in line_rows {
                po.lines
                    .push(lr.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        Ok(pos)
    }

    pub fn create_purchase_order(
        &mut self,
        input: NewPurchaseOrderInput,
    ) -> LedgerResult<PurchaseOrder> {
        validate_iso_date(&input.po_date)?;
        if !input.expected_date.trim().is_empty() {
            validate_iso_date(&input.expected_date)?;
        }
        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Purchase Order must contain at least one line item".to_string(),
            ));
        }

        let vendor: (String, String) = self
            .sqlite
            .query_row(
                "SELECT id, name FROM vendors WHERE id = ?1",
                params![input.vendor_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Vendor '{}' not found", input.vendor_id))
            })?;

        let po_number = match input.po_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_doc_number("purchase_orders", "po_number", "PO")?,
        };

        let default_exp_id = self.resolve_or_create_system_account(
            "6100",
            "Contractors & Professional Fees",
            AccountSubtype::Expense,
        )?;

        let mut total_cents = 0i64;
        let mut resolved_lines = Vec::with_capacity(input.lines.len());

        for line in &input.lines {
            let qty = line.quantity.max(1);
            let amt = if line.amount_cents != 0 {
                line.amount_cents
            } else {
                qty * line.unit_cost_cents
            };
            if amt <= 0 {
                return Err(LedgerError::Validation(
                    "Purchase Order line amount must be greater than $0.00".to_string(),
                ));
            }
            total_cents += amt;
            let exp_acc_id = if line.expense_account_id.trim().is_empty() {
                default_exp_id.clone()
            } else {
                line.expense_account_id.trim().to_string()
            };
            let cust_job_name: Option<String> = match line
                .customer_job_id
                .as_ref()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                Some(cid) => self
                    .sqlite
                    .query_row(
                        "SELECT name FROM customers WHERE id = ?1",
                        params![cid],
                        |r| r.get(0),
                    )
                    .optional()
                    .ok()
                    .flatten(),
                None => None,
            };
            resolved_lines.push((line.clone(), qty, amt, exp_acc_id, cust_job_name));
        }

        let po_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let expected = if input.expected_date.trim().is_empty() {
            input.po_date.trim().to_string()
        } else {
            input.expected_date.trim().to_string()
        };

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO purchase_orders (
                    id, po_number, vendor_id, vendor_name, po_date, expected_date,
                    status, memo, total_cents, converted_bill_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'OPEN', ?7, ?8, NULL, ?9)",
                params![
                    po_id,
                    po_number,
                    vendor.0,
                    vendor.1,
                    input.po_date.trim(),
                    expected,
                    input.memo.trim(),
                    total_cents,
                    now
                ],
            )
            .map_err(|e| {
                LedgerError::Storage(format!("Failed to insert purchase order: {}", e))
            })?;

            for (idx, (line, qty, amt, exp_acc_id, cust_job_name)) in
                resolved_lines.iter().enumerate()
            {
                tx.execute(
                    "INSERT INTO purchase_order_lines (
                        id, po_id, line_number, expense_account_id, item_id, item_name,
                        description, quantity, unit_cost_cents, amount_cents,
                        customer_job_id, customer_job_name, class_name
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                    params![
                        Uuid::new_v4().to_string(),
                        po_id,
                        (idx + 1) as i64,
                        exp_acc_id,
                        line.item_id,
                        line.item_name,
                        line.description.trim(),
                        qty,
                        line.unit_cost_cents,
                        amt,
                        line.customer_job_id,
                        cust_job_name,
                        line.class_name
                    ],
                )
                .map_err(|e| LedgerError::Storage(format!("Failed to insert PO line: {}", e)))?;
            }

            Self::record_audit(
                &tx,
                "PURCHASE_ORDER_CREATED",
                "PURCHASE_ORDER",
                &po_id,
                &format!(
                    "Created Purchase Order {} for {} (${:.2})",
                    po_number,
                    vendor.1,
                    total_cents as f64 / 100.0
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        self.list_purchase_orders()?
            .into_iter()
            .find(|p| p.id == po_id)
            .ok_or_else(|| {
                LedgerError::NotFound("Purchase Order missing after creation".to_string())
            })
    }

    pub fn receive_purchase_order_into_bill(&mut self, po_id: &str) -> LedgerResult<VendorBill> {
        let po = self
            .list_purchase_orders()?
            .into_iter()
            .find(|p| p.id == po_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Purchase Order '{}' not found", po_id))
            })?;

        if po.status == "RECEIVED" {
            return Err(LedgerError::Validation(format!(
                "Purchase Order {} has already been received into Bill {}",
                po.po_number,
                po.converted_bill_number
                    .unwrap_or_else(|| "UNKNOWN".to_string())
            )));
        }

        let bill_lines: Vec<NewVendorBillLineInput> = po
            .lines
            .iter()
            .map(|l| NewVendorBillLineInput {
                expense_account_id: l.expense_account_id.clone(),
                item_id: l.item_id.clone(),
                item_name: l.item_name.clone(),
                description: match &l.item_name {
                    Some(iname) if !l.description.trim().is_empty() => {
                        format!("{} — {}", iname, l.description)
                    }
                    Some(iname) => iname.clone(),
                    None => l.description.clone(),
                },
                amount_cents: l.amount_cents,
                customer_job_id: l.customer_job_id.clone(),
                is_billable: l.customer_job_id.is_some(),
                class_name: l.class_name.clone(),
            })
            .collect();

        let memo = if po.memo.trim().is_empty() {
            format!("Received from Purchase Order {}", po.po_number)
        } else {
            format!("{} (From {})", po.memo.trim(), po.po_number)
        };

        let bill = self.create_vendor_bill(NewVendorBillInput {
            bill_number: None,
            vendor_id: po.vendor_id.clone(),
            ref_no: po.po_number.clone(),
            bill_date: po.po_date.clone(),
            due_date: po.expected_date.clone(),
            terms: "Net 30".to_string(),
            ap_account_id: None,
            memo,
            lines: bill_lines,
        })?;

        self.sqlite
            .execute(
                "UPDATE purchase_orders
                 SET status = 'RECEIVED', converted_bill_id = ?1
                 WHERE id = ?2",
                params![bill.id, po.id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        let _ = self.sqlite.execute(
            "UPDATE purchase_order_lines SET quantity_received = quantity WHERE po_id = ?1",
            params![po.id],
        );

        Ok(bill)
    }

    // =========================================================================
    // 5. Vendor Credits (Reverses A/P & Applies Against Open Vendor Bills)
    // =========================================================================

    pub fn list_vendor_credits(&mut self) -> LedgerResult<Vec<VendorCredit>> {
        let _ = self.ensure_phase8_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT vc.id, vc.credit_number, vc.vendor_id, vc.vendor_name,
                        vc.ref_no, vc.credit_date, vc.ap_account_id, vc.memo,
                        vc.total_cents, vc.remaining_credit_cents, vc.status,
                        vc.applied_bill_id, vb.bill_number, vc.journal_entry_id,
                        vc.created_at
                 FROM vendor_credits vc
                 LEFT JOIN vendor_bills vb ON vb.id = vc.applied_bill_id
                 ORDER BY vc.credit_date DESC, vc.credit_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(VendorCredit {
                    id: row.get(0)?,
                    credit_number: row.get(1)?,
                    vendor_id: row.get(2)?,
                    vendor_name: row.get(3)?,
                    ref_no: row.get(4)?,
                    credit_date: row.get(5)?,
                    ap_account_id: row.get(6)?,
                    memo: row.get(7)?,
                    total_cents: row.get(8)?,
                    remaining_credit_cents: row.get(9)?,
                    status: row.get(10)?,
                    applied_bill_id: row.get(11)?,
                    applied_bill_number: row.get(12)?,
                    journal_entry_id: row.get(13)?,
                    created_at: row.get(14)?,
                    lines: Vec::new(),
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut credits = Vec::new();
        for r in rows {
            credits.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        let mut line_stmt = self
            .sqlite
            .prepare(
                "SELECT vcl.id, vcl.vendor_credit_id, vcl.line_number, vcl.expense_account_id,
                        COALESCE(a.code, ''), COALESCE(a.name, ''), vcl.description,
                        vcl.amount_cents, vcl.class_name
                 FROM vendor_credit_lines vcl
                 LEFT JOIN accounts a ON a.id = vcl.expense_account_id
                 WHERE vcl.vendor_credit_id = ?1
                 ORDER BY vcl.line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        for vc in &mut credits {
            let line_rows = line_stmt
                .query_map(params![vc.id], |row| {
                    Ok(VendorCreditLine {
                        id: row.get(0)?,
                        vendor_credit_id: row.get(1)?,
                        line_number: row.get::<_, i64>(2)? as usize,
                        expense_account_id: row.get(3)?,
                        expense_account_code: row.get(4)?,
                        expense_account_name: row.get(5)?,
                        description: row.get(6)?,
                        amount_cents: row.get(7)?,
                        class_name: row.get(8)?,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for lr in line_rows {
                vc.lines
                    .push(lr.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        Ok(credits)
    }

    pub fn create_vendor_credit(
        &mut self,
        input: NewVendorCreditInput,
    ) -> LedgerResult<VendorCredit> {
        validate_iso_date(&input.credit_date)?;
        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Vendor Credit must contain at least one expense line".to_string(),
            ));
        }

        let vendor: (String, String) = self
            .sqlite
            .query_row(
                "SELECT id, name FROM vendors WHERE id = ?1",
                params![input.vendor_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Vendor '{}' not found", input.vendor_id))
            })?;

        let credit_number = match input.credit_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_doc_number("vendor_credits", "credit_number", "VC")?,
        };

        let ap_account_id = match input.ap_account_id {
            Some(ref id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => self.resolve_or_create_system_account(
                "2000",
                "Accounts Payable (A/P)",
                AccountSubtype::AccountsPayable,
            )?,
        };

        let default_exp_id = self.resolve_or_create_system_account(
            "6100",
            "Contractors & Professional Fees",
            AccountSubtype::Expense,
        )?;

        let mut total_cents = 0i64;
        for line in &input.lines {
            if line.amount_cents <= 0 {
                return Err(LedgerError::Validation(
                    "Vendor Credit line amount must be greater than $0.00".to_string(),
                ));
            }
            total_cents += line.amount_cents;
        }

        // Post balanced VENDOR_CREDIT Journal Entry:
        // DEBIT Accounts Payable, CREDIT Expense / COGS lines
        let mut je_lines = Vec::with_capacity(input.lines.len() + 1);
        je_lines.push(NewJournalLineInput {
            account_id: ap_account_id.clone(),
            description: format!("Vendor Credit {} — {}", credit_number, vendor.1),
            debit_cents: total_cents,
            credit_cents: 0,
        });

        for line in &input.lines {
            let exp_id = if line.expense_account_id.trim().is_empty() {
                default_exp_id.clone()
            } else {
                line.expense_account_id.trim().to_string()
            };
            je_lines.push(NewJournalLineInput {
                account_id: exp_id,
                description: if line.description.trim().is_empty() {
                    format!("Vendor credit — {}", vendor.1)
                } else {
                    line.description.trim().to_string()
                },
                debit_cents: 0,
                credit_cents: line.amount_cents,
            });
        }

        let memo = if input.memo.trim().is_empty() {
            format!("Vendor Credit {} — {}", credit_number, vendor.1)
        } else {
            format!(
                "Vendor Credit {} — {} ({})",
                credit_number,
                vendor.1,
                input.memo.trim()
            )
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.credit_date.trim().to_string(),
            memo,
            post_immediately: true,
            source_type: Some("VENDOR_CREDIT".to_string()),
            lines: je_lines,
        })?;

        let vc_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO vendor_credits (
                    id, credit_number, vendor_id, vendor_name, ref_no, credit_date,
                    ap_account_id, memo, total_cents, remaining_credit_cents,
                    status, applied_bill_id, journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, 'OPEN', NULL, ?10, ?11)",
                params![
                    vc_id,
                    credit_number,
                    vendor.0,
                    vendor.1,
                    input.ref_no.trim(),
                    input.credit_date.trim(),
                    ap_account_id,
                    input.memo.trim(),
                    total_cents,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to insert vendor credit: {}", e)))?;

            for (idx, line) in input.lines.iter().enumerate() {
                let exp_id = if line.expense_account_id.trim().is_empty() {
                    default_exp_id.clone()
                } else {
                    line.expense_account_id.trim().to_string()
                };
                tx.execute(
                    "INSERT INTO vendor_credit_lines (
                        id, vendor_credit_id, line_number, expense_account_id,
                        description, amount_cents, class_name
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        Uuid::new_v4().to_string(),
                        vc_id,
                        (idx + 1) as i64,
                        exp_id,
                        line.description.trim(),
                        line.amount_cents,
                        line.class_name
                    ],
                )
                .map_err(|e| {
                    LedgerError::Storage(format!("Failed to insert vendor credit line: {}", e))
                })?;
            }

            Self::record_audit(
                &tx,
                "VENDOR_CREDIT_CREATED",
                "VENDOR_CREDIT",
                &vc_id,
                &format!(
                    "Recorded Vendor Credit {} from {} (${:.2})",
                    credit_number,
                    vendor.1,
                    total_cents as f64 / 100.0
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        if let Some(ref bill_id) = input
            .apply_to_bill_id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            return self.apply_vendor_credit_to_bill(&vc_id, bill_id);
        }

        self.list_vendor_credits()?
            .into_iter()
            .find(|v| v.id == vc_id)
            .ok_or_else(|| {
                LedgerError::NotFound("Vendor Credit missing after creation".to_string())
            })
    }

    pub fn apply_vendor_credit_to_bill(
        &mut self,
        vendor_credit_id: &str,
        bill_id: &str,
    ) -> LedgerResult<VendorCredit> {
        let vc = self
            .list_vendor_credits()?
            .into_iter()
            .find(|v| v.id == vendor_credit_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Vendor Credit '{}' not found", vendor_credit_id))
            })?;

        if vc.remaining_credit_cents <= 0 {
            return Err(LedgerError::Validation(format!(
                "Vendor Credit {} has no remaining credit to apply",
                vc.credit_number
            )));
        }

        let bill: (String, String, i64, i64, i64) = self
            .sqlite
            .query_row(
                "SELECT id, bill_number, total_cents, amount_paid_cents, balance_due_cents
                 FROM vendor_bills WHERE id = ?1",
                params![bill_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Vendor Bill '{}' not found", bill_id))
            })?;

        if bill.4 <= 0 {
            return Err(LedgerError::Validation(format!(
                "Vendor Bill {} has no open balance due",
                bill.1
            )));
        }

        let apply_amt = vc.remaining_credit_cents.min(bill.4);
        let new_vc_rem = vc.remaining_credit_cents - apply_amt;
        let new_vc_status = if new_vc_rem <= 0 { "APPLIED" } else { "OPEN" };

        let new_bill_paid = bill.3 + apply_amt;
        let new_bill_bal = bill.2 - new_bill_paid;
        let new_bill_status = if new_bill_bal <= 0 { "PAID" } else { "PARTIAL" };

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "UPDATE vendor_credits
                 SET status = ?1, remaining_credit_cents = ?2, applied_bill_id = ?3
                 WHERE id = ?4",
                params![new_vc_status, new_vc_rem, bill.0, vc.id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "UPDATE vendor_bills
                 SET status = ?1, amount_paid_cents = ?2, balance_due_cents = ?3
                 WHERE id = ?4",
                params![new_bill_status, new_bill_paid, new_bill_bal, bill.0],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

            Self::record_audit(
                &tx,
                "VENDOR_CREDIT_APPLIED",
                "VENDOR_CREDIT",
                &vc.id,
                &format!(
                    "Applied ${:.2} from {} to Bill {}",
                    apply_amt as f64 / 100.0,
                    vc.credit_number,
                    bill.1
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        let _ = self.duckdb.execute(
            "UPDATE vendor_bills SET status = ?, amount_paid_cents = ?, balance_due_cents = ? WHERE id = ?",
            duckdb::params![new_bill_status, new_bill_paid, new_bill_bal, bill.0],
        );

        self.list_vendor_credits()?
            .into_iter()
            .find(|v| v.id == vc.id)
            .ok_or_else(|| LedgerError::NotFound("Vendor Credit missing after apply".to_string()))
    }

    // =========================================================================
    // 6. Phase 9 & 11: Profit & Loss by Class, Job Profitability, & Global Find
    // =========================================================================

    pub fn get_profit_and_loss_by_class(
        &mut self,
        start_date: &str,
        end_date: &str,
        engine: ReportEngine,
    ) -> LedgerResult<ProfitAndLossByClassReport> {
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;
        let _ = self.ensure_phase8_sample_data_seeded();
        let started = Instant::now();

        let classes = self.list_classes()?;
        let mut class_set: BTreeSet<String> = classes.into_iter().map(|c| c.name).collect();

        // Map account_id -> (code, name, account_type, account_subtype)
        let mut acc_stmt = self
            .sqlite
            .prepare(
                "SELECT id, code, name, account_type, account_subtype
                 FROM accounts
                 WHERE account_type IN ('REVENUE', 'EXPENSE')
                 ORDER BY code ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let acc_rows = acc_stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut account_info: Vec<(String, String, String, String, String)> = Vec::new();
        for ar in acc_rows {
            account_info.push(ar.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        // Accumulate (account_id, class_name) -> amount_cents from commercial sub-ledgers
        let mut by_acc_class: HashMap<(String, String), i64> = HashMap::new();
        let mut unclassified_by_acc: HashMap<String, i64> = HashMap::new();
        let mut classified_total_by_acc: HashMap<String, i64> = HashMap::new();

        let mut add_classified = |acc_id: String, cls_opt: Option<String>, amt: i64| {
            let cls_clean = cls_opt
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if let Some(cls) = cls_clean {
                class_set.insert(cls.clone());
                *by_acc_class.entry((acc_id.clone(), cls)).or_insert(0) += amt;
            } else {
                *unclassified_by_acc.entry(acc_id.clone()).or_insert(0) += amt;
            }
            *classified_total_by_acc.entry(acc_id).or_insert(0) += amt;
        };

        // 1. Invoice lines (posted invoices in date range)
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT il.income_account_id, il.class_name, il.amount_cents
                     FROM invoice_lines il
                     JOIN invoices i ON i.id = il.invoice_id
                     WHERE i.status != 'DRAFT' AND i.status != 'VOID'
                       AND i.invoice_date >= ?1 AND i.invoice_date <= ?2",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (acc_id, cls, amt) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                add_classified(acc_id, cls, amt);
            }
        }

        // 2. Sales Receipt lines
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT srl.income_account_id, srl.class_name, srl.amount_cents
                     FROM sales_receipt_lines srl
                     JOIN sales_receipts sr ON sr.id = srl.receipt_id
                     WHERE sr.receipt_date >= ?1 AND sr.receipt_date <= ?2",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (acc_id, cls, amt) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                add_classified(acc_id, cls, amt);
            }
        }

        // 3. Credit Memo lines (subtract from revenue)
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT cml.income_account_id, cml.class_name, cml.amount_cents
                     FROM credit_memo_lines cml
                     JOIN credit_memos cm ON cm.id = cml.credit_memo_id
                     WHERE cm.credit_date >= ?1 AND cm.credit_date <= ?2",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (acc_id, cls, amt) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                add_classified(acc_id, cls, -amt);
            }
        }

        // 4. Vendor Bill lines (expense)
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT vbl.expense_account_id, vbl.class_name, vbl.amount_cents
                     FROM vendor_bill_lines vbl
                     JOIN vendor_bills vb ON vb.id = vbl.bill_id
                     WHERE vb.status != 'VOID'
                       AND vb.bill_date >= ?1 AND vb.bill_date <= ?2",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (acc_id, cls, amt) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                add_classified(acc_id, cls, amt);
            }
        }

        // 5. Direct Disbursement lines (checks / credit card charges)
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT ddl.expense_account_id, ddl.class_name, ddl.amount_cents
                     FROM direct_disbursement_lines ddl
                     JOIN direct_disbursements dd ON dd.id = ddl.disbursement_id
                     WHERE dd.disbursement_date >= ?1 AND dd.disbursement_date <= ?2",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (acc_id, cls, amt) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                add_classified(acc_id, cls, amt);
            }
        }

        // 6. Vendor Credit lines (subtract from expense)
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT vcl.expense_account_id, vcl.class_name, vcl.amount_cents
                     FROM vendor_credit_lines vcl
                     JOIN vendor_credits vc ON vc.id = vcl.vendor_credit_id
                     WHERE vc.credit_date >= ?1 AND vc.credit_date <= ?2",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (acc_id, cls, amt) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                add_classified(acc_id, cls, -amt);
            }
        }

        // 7. Reconcile against total posted GL activity per account so general journal entries land in unclassified
        {
            let mut gl_stmt = self
                .sqlite
                .prepare(
                    "SELECT jl.account_id, a.account_type,
                            COALESCE(SUM(jl.debit_cents), 0), COALESCE(SUM(jl.credit_cents), 0)
                     FROM journal_lines jl
                     JOIN journal_entries je ON je.id = jl.journal_entry_id
                     JOIN accounts a ON a.id = jl.account_id
                     WHERE je.status = 'POSTED'
                       AND je.entry_date >= ?1 AND je.entry_date <= ?2
                       AND a.account_type IN ('REVENUE', 'EXPENSE')
                     GROUP BY jl.account_id, a.account_type",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = gl_stmt
                .query_map(params![start_date, end_date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for r in rows {
                let (acc_id, acc_type, deb, cred) =
                    r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                let gl_net = if acc_type == "REVENUE" {
                    cred - deb
                } else {
                    deb - cred
                };
                let already = *classified_total_by_acc.get(&acc_id).unwrap_or(&0);
                let diff = gl_net - already;
                if diff != 0 {
                    *unclassified_by_acc.entry(acc_id).or_insert(0) += diff;
                }
            }
        }

        let class_names: Vec<String> = class_set.into_iter().collect();
        let num_classes = class_names.len();

        let mut income_rows = Vec::new();
        let mut expense_rows = Vec::new();
        let mut class_income_totals_cents = vec![0i64; num_classes];
        let mut unclassified_income_cents = 0i64;
        let mut total_income_cents = 0i64;
        let mut class_expense_totals_cents = vec![0i64; num_classes];
        let mut unclassified_expense_cents = 0i64;
        let mut total_expense_cents = 0i64;

        for (acc_id, code, name, acc_type_str, acc_subtype_str) in account_info {
            let mut class_amounts = Vec::with_capacity(num_classes);
            let mut row_total = 0i64;
            for cls in &class_names {
                let val = *by_acc_class
                    .get(&(acc_id.clone(), cls.clone()))
                    .unwrap_or(&0);
                class_amounts.push(val);
                row_total += val;
            }
            let unclass_val = *unclassified_by_acc.get(&acc_id).unwrap_or(&0);
            row_total += unclass_val;

            if row_total == 0 && unclass_val == 0 && class_amounts.iter().all(|&v| v == 0) {
                continue;
            }

            let acc_type = AccountType::from_str(&acc_type_str).unwrap_or(AccountType::Expense);
            let acc_subtype =
                AccountSubtype::from_str(&acc_subtype_str).unwrap_or(AccountSubtype::Expense);

            let row = PnlByClassAccountRow {
                account_id: acc_id,
                account_code: code,
                account_name: name,
                account_type: acc_type,
                account_subtype: acc_subtype,
                class_amounts_cents: class_amounts.clone(),
                unclassified_cents: unclass_val,
                total_cents: row_total,
            };

            if acc_type_str == "REVENUE" {
                for (i, val) in class_amounts.iter().enumerate() {
                    class_income_totals_cents[i] += val;
                }
                unclassified_income_cents += unclass_val;
                total_income_cents += row_total;
                income_rows.push(row);
            } else {
                for (i, val) in class_amounts.iter().enumerate() {
                    class_expense_totals_cents[i] += val;
                }
                unclassified_expense_cents += unclass_val;
                total_expense_cents += row_total;
                expense_rows.push(row);
            }
        }

        let class_net_income_cents: Vec<i64> = (0..num_classes)
            .map(|i| class_income_totals_cents[i] - class_expense_totals_cents[i])
            .collect();
        let unclassified_net_income_cents = unclassified_income_cents - unclassified_expense_cents;
        let total_net_income_cents = total_income_cents - total_expense_cents;

        Ok(ProfitAndLossByClassReport {
            engine,
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            execution_time_us: started.elapsed().as_micros() as u64,
            class_names,
            income_rows,
            expense_rows,
            class_income_totals_cents,
            unclassified_income_cents,
            total_income_cents,
            class_expense_totals_cents,
            unclassified_expense_cents,
            total_expense_cents,
            class_net_income_cents,
            unclassified_net_income_cents,
            total_net_income_cents,
        })
    }

    pub fn get_job_profitability_report(
        &mut self,
        start_date: &str,
        end_date: &str,
        engine: ReportEngine,
    ) -> LedgerResult<JobProfitabilityReport> {
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;
        let _ = self.ensure_phase8_sample_data_seeded();
        let started = Instant::now();

        let customers = self.list_customers()?;
        let mut rows = Vec::new();
        let mut total_revenue_cents = 0i64;
        let mut total_cost_cents = 0i64;

        for cust in customers {
            // Actual revenue from Invoices + Sales Receipts - Credit Memos
            let inv_rev: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(subtotal_cents), 0)
                     FROM invoices
                     WHERE customer_id = ?1
                       AND status != 'DRAFT' AND status != 'VOID'
                       AND invoice_date >= ?2 AND invoice_date <= ?3",
                    params![cust.id, start_date, end_date],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let sr_rev: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(subtotal_cents), 0)
                     FROM sales_receipts
                     WHERE customer_id = ?1
                       AND receipt_date >= ?2 AND receipt_date <= ?3",
                    params![cust.id, start_date, end_date],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let cm_rev: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(subtotal_cents), 0)
                     FROM credit_memos
                     WHERE customer_id = ?1
                       AND credit_date >= ?2 AND credit_date <= ?3",
                    params![cust.id, start_date, end_date],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let billed_revenue_cents = inv_rev + sr_rev - cm_rev;

            // Direct job cost from Vendor Bill lines + Direct Disbursement lines
            let bill_cost: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(vbl.amount_cents), 0)
                     FROM vendor_bill_lines vbl
                     JOIN vendor_bills vb ON vb.id = vbl.bill_id
                     WHERE vbl.customer_job_id = ?1
                       AND vb.status != 'VOID'
                       AND vb.bill_date >= ?2 AND vb.bill_date <= ?3",
                    params![cust.id, start_date, end_date],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let dd_cost: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM(ddl.amount_cents), 0)
                     FROM direct_disbursement_lines ddl
                     JOIN direct_disbursements dd ON dd.id = ddl.disbursement_id
                     WHERE ddl.customer_job_id = ?1
                       AND dd.disbursement_date >= ?2 AND dd.disbursement_date <= ?3",
                    params![cust.id, start_date, end_date],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let direct_cost_cents = bill_cost + dd_cost;

            // Billable time value from time_entries
            let billable_time_cents: i64 = self
                .sqlite
                .query_row(
                    "SELECT COALESCE(SUM((duration_minutes * hourly_rate_cents) / 60), 0)
                     FROM time_entries
                     WHERE customer_id = ?1
                       AND activity_date >= ?2 AND activity_date <= ?3",
                    params![cust.id, start_date, end_date],
                    |r| r.get(0),
                )
                .unwrap_or(0);

            if billed_revenue_cents == 0 && direct_cost_cents == 0 && billable_time_cents == 0 {
                continue;
            }

            let gross_profit_cents = billed_revenue_cents - direct_cost_cents;
            let margin_bps = if billed_revenue_cents > 0 {
                (gross_profit_cents * 10_000) / billed_revenue_cents
            } else {
                0
            };

            total_revenue_cents += billed_revenue_cents;
            total_cost_cents += direct_cost_cents;

            rows.push(JobProfitabilityRow {
                customer_id: cust.id,
                customer_name: cust.name,
                company_name: cust.company_name,
                billed_revenue_cents,
                direct_cost_cents,
                billable_time_cents,
                gross_profit_cents,
                margin_bps,
            });
        }

        Ok(JobProfitabilityReport {
            engine,
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            execution_time_us: started.elapsed().as_micros() as u64,
            rows,
            total_revenue_cents,
            total_cost_cents,
            total_profit_cents: total_revenue_cents - total_cost_cents,
        })
    }

    pub fn global_find_transactions(
        &self,
        query: Option<String>,
        source_type: Option<String>,
        start_date: Option<String>,
        end_date: Option<String>,
        min_cents: Option<i64>,
        max_cents: Option<i64>,
    ) -> LedgerResult<Vec<GlobalFindResultRow>> {
        let q = query.unwrap_or_default().trim().to_lowercase();
        let src = source_type.unwrap_or_default().trim().to_uppercase();
        let start = start_date.unwrap_or_default().trim().to_string();
        let end = end_date.unwrap_or_default().trim().to_string();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT je.id, je.entry_number, je.entry_date, je.source_type,
                        jl.description, jl.account_id, a.code, a.name, je.memo,
                        jl.debit_cents, jl.credit_cents,
                        COALESCE(jlc.cleared_status, 'UNCLEARED')
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 JOIN accounts a ON a.id = jl.account_id
                 LEFT JOIN journal_line_clearance jlc ON jlc.line_id = jl.id
                 ORDER BY je.entry_date DESC, je.entry_number DESC, jl.line_number ASC
                 LIMIT 500",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                let debit: i64 = r.get(9)?;
                let credit: i64 = r.get(10)?;
                Ok(GlobalFindResultRow {
                    journal_entry_id: r.get(0)?,
                    entry_number: r.get(1)?,
                    entry_date: r.get(2)?,
                    source_type: r.get(3)?,
                    payee_or_entity: r.get(4)?,
                    account_id: r.get(5)?,
                    account_code: r.get(6)?,
                    account_name: r.get(7)?,
                    memo: r.get(8)?,
                    amount_cents: debit.max(credit),
                    cleared_status: r.get(11)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut results = Vec::new();
        for r in rows {
            let row = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
            if !src.is_empty() && src != "ALL" && row.source_type.to_uppercase() != src {
                continue;
            }
            if !start.is_empty() && row.entry_date < start {
                continue;
            }
            if !end.is_empty() && row.entry_date > end {
                continue;
            }
            if let Some(min_c) = min_cents {
                if row.amount_cents < min_c {
                    continue;
                }
            }
            if let Some(max_c) = max_cents {
                if row.amount_cents > max_c {
                    continue;
                }
            }
            if !q.is_empty() {
                let amt_str = format!("{:.2}", row.amount_cents as f64 / 100.0);
                let hay = format!(
                    "{} {} {} {} {} {} {} {}",
                    row.entry_number,
                    row.entry_date,
                    row.source_type,
                    row.account_code,
                    row.account_name,
                    row.memo,
                    row.payee_or_entity,
                    amt_str
                )
                .to_lowercase();
                if !hay.contains(&q) {
                    continue;
                }
            }
            results.push(row);
        }

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InitCompanyInput, LedgerStorage};
    use ledger_core::{
        ChartTemplate, NewInvoiceLineInput, NewPurchaseOrderLineInput,
        NewVendorBillLineInput,
    };

    #[test]
    fn test_phase8_to_phase11_commercial_documents_and_reports() {
        let mut store = LedgerStorage::open_in_memory().expect("open in memory");
        store
            .init_company(InitCompanyInput {
                name: "Test Commercial Co".to_string(),
                legal_name: "Test Commercial Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .expect("init company");

        // 1. Seeded Estimates, Sales Receipts, Credit Memos, POs, Vendor Credits exist
        let estimates = store.list_estimates().expect("list estimates");
        assert!(!estimates.is_empty());

        let sales_receipts = store.list_sales_receipts().expect("list sales receipts");
        assert!(!sales_receipts.is_empty());

        let credit_memos = store.list_credit_memos().expect("list credit memos");
        assert!(!credit_memos.is_empty());

        let pos = store.list_purchase_orders().expect("list purchase orders");
        assert!(!pos.is_empty());

        let vcs = store.list_vendor_credits().expect("list vendor credits");
        assert!(!vcs.is_empty());

        let customers = store.list_customers().expect("list customers");
        let cust_id = customers[0].id.clone();

        let vendors = store.list_vendors().expect("list vendors");
        let vend_id = vendors[0].id.clone();

        // 2. Create a new Estimate and convert to Invoice
        let est = store
            .create_estimate(NewEstimateInput {
                estimate_number: Some("EST-2001".to_string()),
                customer_id: cust_id.clone(),
                estimate_date: "2026-04-01".to_string(),
                expiration_date: "2026-05-01".to_string(),
                memo: "Custom engineering proposal".to_string(),
                customer_message: "Valid for 30 days".to_string(),
                tax_rate_bps: 0,
                lines: vec![NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Engineering Services".to_string(),
                    description: "Phase 1 Design".to_string(),
                    quantity_hundredths: 1000, // 10.00
                    unit_price_cents: 25_000,  // $250.00
                    amount_cents: 250_000,
                    income_account_id: None,
                    class_name: Some("Engineering".to_string()),
                    is_taxable: false,
                }],
            })
            .expect("create estimate");
        assert_eq!(est.total_cents, 250_000);
        assert_eq!(est.status, "ACTIVE");

        let inv = store
            .convert_estimate_to_invoice(&est.id)
            .expect("convert estimate to invoice");
        assert_eq!(inv.total_cents, 250_000);

        // 3. Create Credit Memo and apply to the new Invoice
        let cm = store
            .create_credit_memo(NewCreditMemoInput {
                credit_memo_number: Some("CM-2001".to_string()),
                customer_id: cust_id.clone(),
                credit_date: "2026-04-05".to_string(),
                ar_account_id: None,
                memo: "Courtesy discount".to_string(),
                tax_rate_bps: 0,
                apply_to_invoice_id: None,
                lines: vec![NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Courtesy Credit".to_string(),
                    description: "Discount on Phase 1".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 50_000, // $500.00
                    amount_cents: 50_000,
                    income_account_id: None,
                    class_name: Some("Engineering".to_string()),
                    is_taxable: false,
                }],
            })
            .expect("create credit memo");
        assert_eq!(cm.remaining_credit_cents, 50_000);

        let applied_cm = store
            .apply_credit_memo_to_invoice(&cm.id, &inv.id)
            .expect("apply credit memo");
        assert_eq!(applied_cm.remaining_credit_cents, 0);
        assert_eq!(applied_cm.status, "APPLIED");

        // 4. Create Purchase Order and receive into Vendor Bill
        let po = store
            .create_purchase_order(NewPurchaseOrderInput {
                po_number: Some("PO-2001".to_string()),
                vendor_id: vend_id.clone(),
                po_date: "2026-04-02".to_string(),
                expected_date: "2026-04-15".to_string(),
                memo: "Server rack order".to_string(),
                lines: vec![NewPurchaseOrderLineInput {
                    expense_account_id: String::new(),
                    item_id: None,
                    item_name: Some("Rack Enclosure".to_string()),
                    description: "42U Server Rack".to_string(),
                    quantity: 2,
                    unit_cost_cents: 120_000,
                    amount_cents: 240_000,
                    customer_job_id: Some(cust_id.clone()),
                    class_name: Some("Engineering".to_string()),
                }],
            })
            .expect("create PO");
        assert_eq!(po.total_cents, 240_000);

        let bill = store
            .receive_purchase_order_into_bill(&po.id)
            .expect("receive PO into bill");
        assert_eq!(bill.total_cents, 240_000);

        // 5. Create Vendor Credit and apply to Vendor Bill
        let vc = store
            .create_vendor_credit(NewVendorCreditInput {
                credit_number: Some("VC-2001".to_string()),
                vendor_id: vend_id,
                ref_no: "RMA-99".to_string(),
                credit_date: "2026-04-06".to_string(),
                ap_account_id: None,
                memo: "Damaged panel credit".to_string(),
                apply_to_bill_id: None,
                lines: vec![NewVendorBillLineInput {
                    expense_account_id: String::new(),
                    item_id: None,
                    item_name: None,
                    description: "Panel scratch credit".to_string(),
                    amount_cents: 40_000,
                    customer_job_id: None,
                    is_billable: false,
                    class_name: Some("Engineering".to_string()),
                }],
            })
            .expect("create vendor credit");
        let applied_vc = store
            .apply_vendor_credit_to_bill(&vc.id, &bill.id)
            .expect("apply vendor credit");
        assert_eq!(applied_vc.remaining_credit_cents, 0);

        // 6. Verify P&L by Class & Job Profitability (SQLite vs DuckDB parity)
        let pnl_sql = store
            .get_profit_and_loss_by_class("2026-01-01", "2026-12-31", ReportEngine::Sqlite)
            .expect("pnl by class sqlite");
        let pnl_duck = store
            .get_profit_and_loss_by_class("2026-01-01", "2026-12-31", ReportEngine::DuckDb)
            .expect("pnl by class duckdb");
        assert_eq!(pnl_sql.total_net_income_cents, pnl_duck.total_net_income_cents);

        let job_sql = store
            .get_job_profitability_report("2026-01-01", "2026-12-31", ReportEngine::Sqlite)
            .expect("job prof sqlite");
        let job_duck = store
            .get_job_profitability_report("2026-01-01", "2026-12-31", ReportEngine::DuckDb)
            .expect("job prof duckdb");
        assert_eq!(job_sql.total_profit_cents, job_duck.total_profit_cents);

        // 7. Verify Global Find
        let found = store
            .global_find_transactions(
                Some("Engineering".to_string()),
                None,
                None,
                None,
                None,
                None,
            )
            .expect("global find");
        assert!(!found.is_empty());
    }
}
