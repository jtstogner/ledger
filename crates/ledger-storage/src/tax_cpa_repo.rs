use crate::{
    qb_export::{build_zip_archive, escape_csv, iso_to_qb_date},
    LedgerStorage,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use ledger_core::{validate_iso_date, AccountSubtype, LedgerError, LedgerResult, ReportEngine};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Form1099VendorRow {
    pub vendor_id: String,
    pub vendor_name: String,
    pub company_name: String,
    pub email: String,
    pub address: String,
    pub tax_id: String,
    pub total_paid_cents: i64,
    pub meets_threshold: bool,
    pub missing_tax_id: bool,
    pub missing_address: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Form1099FilingSummary {
    pub tax_year: i32,
    pub threshold_cents: i64,
    pub eligible_vendors: Vec<Form1099VendorRow>,
    pub reportable_count: usize,
    pub total_reportable_cents: i64,
    pub warning_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountTaxMapping {
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_subtype: String,
    pub tax_form: String,
    pub tax_line_code: String,
    pub tax_line_label: String,
    pub txf_code: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertTaxMappingInput {
    pub account_id: String,
    pub tax_form: String,
    pub tax_line_code: String,
    pub tax_line_label: String,
    pub txf_code: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxLineSummaryRow {
    pub tax_form: String,
    pub tax_line_code: String,
    pub tax_line_label: String,
    pub txf_code: i32,
    pub account_count: usize,
    pub total_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxLineSummaryReport {
    pub start_date: String,
    pub end_date: String,
    pub tax_form: String,
    pub rows: Vec<TaxLineSummaryRow>,
    pub total_income_cents: i64,
    pub total_deductions_cents: i64,
    pub estimated_taxable_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailSettings {
    pub sender_name: String,
    pub sender_email: String,
    pub reply_to: String,
    pub default_invoice_subject: String,
    pub default_invoice_body: String,
    pub default_reminder_subject: String,
    pub default_reminder_body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailOutboxLogEntry {
    pub id: String,
    pub doc_type: String,
    pub doc_number: String,
    pub recipient_email: String,
    pub subject: String,
    pub delivery_method: String,
    pub status: String,
    pub sent_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordEmailDispatchInput {
    pub doc_type: String,
    pub doc_number: String,
    pub recipient_email: String,
    pub subject: String,
    pub delivery_method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverdueInvoiceReminder {
    pub invoice_id: String,
    pub invoice_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub customer_email: String,
    pub invoice_date: String,
    pub due_date: String,
    pub days_overdue: i64,
    pub balance_due_cents: i64,
    pub suggested_subject: String,
    pub suggested_body: String,
}

fn suggest_tax_mapping(
    name: &str,
    subtype: AccountSubtype,
    tax_form: &str,
) -> Option<(&'static str, &'static str, i32)> {
    let lower = name.to_lowercase();
    let form = tax_form.to_uppercase();
    let is_1120 = form.contains("1120");
    let is_1065 = form.contains("1065");

    match subtype {
        AccountSubtype::Income | AccountSubtype::OtherIncome => {
            if is_1120 {
                Some(("1120-L1a", "Gross receipts or sales", 282))
            } else if is_1065 {
                Some(("1065-L1a", "Gross receipts or sales", 282))
            } else {
                Some(("SchedC-L1", "Gross receipts or sales", 293))
            }
        }
        AccountSubtype::CostOfGoodsSold => {
            if is_1120 {
                Some(("1120-L2", "Cost of goods sold", 285))
            } else if is_1065 {
                Some(("1065-L2", "Cost of goods sold", 285))
            } else {
                Some(("SchedC-L4", "Cost of goods sold", 296))
            }
        }
        AccountSubtype::Expense | AccountSubtype::OtherExpense => {
            if is_1120 || is_1065 {
                if lower.contains("rent") || lower.contains("lease") {
                    Some(("L16", "Rents", 316))
                } else if lower.contains("payroll")
                    || lower.contains("wage")
                    || lower.contains("salar")
                {
                    Some(("L13", "Salaries and wages", 312))
                } else if lower.contains("tax") || lower.contains("licen") {
                    Some(("L17", "Taxes and licenses", 317))
                } else if lower.contains("interest") {
                    Some(("L18", "Interest", 318))
                } else if lower.contains("deprec") {
                    Some(("L20", "Depreciation", 320))
                } else if lower.contains("advert") || lower.contains("market") {
                    Some(("L22", "Advertising", 322))
                } else {
                    Some(("L26", "Other deductions", 326))
                }
            } else if lower.contains("advert") || lower.contains("market") {
                Some(("SchedC-L8", "Advertising", 300))
            } else if lower.contains("car")
                || lower.contains("auto")
                || lower.contains("mileage")
            {
                Some(("SchedC-L9", "Car and truck expenses", 301))
            } else if lower.contains("contract") || lower.contains("subcontract") {
                Some(("SchedC-L11", "Contract labor", 303))
            } else if lower.contains("deprec") {
                Some(("SchedC-L13", "Depreciation", 305))
            } else if lower.contains("insur") {
                Some(("SchedC-L15", "Insurance (other than health)", 306))
            } else if lower.contains("interest") {
                Some(("SchedC-L16", "Interest (mortgage / other)", 308))
            } else if lower.contains("legal")
                || lower.contains("account")
                || lower.contains("cpa")
                || lower.contains("professional")
            {
                Some(("SchedC-L17", "Legal and professional services", 309))
            } else if lower.contains("office")
                || lower.contains("software")
                || lower.contains("cloud")
                || lower.contains("saas")
            {
                Some(("SchedC-L18", "Office expense", 310))
            } else if lower.contains("rent") || lower.contains("lease") {
                Some(("SchedC-L20b", "Rent or lease (other business property)", 313))
            } else if lower.contains("repair") || lower.contains("maint") {
                Some(("SchedC-L21", "Repairs and maintenance", 314))
            } else if lower.contains("suppl") {
                Some(("SchedC-L22", "Supplies", 315))
            } else if lower.contains("tax") || lower.contains("licen") {
                Some(("SchedC-L23", "Taxes and licenses", 316))
            } else if lower.contains("travel") {
                Some(("SchedC-L24a", "Travel", 317))
            } else if lower.contains("meal") {
                Some(("SchedC-L24b", "Deductible meals", 318))
            } else if lower.contains("utilit")
                || lower.contains("fiber")
                || lower.contains("phone")
                || lower.contains("electric")
            {
                Some(("SchedC-L25", "Utilities", 320))
            } else if lower.contains("payroll")
                || lower.contains("wage")
                || lower.contains("salar")
            {
                Some(("SchedC-L26", "Wages", 321))
            } else {
                Some(("SchedC-L27a", "Other expenses", 322))
            }
        }
        _ => None,
    }
}

impl LedgerStorage {
    // =========================================================================
    // 1. IRS Form 1099-NEC Summary & IRIS CSV Export
    // =========================================================================

    pub fn get_1099_filing_summary(&self, tax_year: i32) -> LedgerResult<Form1099FilingSummary> {
        let start_date = format!("{:04}-01-01", tax_year);
        let end_date = format!("{:04}-12-31", tax_year);
        let threshold_cents = 60_000i64; // $600.00 IRS 1099-NEC threshold

        let vendors = self.list_vendors()?;
        let mut paid_by_vendor_id: HashMap<String, i64> = HashMap::new();
        let mut paid_by_vendor_name: HashMap<String, i64> = HashMap::new();

        // Direct disbursements (checks & CC) paid directly to vendor in tax_year
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT vendor_id, payee_name, total_cents FROM direct_disbursements
             WHERE disbursement_date >= ?1 AND disbursement_date <= ?2",
        ) {
            if let Ok(rows) = stmt.query_map(params![start_date, end_date], |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            }) {
                for (vid, pname, amt) in rows.flatten() {
                    if let Some(id) = vid {
                        *paid_by_vendor_id.entry(id).or_insert(0) += amt;
                    } else {
                        *paid_by_vendor_name
                            .entry(pname.trim().to_lowercase())
                            .or_insert(0) += amt;
                    }
                }
            }
        }

        // Vendor bill payments settled in tax_year
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT b.vendor_id, a.applied_cents
             FROM bill_payment_allocations a
             JOIN vendor_bill_payments p ON p.id = a.bill_payment_id
             JOIN vendor_bills b ON b.id = a.bill_id
             WHERE p.payment_date >= ?1 AND p.payment_date <= ?2",
        ) {
            if let Ok(rows) = stmt.query_map(params![start_date, end_date], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            }) {
                for (vid, amt) in rows.flatten() {
                    *paid_by_vendor_id.entry(vid).or_insert(0) += amt;
                }
            }
        }

        let mut eligible_vendors = Vec::new();
        let mut reportable_count = 0usize;
        let mut total_reportable_cents = 0i64;
        let mut warning_count = 0usize;

        for v in vendors.into_iter().filter(|v| v.is_1099_eligible) {
            let paid = *paid_by_vendor_id.get(&v.id).unwrap_or(&0)
                + *paid_by_vendor_name
                    .get(&v.name.trim().to_lowercase())
                    .unwrap_or(&0);
            let meets = paid >= threshold_cents;
            let missing_tin = v.tax_id.trim().is_empty();
            let missing_addr = v.address.trim().is_empty();
            if meets {
                reportable_count += 1;
                total_reportable_cents += paid;
                if missing_tin || missing_addr {
                    warning_count += 1;
                }
            }
            eligible_vendors.push(Form1099VendorRow {
                vendor_id: v.id,
                vendor_name: v.name,
                company_name: v.company_name,
                email: v.email,
                address: v.address,
                tax_id: v.tax_id,
                total_paid_cents: paid,
                meets_threshold: meets,
                missing_tax_id: missing_tin,
                missing_address: missing_addr,
            });
        }

        eligible_vendors.sort_by(|a, b| b.total_paid_cents.cmp(&a.total_paid_cents));

        Ok(Form1099FilingSummary {
            tax_year,
            threshold_cents,
            eligible_vendors,
            reportable_count,
            total_reportable_cents,
            warning_count,
        })
    }

    pub fn export_1099_iris_csv(&self, tax_year: i32) -> LedgerResult<String> {
        let summary = self.get_1099_filing_summary(tax_year)?;
        let payer = self
            .get_company_metadata()?
            .map(|m| m.legal_name)
            .unwrap_or_else(|| "Payer".to_string());

        let mut csv = String::from(
            "TaxYear,FormType,PayerName,RecipientName,RecipientCompany,RecipientTIN,RecipientAddress,RecipientEmail,Box1_NonemployeeCompensation,Reportable\n",
        );
        for row in &summary.eligible_vendors {
            csv.push_str(&format!(
                "{},1099-NEC,{},{},{},{},{},{},{:.2},{}\n",
                tax_year,
                escape_csv(&payer),
                escape_csv(&row.vendor_name),
                escape_csv(&row.company_name),
                escape_csv(&row.tax_id),
                escape_csv(&row.address),
                escape_csv(&row.email),
                (row.total_paid_cents as f64) / 100.0,
                if row.meets_threshold { "YES" } else { "BELOW_600" }
            ));
        }
        Ok(csv)
    }

    // =========================================================================
    // 2. Tax Line Mapping & TurboTax/H&R Block `.TXF` Export
    // =========================================================================

    pub fn list_account_tax_mappings(&self) -> LedgerResult<Vec<AccountTaxMapping>> {
        let accounts = self.list_accounts_with_balances(true, None)?;
        let mut stored: HashMap<String, (String, String, String, i32)> = HashMap::new();

        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT account_id, tax_form, tax_line_code, tax_line_label, txf_code FROM account_tax_mappings",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i32>(4)?,
                ))
            }) {
                for (aid, form, code, label, txf) in rows.flatten() {
                    stored.insert(aid, (form, code, label, txf));
                }
            }
        }

        let mut out = Vec::new();
        for a in accounts {
            let sub = format!("{:?}", a.account.account_subtype);
            if let Some((form, code, label, txf)) = stored.get(&a.account.id) {
                out.push(AccountTaxMapping {
                    account_id: a.account.id,
                    account_code: a.account.code,
                    account_name: a.account.name,
                    account_subtype: sub,
                    tax_form: form.clone(),
                    tax_line_code: code.clone(),
                    tax_line_label: label.clone(),
                    txf_code: *txf,
                });
            } else {
                out.push(AccountTaxMapping {
                    account_id: a.account.id,
                    account_code: a.account.code,
                    account_name: a.account.name,
                    account_subtype: sub,
                    tax_form: String::new(),
                    tax_line_code: String::new(),
                    tax_line_label: String::new(),
                    txf_code: 0,
                });
            }
        }
        Ok(out)
    }

    pub fn upsert_account_tax_mapping(
        &mut self,
        input: UpsertTaxMappingInput,
    ) -> LedgerResult<AccountTaxMapping> {
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO account_tax_mappings (account_id, tax_form, tax_line_code, tax_line_label, txf_code, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(account_id) DO UPDATE SET
                   tax_form = excluded.tax_form,
                   tax_line_code = excluded.tax_line_code,
                   tax_line_label = excluded.tax_line_label,
                   txf_code = excluded.txf_code,
                   updated_at = excluded.updated_at",
                params![
                    input.account_id,
                    input.tax_form.trim(),
                    input.tax_line_code.trim(),
                    input.tax_line_label.trim(),
                    input.txf_code,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_account_tax_mappings()?
            .into_iter()
            .find(|m| m.account_id == input.account_id)
            .ok_or_else(|| LedgerError::NotFound("Account tax mapping not found".to_string()))
    }

    pub fn auto_map_tax_lines(&mut self, tax_form: &str) -> LedgerResult<Vec<AccountTaxMapping>> {
        let accounts = self.list_accounts_with_balances(true, None)?;
        let now = Utc::now().to_rfc3339();
        let normalized_form = if tax_form.trim().is_empty() {
            "SCHEDULE_C"
        } else {
            tax_form.trim()
        };

        for a in &accounts {
            if let Some((code, label, txf)) =
                suggest_tax_mapping(&a.account.name, a.account.account_subtype, normalized_form)
            {
                let _ = self.sqlite.execute(
                    "INSERT INTO account_tax_mappings (account_id, tax_form, tax_line_code, tax_line_label, txf_code, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(account_id) DO UPDATE SET
                       tax_form = excluded.tax_form,
                       tax_line_code = excluded.tax_line_code,
                       tax_line_label = excluded.tax_line_label,
                       txf_code = excluded.txf_code,
                       updated_at = excluded.updated_at",
                    params![a.account.id, normalized_form, code, label, txf, now],
                );
            }
        }

        self.list_account_tax_mappings()
    }

    pub fn get_tax_line_summary(
        &mut self,
        start_date: &str,
        end_date: &str,
        tax_form: &str,
    ) -> LedgerResult<TaxLineSummaryReport> {
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;

        let mappings = self.list_account_tax_mappings()?;
        let map_by_id: HashMap<String, AccountTaxMapping> = mappings
            .into_iter()
            .filter(|m| !m.tax_line_code.is_empty())
            .map(|m| (m.account_id.clone(), m))
            .collect();

        let accounts = self.list_accounts_with_balances(true, None)?;
        let acct_subtype_map: HashMap<String, AccountSubtype> = accounts
            .iter()
            .map(|a| (a.account.id.clone(), a.account.account_subtype))
            .collect();
        let acct_name_map: HashMap<String, String> = accounts
            .iter()
            .map(|a| (a.account.id.clone(), a.account.name.clone()))
            .collect();

        // Query period activity per account from posted journal entries
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT jl.account_id,
                        COALESCE(SUM(jl.debit_cents), 0),
                        COALESCE(SUM(jl.credit_cents), 0)
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 WHERE je.status = 'POSTED'
                   AND je.entry_date >= ?1
                   AND je.entry_date <= ?2
                 GROUP BY jl.account_id",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows_iter = stmt
            .query_map(params![start_date, end_date], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        #[derive(Default)]
        struct AccGroup {
            tax_form: String,
            tax_line_code: String,
            tax_line_label: String,
            txf_code: i32,
            account_count: usize,
            total_cents: i64,
            is_income: bool,
        }

        let mut grouped: BTreeMap<String, AccGroup> = BTreeMap::new();

        for item in rows_iter.flatten() {
            let (aid, dr, cr) = item;
            let Some(subtype) = acct_subtype_map.get(&aid).copied() else {
                continue;
            };
            let is_income = matches!(subtype, AccountSubtype::Income | AccountSubtype::OtherIncome);
            let is_expense = matches!(
                subtype,
                AccountSubtype::CostOfGoodsSold
                    | AccountSubtype::Expense
                    | AccountSubtype::OtherExpense
            );
            if !is_income && !is_expense {
                continue;
            }
            let signed_cents = if is_income { cr - dr } else { dr - cr };

            let (form, line_code, line_label, txf) = if let Some(m) = map_by_id.get(&aid) {
                (
                    m.tax_form.clone(),
                    m.tax_line_code.clone(),
                    m.tax_line_label.clone(),
                    m.txf_code,
                )
            } else {
                let name = acct_name_map.get(&aid).map(|s| s.as_str()).unwrap_or("");
                if let Some((c, lbl, code)) = suggest_tax_mapping(name, subtype, tax_form) {
                    (tax_form.to_string(), c.to_string(), lbl.to_string(), code)
                } else {
                    continue;
                }
            };

            let entry = grouped.entry(line_code.clone()).or_default();
            entry.tax_form = form;
            entry.tax_line_code = line_code;
            entry.tax_line_label = line_label;
            entry.txf_code = txf;
            entry.account_count += 1;
            entry.total_cents += signed_cents;
            entry.is_income = is_income;
        }

        let mut total_income_cents = 0i64;
        let mut total_deductions_cents = 0i64;
        let mut out_rows = Vec::new();
        for (_, g) in grouped {
            if g.is_income {
                total_income_cents += g.total_cents;
            } else {
                total_deductions_cents += g.total_cents;
            }
            out_rows.push(TaxLineSummaryRow {
                tax_form: g.tax_form,
                tax_line_code: g.tax_line_code,
                tax_line_label: g.tax_line_label,
                txf_code: g.txf_code,
                account_count: g.account_count,
                total_cents: g.total_cents,
            });
        }

        Ok(TaxLineSummaryReport {
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            tax_form: tax_form.to_string(),
            rows: out_rows,
            total_income_cents,
            total_deductions_cents,
            estimated_taxable_cents: total_income_cents - total_deductions_cents,
        })
    }

    /// Exports Tax Line totals into standard Intuit Tax Exchange Format (`.TXF` v042)
    /// compatible with TurboTax, H&R Block, and ProConnect/Lacerte.
    pub fn export_txf(
        &mut self,
        start_date: &str,
        end_date: &str,
        tax_form: &str,
    ) -> LedgerResult<String> {
        let summary = self.get_tax_line_summary(start_date, end_date, tax_form)?;
        let today_qb = iso_to_qb_date(&Utc::now().format("%Y-%m-%d").to_string());
        let mut out = format!("V042\r\nALedger\r\nD{}\r\n^\r\n", today_qb);

        for row in &summary.rows {
            if row.txf_code <= 0 || row.total_cents == 0 {
                continue;
            }
            out.push_str(&format!(
                "TD\r\nN{}\r\nC1\r\nL1\r\n${:.2}\r\nX{}\r\n^\r\n",
                row.txf_code,
                (row.total_cents as f64) / 100.0,
                row.tax_line_label
            ));
        }
        Ok(out)
    }

    // =========================================================================
    // 3. One-Click CPA Year-End Audit Bundle (ZIP in Base64)
    // =========================================================================

    pub fn export_cpa_audit_bundle_zip(
        &mut self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<String> {
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;

        let pnl = self.get_profit_and_loss(
            start_date,
            end_date,
            ledger_core::AccountingBasis::Accrual,
            ReportEngine::DuckDb,
        )?;
        let bs = self.get_balance_sheet(
            end_date,
            ledger_core::AccountingBasis::Accrual,
            ReportEngine::DuckDb,
        )?;
        let tb = self.get_trial_balance(end_date, ReportEngine::DuckDb)?;
        let gl = self.get_general_ledger_report(start_date, end_date, ReportEngine::DuckDb)?;
        let ar = self.get_ar_aging_report(end_date, ReportEngine::DuckDb)?;
        let ap = self.get_ap_aging_report(end_date, ReportEngine::DuckDb)?;
        let year: i32 = end_date.get(0..4).and_then(|s| s.parse().ok()).unwrap_or(2026);
        let iris_1099 = self.export_1099_iris_csv(year)?;
        let txf = self.export_txf(start_date, end_date, "SCHEDULE_C")?;
        let audit_logs = self.list_audit_logs(500)?;

        // P&L CSV
        let mut pnl_csv = String::from("Section,AccountCode,AccountName,Amount\n");
        for r in &pnl.income_rows {
            pnl_csv.push_str(&format!(
                "Revenue,{},{},{:.2}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                (r.amount_cents as f64) / 100.0
            ));
        }
        for r in &pnl.other_income_rows {
            pnl_csv.push_str(&format!(
                "OtherIncome,{},{},{:.2}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                (r.amount_cents as f64) / 100.0
            ));
        }
        for r in &pnl.cogs_rows {
            pnl_csv.push_str(&format!(
                "COGS,{},{},{:.2}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                (r.amount_cents as f64) / 100.0
            ));
        }
        for r in &pnl.expense_rows {
            pnl_csv.push_str(&format!(
                "Expense,{},{},{:.2}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                (r.amount_cents as f64) / 100.0
            ));
        }
        for r in &pnl.other_expense_rows {
            pnl_csv.push_str(&format!(
                "OtherExpense,{},{},{:.2}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                (r.amount_cents as f64) / 100.0
            ));
        }
        pnl_csv.push_str(&format!(
            "NET_INCOME,,,{:.2}\n",
            (pnl.net_income_cents as f64) / 100.0
        ));

        // Balance Sheet CSV
        let mut bs_csv = String::from("Section,AccountCode,AccountName,Balance\n");
        for r in bs
            .current_asset_rows
            .iter()
            .chain(bs.fixed_asset_rows.iter())
            .chain(bs.other_asset_rows.iter())
        {
            bs_csv.push_str(&format!(
                "Asset,{},{},{:.2}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                (r.amount_cents as f64) / 100.0
            ));
        }
        for r in bs
            .current_liability_rows
            .iter()
            .chain(bs.long_term_liability_rows.iter())
        {
            bs_csv.push_str(&format!(
                "Liability,{},{},{:.2}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                (r.amount_cents as f64) / 100.0
            ));
        }
        for r in &bs.equity_rows {
            bs_csv.push_str(&format!(
                "Equity,{},{},{:.2}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                (r.amount_cents as f64) / 100.0
            ));
        }

        // Trial Balance CSV
        let mut tb_csv = String::from("AccountCode,AccountName,Type,Debit,Credit\n");
        for r in &tb.rows {
            tb_csv.push_str(&format!(
                "{},{},{},{:.2},{:.2}\n",
                escape_csv(&r.account_code),
                escape_csv(&r.account_name),
                escape_csv(&format!("{:?}", r.account_type)),
                (r.debit_balance_cents as f64) / 100.0,
                (r.credit_balance_cents as f64) / 100.0
            ));
        }

        // General Ledger CSV
        let mut gl_csv = String::from(
            "AccountCode,AccountName,Date,EntryNumber,CounterAccount,Memo,Description,Debit,Credit,RunningBalance\n",
        );
        for sec in &gl.sections {
            for row in &sec.lines {
                gl_csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{:.2},{:.2},{:.2}\n",
                    escape_csv(&sec.account_code),
                    escape_csv(&sec.account_name),
                    escape_csv(&row.entry_date),
                    escape_csv(&row.entry_number),
                    escape_csv(&row.split_account_summary),
                    escape_csv(&row.memo),
                    escape_csv(&row.line_description),
                    (row.debit_cents as f64) / 100.0,
                    (row.credit_cents as f64) / 100.0,
                    (row.running_balance_cents as f64) / 100.0
                ));
            }
        }

        // A/R & A/P Aging CSV
        let mut aging_csv = String::from(
            "Ledger,PartyName,DocNumber,Date,DueDate,DaysPastDue,Bucket,BalanceDue\n",
        );
        for r in &ar.invoice_rows {
            aging_csv.push_str(&format!(
                "AR,{},{},{},{},{},{},{:.2}\n",
                escape_csv(&r.customer_name),
                escape_csv(&r.invoice_number),
                escape_csv(&r.invoice_date),
                escape_csv(&r.due_date),
                r.days_past_due,
                escape_csv(&r.bucket),
                (r.balance_due_cents as f64) / 100.0
            ));
        }
        for r in &ap.bill_rows {
            aging_csv.push_str(&format!(
                "AP,{},{},{},{},{},{},{:.2}\n",
                escape_csv(&r.vendor_name),
                escape_csv(&r.bill_number),
                escape_csv(&r.bill_date),
                escape_csv(&r.due_date),
                r.days_past_due,
                escape_csv(&r.bucket),
                (r.balance_due_cents as f64) / 100.0
            ));
        }

        // Audit Trail CSV
        let mut audit_csv = String::from("Timestamp,EventType,EntityType,EntityId,Summary\n");
        for l in &audit_logs {
            audit_csv.push_str(&format!(
                "{},{},{},{},{}\n",
                escape_csv(&l.created_at),
                escape_csv(&l.event_type),
                escape_csv(&l.entity_type),
                escape_csv(&l.entity_id),
                escape_csv(&l.summary)
            ));
        }

        // Collect decoded receipt attachments
        let mut decoded_receipts: Vec<(String, Vec<u8>)> = Vec::new();
        if let Ok(mut stmt) = self
            .sqlite
            .prepare("SELECT file_name, content_base64 FROM document_attachments")
        {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for (idx, (fname, b64)) in rows.flatten().enumerate() {
                    let clean_b64 = b64.split(',').next_back().unwrap_or(&b64);
                    if let Ok(bytes) = BASE64.decode(clean_b64.trim()) {
                        let safe = fname.replace(['/', '\\', ':'], "_");
                        decoded_receipts.push((format!("receipts/{:03}_{}", idx + 1, safe), bytes));
                    }
                }
            }
        }

        let readme = format!(
            "CPA Year-End Audit Bundle ({} to {})\n\
             ====================================================\n\
             Included Files:\n\
             - 01_Profit_and_Loss.csv\n\
             - 02_Balance_Sheet.csv\n\
             - 03_Trial_Balance.csv\n\
             - 04_General_Ledger_Detail.csv\n\
             - 05_AR_AP_Aging.csv\n\
             - 06_1099_NEC_Summary.csv\n\
             - 07_ScheduleC_Export.txf (TurboTax / H&R Block)\n\
             - 08_Audit_Trail.csv\n\
             - receipts/* ({} attached source document(s))\n",
            start_date,
            end_date,
            decoded_receipts.len()
        );

        let mut files: Vec<(&str, &[u8])> = vec![
            ("README_CPA_BUNDLE.txt", readme.as_bytes()),
            ("01_Profit_and_Loss.csv", pnl_csv.as_bytes()),
            ("02_Balance_Sheet.csv", bs_csv.as_bytes()),
            ("03_Trial_Balance.csv", tb_csv.as_bytes()),
            ("04_General_Ledger_Detail.csv", gl_csv.as_bytes()),
            ("05_AR_AP_Aging.csv", aging_csv.as_bytes()),
            ("06_1099_NEC_Summary.csv", iris_1099.as_bytes()),
            ("07_ScheduleC_Export.txf", txf.as_bytes()),
            ("08_Audit_Trail.csv", audit_csv.as_bytes()),
        ];
        for (path, data) in &decoded_receipts {
            files.push((path.as_str(), data.as_slice()));
        }

        let zip_bytes = build_zip_archive(&files);
        Ok(BASE64.encode(zip_bytes))
    }

    // =========================================================================
    // 4. Email Settings, Outbox Log & Overdue Invoice Reminders
    // =========================================================================

    pub fn get_email_settings(&self) -> LedgerResult<EmailSettings> {
        let company_name = self
            .get_company_metadata()?
            .map(|m| m.name)
            .unwrap_or_else(|| "Our Company".to_string());

        let row = self
            .sqlite
            .query_row(
                "SELECT sender_name, sender_email, reply_to, default_invoice_subject,
                        default_invoice_body, default_reminder_subject, default_reminder_body
                 FROM email_settings WHERE id = 'default'",
                [],
                |r| {
                    Ok(EmailSettings {
                        sender_name: r.get(0)?,
                        sender_email: r.get(1)?,
                        reply_to: r.get(2)?,
                        default_invoice_subject: r.get(3)?,
                        default_invoice_body: r.get(4)?,
                        default_reminder_subject: r.get(5)?,
                        default_reminder_body: r.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(row.unwrap_or(EmailSettings {
            sender_name: company_name.clone(),
            sender_email: "billing@company.local".to_string(),
            reply_to: String::new(),
            default_invoice_subject: format!("Invoice {{docNumber}} from {}", company_name),
            default_invoice_body: format!(
                "Hello {{customerName}},\n\nPlease find attached Invoice {{docNumber}} for {{amount}}.\n\nThank you for your business,\n{}",
                company_name
            ),
            default_reminder_subject: format!(
                "Payment Reminder: Invoice {{docNumber}} is {{daysOverdue}} days past due"
            ),
            default_reminder_body: format!(
                "Hello {{customerName}},\n\nThis is a friendly reminder that Invoice {{docNumber}} (balance {{amount}}) was due on {{dueDate}} ({{daysOverdue}} days past due).\n\nPlease remit payment at your earliest convenience.\n\nThank you,\n{}",
                company_name
            ),
        }))
    }

    pub fn save_email_settings(&mut self, input: EmailSettings) -> LedgerResult<EmailSettings> {
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO email_settings (
                    id, sender_name, sender_email, reply_to, default_invoice_subject,
                    default_invoice_body, default_reminder_subject, default_reminder_body, updated_at
                 ) VALUES ('default', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                   sender_name = excluded.sender_name,
                   sender_email = excluded.sender_email,
                   reply_to = excluded.reply_to,
                   default_invoice_subject = excluded.default_invoice_subject,
                   default_invoice_body = excluded.default_invoice_body,
                   default_reminder_subject = excluded.default_reminder_subject,
                   default_reminder_body = excluded.default_reminder_body,
                   updated_at = excluded.updated_at",
                params![
                    input.sender_name.trim(),
                    input.sender_email.trim(),
                    input.reply_to.trim(),
                    input.default_invoice_subject,
                    input.default_invoice_body,
                    input.default_reminder_subject,
                    input.default_reminder_body,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        self.get_email_settings()
    }

    pub fn list_email_outbox_logs(&self, limit: usize) -> LedgerResult<Vec<EmailOutboxLogEntry>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, doc_type, doc_number, recipient_email, subject, delivery_method, status, sent_at
                 FROM email_outbox_log ORDER BY sent_at DESC LIMIT ?1",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok(EmailOutboxLogEntry {
                    id: r.get(0)?,
                    doc_type: r.get(1)?,
                    doc_number: r.get(2)?,
                    recipient_email: r.get(3)?,
                    subject: r.get(4)?,
                    delivery_method: r.get(5)?,
                    status: r.get(6)?,
                    sent_at: r.get(7)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn record_email_dispatch(
        &mut self,
        input: RecordEmailDispatchInput,
    ) -> LedgerResult<EmailOutboxLogEntry> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO email_outbox_log (
                    id, doc_type, doc_number, recipient_email, subject, delivery_method, status, sent_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'SENT', ?7)",
                params![
                    id,
                    input.doc_type.trim(),
                    input.doc_number.trim(),
                    input.recipient_email.trim(),
                    input.subject.trim(),
                    input.delivery_method.trim(),
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(EmailOutboxLogEntry {
            id,
            doc_type: input.doc_type,
            doc_number: input.doc_number,
            recipient_email: input.recipient_email,
            subject: input.subject,
            delivery_method: input.delivery_method,
            status: "SENT".to_string(),
            sent_at: now,
        })
    }

    pub fn list_overdue_invoice_reminders(
        &self,
        as_of_date: &str,
    ) -> LedgerResult<Vec<OverdueInvoiceReminder>> {
        let as_of = validate_iso_date(as_of_date)?;
        let settings = self.get_email_settings()?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT i.id, i.invoice_number, i.customer_id, i.customer_name,
                        COALESCE(c.email, ''), i.invoice_date, i.due_date, i.balance_due_cents
                 FROM invoices i
                 LEFT JOIN customers c ON c.id = i.customer_id
                 WHERE i.status IN ('OPEN', 'PARTIAL')
                   AND i.balance_due_cents > 0
                   AND i.due_date < ?1
                 ORDER BY i.due_date ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![as_of_date], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for item in rows.flatten() {
            let (id, inv_num, cust_id, cust_name, email, inv_date, due_date, bal) = item;
            let days_overdue = chrono::NaiveDate::parse_from_str(&due_date, "%Y-%m-%d")
                .map(|d| (as_of - d).num_days().max(1))
                .unwrap_or(1);
            let amt_fmt = format!("${:.2}", (bal as f64) / 100.0);

            let replace_vars = |tpl: &str| {
                tpl.replace("{docNumber}", &inv_num)
                    .replace("{customerName}", &cust_name)
                    .replace("{amount}", &amt_fmt)
                    .replace("{dueDate}", &due_date)
                    .replace("{daysOverdue}", &days_overdue.to_string())
            };

            let suggested_subject = replace_vars(&settings.default_reminder_subject);
            let suggested_body = replace_vars(&settings.default_reminder_body);

            out.push(OverdueInvoiceReminder {
                invoice_id: id,
                invoice_number: inv_num,
                customer_id: cust_id,
                customer_name: cust_name,
                customer_email: email,
                invoice_date: inv_date,
                due_date,
                days_overdue,
                balance_due_cents: bal,
                suggested_subject,
                suggested_body,
            });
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
    fn test_tax_cpa_bundle_1099_txf_and_overdue_reminders() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Tax Test Co".to_string(),
                legal_name: "Tax Test Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        let mappings = storage.auto_map_tax_lines("SCHEDULE_C").unwrap();
        assert!(mappings.iter().any(|m| !m.tax_line_code.is_empty()));

        let txf = storage
            .export_txf("2026-01-01", "2026-12-31", "SCHEDULE_C")
            .unwrap();
        assert!(txf.starts_with("V042\r\nALedger\r\n"));

        let s1099 = storage.get_1099_filing_summary(2026).unwrap();
        assert!(s1099.reportable_count >= 1);
        let iris = storage.export_1099_iris_csv(2026).unwrap();
        assert!(iris.contains("1099-NEC"));

        let zip_b64 = storage
            .export_cpa_audit_bundle_zip("2026-01-01", "2026-12-31")
            .unwrap();
        let bytes = BASE64.decode(zip_b64).unwrap();
        assert_eq!(&bytes[0..4], &[0x50, 0x4B, 0x03, 0x04]);

        let reminders = storage.list_overdue_invoice_reminders("2026-12-31").unwrap();
        assert!(!reminders.is_empty());

        let log = storage
            .record_email_dispatch(RecordEmailDispatchInput {
                doc_type: "INVOICE".to_string(),
                doc_number: reminders[0].invoice_number.clone(),
                recipient_email: "billing@client.test".to_string(),
                subject: reminders[0].suggested_subject.clone(),
                delivery_method: "EML".to_string(),
            })
            .unwrap();
        assert_eq!(log.status, "SENT");
    }
}
