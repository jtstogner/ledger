use crate::LedgerStorage;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use flate2::{write::DeflateEncoder, Compression, Crc};
use ledger_core::{AccountSubtype, LedgerResult};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Write;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QbExportValidationReport {
    pub accounts_count: usize,
    pub customers_count: usize,
    pub vendors_count: usize,
    pub employees_count: usize,
    pub items_count: usize,
    pub classes_count: usize,
    pub journal_entries_count: usize,
    pub invoices_count: usize,
    pub bills_count: usize,
    pub estimates_count: usize,
    pub purchase_orders_count: usize,
    pub is_balanced: bool,
    pub trial_balance_diff_cents: i64,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Converts `YYYY-MM-DD` to QuickBooks Desktop `MM/DD/YYYY`. Passes through unparsed inputs safely.
pub fn iso_to_qb_date(iso: &str) -> String {
    let trimmed = iso.trim();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() == 3 && parts[0].len() == 4 {
        return format!("{}/{}/{}", parts[1], parts[2], parts[0]);
    }
    trimmed.to_string()
}

/// Strips tabs and newlines that would corrupt tab-delimited `.IIF` rows.
pub fn sanitize_iif_field(val: &str) -> String {
    val.replace(['\t', '\r', '\n'], " ").trim().to_string()
}

pub fn map_source_type_to_qb_trnstype(src: &str) -> &'static str {
    match src.trim().to_uppercase().as_str() {
        "INVOICE" => "INVOICE",
        "CUSTOMER_PAYMENT" | "PAYMENT" => "PAYMENT",
        "BANK_DEPOSIT" | "DEPOSIT" => "DEPOSIT",
        "VENDOR_BILL" | "BILL" => "BILL",
        "BILL_PAYMENT" | "BILLPMT" => "BILLPMT",
        "DIRECT_DISBURSEMENT" | "CHECK" => "CHECK",
        "CREDIT_CARD" => "CREDIT CARD",
        "CREDIT_MEMO" => "CREDIT MEMO",
        "SALES_RECEIPT" | "CASH SALE" => "CASH SALE",
        "VENDOR_CREDIT" => "BILL",
        "FUNDS_TRANSFER" | "TRANSFER" => "TRANSFER",
        "PAYROLL" | "PAYCHECK" => "PAYCHECK",
        "INVENTORY_ADJUSTMENT" => "GENERAL JOURNAL",
        "ESTIMATE" => "ESTIMATE",
        "PURCHASE_ORDER" | "PURCHORD" => "PURCHORD",
        _ => "GENERAL JOURNAL",
    }
}

pub fn map_subtype_to_qb_accnttype(subtype: AccountSubtype) -> &'static str {
    match subtype {
        AccountSubtype::Bank => "BANK",
        AccountSubtype::AccountsReceivable => "AR",
        AccountSubtype::OtherCurrentAsset => "OCASSET",
        AccountSubtype::Inventory => "INV",
        AccountSubtype::FixedAsset => "FIXASSET",
        AccountSubtype::OtherAsset => "OASSET",
        AccountSubtype::AccountsPayable => "AP",
        AccountSubtype::CreditCard => "CCARD",
        AccountSubtype::OtherCurrentLiability => "OCLIAB",
        AccountSubtype::LongTermLiability => "LTLIAB",
        AccountSubtype::OwnersEquity
        | AccountSubtype::RetainedEarnings
        | AccountSubtype::OpeningBalanceEquity => "EQUITY",
        AccountSubtype::Income => "INC",
        AccountSubtype::OtherIncome => "EXINC",
        AccountSubtype::CostOfGoodsSold => "COGS",
        AccountSubtype::Expense => "EXP",
        AccountSubtype::OtherExpense => "EXEXP",
    }
}

pub fn map_subtype_to_qbo_detail_type(subtype: AccountSubtype) -> (&'static str, &'static str) {
    match subtype {
        AccountSubtype::Bank => ("Bank", "Checking"),
        AccountSubtype::AccountsReceivable => (
            "Accounts receivable (A/R)",
            "Accounts Receivable (A/R)",
        ),
        AccountSubtype::OtherCurrentAsset => ("Other Current Assets", "Other Current Assets"),
        AccountSubtype::Inventory => ("Other Current Assets", "Inventory"),
        AccountSubtype::FixedAsset => ("Fixed Assets", "Machinery & Equipment"),
        AccountSubtype::OtherAsset => ("Other Assets", "Other Long-term Assets"),
        AccountSubtype::AccountsPayable => ("Accounts payable (A/P)", "Accounts Payable (A/P)"),
        AccountSubtype::CreditCard => ("Credit Card", "Credit Card"),
        AccountSubtype::OtherCurrentLiability => {
            ("Other Current Liabilities", "Other Current Liabilities")
        }
        AccountSubtype::LongTermLiability => ("Long Term Liabilities", "Notes Payable"),
        AccountSubtype::OwnersEquity => ("Equity", "Owner's Equity"),
        AccountSubtype::RetainedEarnings => ("Equity", "Retained Earnings"),
        AccountSubtype::OpeningBalanceEquity => ("Equity", "Opening Balance Equity"),
        AccountSubtype::Income => ("Income", "Sales of Product Income"),
        AccountSubtype::OtherIncome => ("Other Income", "Other Miscellaneous Income"),
        AccountSubtype::CostOfGoodsSold => ("Cost of Goods Sold", "Supplies & Materials - COGS"),
        AccountSubtype::Expense => ("Expenses", "Office/General Administrative Expenses"),
        AccountSubtype::OtherExpense => ("Other Expense", "Other Miscellaneous Expense"),
    }
}

/// Builds a standard PKZIP archive in memory using `flate2` Deflate compression and CRC32.
/// Works on all platforms with zero extra crate dependencies.
pub fn build_zip_archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    struct CentralMeta {
        name: Vec<u8>,
        crc32: u32,
        comp_size: u32,
        uncomp_size: u32,
        method: u16,
        local_offset: u32,
    }

    let mut out = Vec::new();
    let mut central: Vec<CentralMeta> = Vec::with_capacity(entries.len());

    for (raw_name, data) in entries {
        let name_clean = raw_name.replace('\\', "/");
        let name_bytes = name_clean.as_bytes().to_vec();

        let mut crc = Crc::new();
        crc.update(data);
        let crc32 = crc.sum();

        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        let compressed = if enc.write_all(data).is_ok() {
            enc.finish().unwrap_or_else(|_| data.to_vec())
        } else {
            data.to_vec()
        };

        let (method, payload): (u16, &[u8]) = if compressed.len() < data.len() {
            (8u16, &compressed)
        } else {
            (0u16, data)
        };

        let local_offset = out.len() as u32;
        let comp_size = payload.len() as u32;
        let uncomp_size = data.len() as u32;

        // Local file header (30 bytes + filename)
        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 filename flag
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0x5421u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc32.to_le_bytes());
        out.extend_from_slice(&comp_size.to_le_bytes());
        out.extend_from_slice(&uncomp_size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(&name_bytes);
        out.extend_from_slice(payload);

        central.push(CentralMeta {
            name: name_bytes,
            crc32,
            comp_size,
            uncomp_size,
            method,
            local_offset,
        });
    }

    let central_offset = out.len() as u32;
    for meta in &central {
        out.extend_from_slice(&0x02014b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version made by
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8
        out.extend_from_slice(&meta.method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0x5421u16.to_le_bytes()); // mod date
        out.extend_from_slice(&meta.crc32.to_le_bytes());
        out.extend_from_slice(&meta.comp_size.to_le_bytes());
        out.extend_from_slice(&meta.uncomp_size.to_le_bytes());
        out.extend_from_slice(&(meta.name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra
        out.extend_from_slice(&0u16.to_le_bytes()); // comment
        out.extend_from_slice(&0u16.to_le_bytes()); // disk start
        out.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        out.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        out.extend_from_slice(&meta.local_offset.to_le_bytes());
        out.extend_from_slice(&meta.name);
    }
    let central_size = (out.len() as u32) - central_offset;
    let total_entries = central.len() as u16;

    // End of central directory (22 bytes)
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&total_entries.to_le_bytes());
    out.extend_from_slice(&total_entries.to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    out
}

pub(crate) fn escape_csv(val: &str) -> String {
    if val.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", val.replace('"', "\"\""))
    } else {
        val.to_string()
    }
}

fn escape_xml(val: &str) -> String {
    val.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

impl LedgerStorage {
    /// Resolves `source_id -> entity display name` across A/R, A/P, Check, and Payroll tables
    /// so exported QuickBooks Desktop `.IIF` / QBXML lines include the required `NAME` field.
    pub(crate) fn build_source_entity_name_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        let queries = [
            "SELECT id, customer_name FROM invoices",
            "SELECT id, customer_name FROM customer_payments",
            "SELECT id, customer_name FROM sales_receipts",
            "SELECT id, customer_name FROM credit_memos",
            "SELECT id, customer_name FROM customer_refunds",
            "SELECT id, vendor_name FROM vendor_bills",
            "SELECT id, vendor_name FROM vendor_credits",
            "SELECT id, payee_name FROM direct_disbursements",
            "SELECT id, employee_name FROM paychecks",
        ];
        for sql in queries {
            if let Ok(mut stmt) = self.sqlite.prepare(sql) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                }) {
                    for (id, name) in rows.flatten() {
                        map.insert(id, name);
                    }
                }
            }
        }
        // Bill payments map via first allocation
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT bill_payment_id, MIN(vendor_name) FROM bill_payment_allocations GROUP BY bill_payment_id",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for (id, name) in rows.flatten() {
                    map.entry(id).or_insert(name);
                }
            }
        }
        map
    }

    pub(crate) fn build_reconciled_line_set(&self) -> HashSet<String> {
        let mut set = HashSet::new();
        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT line_id FROM journal_line_clearance WHERE cleared_status IN ('CLEARED', 'RECONCILED')",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                for id in rows.flatten() {
                    set.insert(id);
                }
            }
        }
        set
    }

    /// Pre-flight validator verifying QuickBooks Desktop & Online export readiness.
    pub fn validate_qb_export(&self) -> LedgerResult<QbExportValidationReport> {
        let accounts = self.list_accounts_with_balances(true, None)?;
        let customers = self.list_customers()?;
        let vendors = self.list_vendors()?;
        let items = self.list_items()?;
        let classes = self.list_classes()?;
        let entries = self.list_journal_entries(None, None)?;
        let invoices = self.list_invoices(None, None)?;
        let bills = self.list_vendor_bills(None, None)?;

        let employees_count: usize = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM employees", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize;
        let estimates_count: usize = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM estimates", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize;
        let purchase_orders_count: usize = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM purchase_orders", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0) as usize;

        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        // Duplicate account name check (QB requires unique account names)
        let mut seen_acc_names = HashSet::new();
        for a in &accounts {
            let lower = a.account.name.trim().to_lowercase();
            if !seen_acc_names.insert(lower) {
                warnings.push(format!(
                    "Duplicate account name '{}' may merge during QuickBooks import.",
                    a.account.name
                ));
            }
            if a.account.name.contains(':') {
                // valid QB subaccount separator, just verify parent or warn cleanly
            }
        }

        // Balance check across all posted journal entries
        let mut total_dr = 0i64;
        let mut total_cr = 0i64;
        let source_names = self.build_source_entity_name_map();
        let mut ar_ap_missing_name = 0usize;

        for je in &entries {
            if je.status == ledger_core::EntryStatus::Voided {
                continue;
            }
            total_dr += je.total_debit_cents;
            total_cr += je.total_credit_cents;
            if je.total_debit_cents != je.total_credit_cents {
                errors.push(format!(
                    "Journal Entry {} ({}) is unbalanced ({} vs {}).",
                    je.entry_number,
                    je.entry_date,
                    je.total_debit_cents,
                    je.total_credit_cents
                ));
            }
            let resolved = je
                .source_id
                .as_ref()
                .and_then(|sid| source_names.get(sid));
            if resolved.is_none()
                && je.lines.iter().any(|l| {
                    let n = l.account_name.to_lowercase();
                    n.contains("accounts receivable") || n.contains("accounts payable")
                })
            {
                ar_ap_missing_name += 1;
            }
        }

        if ar_ap_missing_name > 0 {
            warnings.push(format!(
                "{} manual A/R or A/P journal entry(ies) have no customer/vendor Name attached; QuickBooks Desktop may ask you to pick a Name on import.",
                ar_ap_missing_name
            ));
        }

        let long_item_names = items.iter().filter(|i| i.name.len() > 31).count();
        if long_item_names > 0 {
            warnings.push(format!(
                "{} item name(s) exceed QuickBooks Desktop's 31-character recommendation.",
                long_item_names
            ));
        }

        let trial_balance_diff_cents = total_dr - total_cr;
        let is_balanced = trial_balance_diff_cents == 0 && errors.is_empty();

        Ok(QbExportValidationReport {
            accounts_count: accounts.len(),
            customers_count: customers.len(),
            vendors_count: vendors.len(),
            employees_count,
            items_count: items.len(),
            classes_count: classes.len(),
            journal_entries_count: entries.len(),
            invoices_count: invoices.len(),
            bills_count: bills.len(),
            estimates_count,
            purchase_orders_count,
            is_balanced,
            trial_balance_diff_cents,
            errors,
            warnings,
        })
    }

    /// Generates a 7-file QuickBooks Online (QBO) CSV Migration Pack archived in a `.zip` (Base64).
    pub fn export_qbo_migration_pack_zip(&self) -> LedgerResult<String> {
        self.export_qbo_migration_pack_zip_scoped(None, None)
    }

    /// Generates a 7-file QuickBooks Online (QBO) CSV Migration Pack archived in a `.zip` (Base64),
    /// filtering Invoices, Bills, and Journal Entries by optional ISO `date_from`/`date_to` bounds.
    pub fn export_qbo_migration_pack_zip_scoped(
        &self,
        date_from: Option<&str>,
        date_to: Option<&str>,
    ) -> LedgerResult<String> {
        let start_bound = date_from
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let end_bound = date_to
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let in_range = |date: &str| -> bool {
            let d = date.trim();
            if let Some(s) = start_bound {
                if d < s {
                    return false;
                }
            }
            if let Some(e) = end_bound {
                if d > e {
                    return false;
                }
            }
            true
        };

        let accounts = self.list_accounts_with_balances(true, None)?;
        let customers = self.list_customers()?;
        let vendors = self.list_vendors()?;
        let items = self.list_items()?;
        let invoices: Vec<_> = self
            .list_invoices(None, None)?
            .into_iter()
            .filter(|inv| in_range(&inv.invoice_date))
            .collect();
        let bills: Vec<_> = self
            .list_vendor_bills(None, None)?
            .into_iter()
            .filter(|bill| in_range(&bill.bill_date))
            .collect();
        let entries: Vec<_> = self
            .list_journal_entries(None, None)?
            .into_iter()
            .filter(|je| in_range(&je.entry_date))
            .collect();

        let mut acc_id_map: HashMap<String, String> = HashMap::new();
        for a in &accounts {
            acc_id_map.insert(a.account.id.clone(), a.account.name.clone());
        }

        // 1. Chart of Accounts
        let mut coa_csv = String::from("Account #,Account Name,Type,Detail Type,Description,Balance\n");
        for a in &accounts {
            let (qbo_type, detail) = map_subtype_to_qbo_detail_type(a.account.account_subtype);
            coa_csv.push_str(&format!(
                "{},{},{},{},{},{:.2}\n",
                escape_csv(&a.account.code),
                escape_csv(&a.account.name),
                escape_csv(qbo_type),
                escape_csv(detail),
                escape_csv(&a.account.description),
                (a.balance_cents as f64) / 100.0
            ));
        }

        // 2. Customers
        let mut cust_csv =
            String::from("Name,Company,Email,Phone,Billing Street,Terms,Credit Limit\n");
        for c in &customers {
            cust_csv.push_str(&format!(
                "{},{},{},{},{},{},{:.2}\n",
                escape_csv(&c.name),
                escape_csv(&c.company_name),
                escape_csv(&c.email),
                escape_csv(&c.phone),
                escape_csv(&c.billing_address),
                escape_csv(&c.terms),
                (c.credit_limit_cents as f64) / 100.0
            ));
        }

        // 3. Vendors
        let mut vend_csv = String::from("Vendor,Company,Email,Phone,Address,Terms,Tax ID,Track 1099\n");
        for v in &vendors {
            vend_csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}\n",
                escape_csv(&v.name),
                escape_csv(&v.company_name),
                escape_csv(&v.email),
                escape_csv(&v.phone),
                escape_csv(&v.address),
                escape_csv(&v.terms),
                escape_csv(&v.tax_id),
                if v.is_1099_eligible { "Yes" } else { "No" }
            ));
        }

        // 4. Products & Services
        let mut item_csv = String::from(
            "Product/Service Name,Type,Sales Description,Sales Price / Rate,Income Account,Purchase Cost,Expense Account,Inventory Asset Account,Quantity On Hand,Taxable\n",
        );
        for it in &items {
            let qbo_itype = match it.item_type.to_uppercase().as_str() {
                "INVENTORY" => "Inventory",
                "NON_INVENTORY" | "PART" => "Non-inventory",
                _ => "Service",
            };
            let inc_name = it
                .income_account_id
                .as_ref()
                .and_then(|id| acc_id_map.get(id))
                .map(|s| s.as_str())
                .unwrap_or("");
            let exp_name = it
                .expense_account_id
                .as_ref()
                .and_then(|id| acc_id_map.get(id))
                .map(|s| s.as_str())
                .unwrap_or("");
            let asset_name = it
                .asset_account_id
                .as_ref()
                .and_then(|id| acc_id_map.get(id))
                .map(|s| s.as_str())
                .unwrap_or("");
            item_csv.push_str(&format!(
                "{},{},{},{:.2},{},{:.2},{},{},{},{}\n",
                escape_csv(&it.name),
                qbo_itype,
                escape_csv(&it.description),
                (it.sales_price_cents as f64) / 100.0,
                escape_csv(inc_name),
                (it.purchase_cost_cents as f64) / 100.0,
                escape_csv(exp_name),
                escape_csv(asset_name),
                it.quantity_on_hand,
                if it.is_taxable { "Yes" } else { "No" }
            ));
        }

        // 5. Invoices (multi-line QBO CSV template)
        let mut inv_csv = String::from(
            "*InvoiceNo,*Customer,*InvoiceDate,*DueDate,Terms,Memo,*Item(Product/Service),ItemDescription,ItemQuantity,ItemRate,*ItemAmount,TaxRate,BalanceDue\n",
        );
        for inv in &invoices {
            for (idx, line) in inv.lines.iter().enumerate() {
                inv_csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{:.2},{:.2},{:.2},{:.2}%,{:.2}\n",
                    escape_csv(&inv.invoice_number),
                    escape_csv(&inv.customer_name),
                    escape_csv(&iso_to_qb_date(&inv.invoice_date)),
                    escape_csv(&iso_to_qb_date(&inv.due_date)),
                    escape_csv(&inv.terms),
                    if idx == 0 {
                        escape_csv(&inv.memo)
                    } else {
                        String::new()
                    },
                    escape_csv(if line.item_name.is_empty() {
                        "Services"
                    } else {
                        &line.item_name
                    }),
                    escape_csv(&line.description),
                    (line.quantity_hundredths as f64) / 100.0,
                    (line.unit_price_cents as f64) / 100.0,
                    (line.amount_cents as f64) / 100.0,
                    (inv.tax_rate_bps as f64) / 100.0,
                    if idx == 0 {
                        (inv.balance_due_cents as f64) / 100.0
                    } else {
                        0.0
                    }
                ));
            }
        }

        // 6. Bills
        let mut bill_csv = String::from(
            "*BillNo,*Supplier,*BillDate,*DueDate,Terms,Memo,*Category,*Amount,Description,BalanceDue\n",
        );
        for bill in &bills {
            for (idx, line) in bill.lines.iter().enumerate() {
                let exp_name = acc_id_map
                    .get(&line.expense_account_id)
                    .map(|s| s.as_str())
                    .unwrap_or("Uncategorized Expense");
                bill_csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{:.2},{},{:.2}\n",
                    escape_csv(&bill.bill_number),
                    escape_csv(&bill.vendor_name),
                    escape_csv(&iso_to_qb_date(&bill.bill_date)),
                    escape_csv(&iso_to_qb_date(&bill.due_date)),
                    escape_csv(&bill.terms),
                    if idx == 0 {
                        escape_csv(&bill.memo)
                    } else {
                        String::new()
                    },
                    escape_csv(exp_name),
                    (line.amount_cents as f64) / 100.0,
                    escape_csv(&line.description),
                    if idx == 0 {
                        (bill.balance_due_cents as f64) / 100.0
                    } else {
                        0.0
                    }
                ));
            }
        }

        // 7. Journal Entries (full balanced double-entry detail)
        let source_names = self.build_source_entity_name_map();
        let mut je_csv = String::from(
            "*JournalNo,*JournalDate,Memo,*AccountName,Debits,Credits,Description,Name,SourceType\n",
        );
        for je in entries.into_iter().rev() {
            let entity = je
                .source_id
                .as_ref()
                .and_then(|s| source_names.get(s))
                .map(|s| s.as_str())
                .unwrap_or("");
            for line in &je.lines {
                je_csv.push_str(&format!(
                    "{},{},{},{},{:.2},{:.2},{},{},{}\n",
                    escape_csv(&je.entry_number),
                    escape_csv(&iso_to_qb_date(&je.entry_date)),
                    escape_csv(&je.memo),
                    escape_csv(&line.account_name),
                    (line.debit_cents as f64) / 100.0,
                    (line.credit_cents as f64) / 100.0,
                    escape_csv(&line.description),
                    escape_csv(entity),
                    escape_csv(&je.source_type),
                ));
            }
        }

        let readme = "QuickBooks Online (QBO) CSV Migration Pack\n\
            ==========================================\n\
            Import these files into QuickBooks Online (Settings -> Import data) in numbered order:\n\
            1. 01_Chart_of_Accounts.csv\n\
            2. 02_Customers.csv\n\
            3. 03_Vendors.csv\n\
            4. 04_Products_and_Services.csv\n\
            5. 05_Invoices.csv (or import 07_Journal_Entries.csv for full historical general ledger)\n\
            6. 06_Bills.csv\n\
            7. 07_Journal_Entries.csv\n";

        let zip_bytes = build_zip_archive(&[
            ("01_Chart_of_Accounts.csv", coa_csv.as_bytes()),
            ("02_Customers.csv", cust_csv.as_bytes()),
            ("03_Vendors.csv", vend_csv.as_bytes()),
            ("04_Products_and_Services.csv", item_csv.as_bytes()),
            ("05_Invoices.csv", inv_csv.as_bytes()),
            ("06_Bills.csv", bill_csv.as_bytes()),
            ("07_Journal_Entries.csv", je_csv.as_bytes()),
            ("README_QBO_IMPORT_ORDER.txt", readme.as_bytes()),
        ]);

        Ok(BASE64.encode(zip_bytes))
    }

    /// Exports the full company ledger in Intuit qbXML 13.0 format (`QBXMLMsgsRq`) for QuickBooks Desktop SDK / Web Connector tools.
    pub fn export_company_to_qbxml(&self) -> LedgerResult<String> {
        let accounts = self.list_accounts_with_balances(true, None)?;
        let classes = self.list_classes()?;
        let customers = self.list_customers()?;
        let vendors = self.list_vendors()?;
        let items = self.list_items()?;
        let entries = self.list_journal_entries(None, None)?;
        let source_names = self.build_source_entity_name_map();

        let mut acc_id_map = HashMap::new();
        for a in &accounts {
            acc_id_map.insert(a.account.id.clone(), a.account.name.clone());
        }

        let mut xml = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
            <?qbxml version=\"13.0\"?>\n\
            <QBXML>\n\
              <QBXMLMsgsRq onError=\"continueOnError\">\n",
        );

        let mut req_id = 1usize;
        for a in &accounts {
            let qbxml_type = match a.account.account_subtype {
                AccountSubtype::Bank => "Bank",
                AccountSubtype::AccountsReceivable => "AccountsReceivable",
                AccountSubtype::OtherCurrentAsset | AccountSubtype::Inventory => "OtherCurrentAsset",
                AccountSubtype::FixedAsset => "FixedAsset",
                AccountSubtype::OtherAsset => "OtherAsset",
                AccountSubtype::AccountsPayable => "AccountsPayable",
                AccountSubtype::CreditCard => "CreditCard",
                AccountSubtype::OtherCurrentLiability => "OtherCurrentLiability",
                AccountSubtype::LongTermLiability => "LongTermLiability",
                AccountSubtype::OwnersEquity
                | AccountSubtype::RetainedEarnings
                | AccountSubtype::OpeningBalanceEquity => "Equity",
                AccountSubtype::Income => "Income",
                AccountSubtype::OtherIncome => "OtherIncome",
                AccountSubtype::CostOfGoodsSold => "CostOfGoodsSold",
                AccountSubtype::Expense => "Expense",
                AccountSubtype::OtherExpense => "OtherExpense",
            };
            xml.push_str(&format!(
                "    <AccountAddRq requestID=\"{}\">\n      <AccountAdd>\n        <Name>{}</Name>\n        <AccountType>{}</AccountType>\n        <AccountNumber>{}</AccountNumber>\n        <Desc>{}</Desc>\n      </AccountAdd>\n    </AccountAddRq>\n",
                req_id,
                escape_xml(&a.account.name),
                qbxml_type,
                escape_xml(&a.account.code),
                escape_xml(&a.account.description)
            ));
            req_id += 1;
        }

        for cl in &classes {
            xml.push_str(&format!(
                "    <ClassAddRq requestID=\"{}\">\n      <ClassAdd>\n        <Name>{}</Name>\n      </ClassAdd>\n    </ClassAddRq>\n",
                req_id,
                escape_xml(&cl.name)
            ));
            req_id += 1;
        }

        for c in &customers {
            xml.push_str(&format!(
                "    <CustomerAddRq requestID=\"{}\">\n      <CustomerAdd>\n        <Name>{}</Name>\n        <CompanyName>{}</CompanyName>\n        <Phone>{}</Phone>\n        <Email>{}</Email>\n        <BillAddress><Addr1>{}</Addr1></BillAddress>\n      </CustomerAdd>\n    </CustomerAddRq>\n",
                req_id,
                escape_xml(&c.name),
                escape_xml(&c.company_name),
                escape_xml(&c.phone),
                escape_xml(&c.email),
                escape_xml(&c.billing_address)
            ));
            req_id += 1;
        }

        for v in &vendors {
            xml.push_str(&format!(
                "    <VendorAddRq requestID=\"{}\">\n      <VendorAdd>\n        <Name>{}</Name>\n        <CompanyName>{}</CompanyName>\n        <Phone>{}</Phone>\n        <Email>{}</Email>\n        <VendorTaxIdent>{}</VendorTaxIdent>\n        <IsVendorEligibleFor1099>{}</IsVendorEligibleFor1099>\n        <VendorAddress><Addr1>{}</Addr1></VendorAddress>\n      </VendorAdd>\n    </VendorAddRq>\n",
                req_id,
                escape_xml(&v.name),
                escape_xml(&v.company_name),
                escape_xml(&v.phone),
                escape_xml(&v.email),
                escape_xml(&v.tax_id),
                if v.is_1099_eligible { "true" } else { "false" },
                escape_xml(&v.address)
            ));
            req_id += 1;
        }

        for it in &items {
            let inc = it
                .income_account_id
                .as_ref()
                .and_then(|id| acc_id_map.get(id))
                .map(|s| s.as_str())
                .unwrap_or("Sales");
            if it.item_type.eq_ignore_ascii_case("INVENTORY") {
                let cogs = it
                    .expense_account_id
                    .as_ref()
                    .and_then(|id| acc_id_map.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("Cost of Goods Sold");
                let asset = it
                    .asset_account_id
                    .as_ref()
                    .and_then(|id| acc_id_map.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("Inventory Asset");
                xml.push_str(&format!(
                    "    <ItemInventoryAddRq requestID=\"{}\">\n      <ItemInventoryAdd>\n        <Name>{}</Name>\n        <SalesDesc>{}</SalesDesc>\n        <SalesPrice>{:.2}</SalesPrice>\n        <IncomeAccountRef><FullName>{}</FullName></IncomeAccountRef>\n        <PurchaseCost>{:.2}</PurchaseCost>\n        <COGSAccountRef><FullName>{}</FullName></COGSAccountRef>\n        <AssetAccountRef><FullName>{}</FullName></AssetAccountRef>\n      </ItemInventoryAdd>\n    </ItemInventoryAddRq>\n",
                    req_id,
                    escape_xml(&it.name),
                    escape_xml(&it.description),
                    (it.sales_price_cents as f64) / 100.0,
                    escape_xml(inc),
                    (it.purchase_cost_cents as f64) / 100.0,
                    escape_xml(cogs),
                    escape_xml(asset)
                ));
            } else {
                xml.push_str(&format!(
                    "    <ItemServiceAddRq requestID=\"{}\">\n      <ItemServiceAdd>\n        <Name>{}</Name>\n        <SalesOrPurchase>\n          <Desc>{}</Desc>\n          <Price>{:.2}</Price>\n          <AccountRef><FullName>{}</FullName></AccountRef>\n        </SalesOrPurchase>\n      </ItemServiceAdd>\n    </ItemServiceAddRq>\n",
                    req_id,
                    escape_xml(&it.name),
                    escape_xml(&it.description),
                    (it.sales_price_cents as f64) / 100.0,
                    escape_xml(inc)
                ));
            }
            req_id += 1;
        }

        for je in entries.into_iter().rev() {
            if je.lines.len() < 2 {
                continue;
            }
            let entity = je
                .source_id
                .as_ref()
                .and_then(|s| source_names.get(s))
                .cloned()
                .unwrap_or_default();
            xml.push_str(&format!(
                "    <JournalEntryAddRq requestID=\"{}\">\n      <JournalEntryAdd>\n        <TxnDate>{}</TxnDate>\n        <RefNumber>{}</RefNumber>\n        <Memo>{}</Memo>\n",
                req_id,
                escape_xml(&je.entry_date),
                escape_xml(&je.entry_number),
                escape_xml(&je.memo)
            ));
            for line in &je.lines {
                let (tag, amt) = if line.debit_cents > 0 {
                    ("JournalDebitLine", line.debit_cents)
                } else {
                    ("JournalCreditLine", line.credit_cents)
                };
                xml.push_str(&format!(
                    "        <{}>\n          <AccountRef><FullName>{}</FullName></AccountRef>\n          <Amount>{:.2}</Amount>\n          <Memo>{}</Memo>\n",
                    tag,
                    escape_xml(&line.account_name),
                    (amt as f64) / 100.0,
                    escape_xml(&line.description)
                ));
                if !entity.is_empty() {
                    xml.push_str(&format!(
                        "          <EntityRef><FullName>{}</FullName></EntityRef>\n",
                        escape_xml(&entity)
                    ));
                }
                xml.push_str(&format!("        </{}>\n", tag));
            }
            xml.push_str("      </JournalEntryAdd>\n    </JournalEntryAddRq>\n");
            req_id += 1;
        }

        xml.push_str("  </QBXMLMsgsRq>\n</QBXML>\n");
        Ok(xml)
    }

    /// Exports any Bank or Credit Card register into a standard Intuit Web Connect `.QBO` (OFX 1.x) file.
    pub fn export_account_to_qbo(&self, account_id: &str) -> LedgerResult<String> {
        let reg = self.get_account_register(account_id, None, None)?;
        let acct = &reg.account.account;
        let is_cc = acct.account_subtype == AccountSubtype::CreditCard;
        let dt_server = Utc::now().format("%Y%m%d%H%M%S").to_string();

        let mut ofx = format!(
            "OFXHEADER:100\nDATA:OFXSGML\nVERSION:102\nSECURITY:NONE\nENCODING:UTF-8\nCHARSET:NONE\nCOMPRESSION:NONE\nOLDFILEUID:NONE\nNEWFILEUID:NONE\n\n<OFX>\n<SIGNONMSGSRSV1>\n<SONRS>\n<STATUS>\n<CODE>0\n<SEVERITY>INFO\n</STATUS>\n<DTSERVER>{dt_server}\n<LANGUAGE>ENG\n<INTU.BID>3000\n</SONRS>\n</SIGNONMSGSRSV1>\n"
        );

        let acct_id_clean = acct.code.replace(|c: char| !c.is_ascii_alphanumeric(), "");
        let acct_num = if acct_id_clean.is_empty() {
            "1000"
        } else {
            acct_id_clean.as_str()
        };

        let dt_start = reg
            .rows
            .first()
            .map(|r| r.entry_date.replace('-', ""))
            .unwrap_or_else(|| dt_server[..8].to_string());
        let dt_end = reg
            .rows
            .last()
            .map(|r| r.entry_date.replace('-', ""))
            .unwrap_or_else(|| dt_server[..8].to_string());

        if is_cc {
            ofx.push_str(&format!(
                "<CREDITCARDMSGSRSV1>\n<CCSTMTTRNRS>\n<TRNUID>1001\n<STATUS><CODE>0<SEVERITY>INFO</STATUS>\n<CCSTMTRS>\n<CURDEF>USD\n<CCACCTFROM>\n<ACCTID>{acct_num}\n</CCACCTFROM>\n<BANKTRANLIST>\n<DTSTART>{dt_start}\n<DTEND>{dt_end}\n"
            ));
        } else {
            ofx.push_str(&format!(
                "<BANKMSGSRSV1>\n<STMTTRNRS>\n<TRNUID>1001\n<STATUS><CODE>0<SEVERITY>INFO</STATUS>\n<STMTRS>\n<CURDEF>USD\n<BANKACCTFROM>\n<BANKID>021000021\n<ACCTID>{acct_num}\n<ACCTTYPE>CHECKING\n</BANKACCTFROM>\n<BANKTRANLIST>\n<DTSTART>{dt_start}\n<DTEND>{dt_end}\n"
            ));
        }

        for (i, row) in reg.rows.iter().enumerate() {
            // Normal asset bank: debit = deposit (+), credit = withdrawal (-)
            // Credit card liability: debit = payment (+), credit = charge (-) -> same cash direction
            let signed_cents = row.debit_cents - row.credit_cents;
            let trn_type = if signed_cents >= 0 {
                "CREDIT"
            } else {
                "DEBIT"
            };
            let dt_posted = row.entry_date.replace('-', "");
            let fit_id = format!("{}-{}", dt_posted, i + 1);
            let name = sanitize_iif_field(if row.memo.is_empty() {
                &row.split_account_summary
            } else {
                &row.memo
            });
            let memo = sanitize_iif_field(&row.line_description);

            ofx.push_str(&format!(
                "<STMTTRN>\n<TRNTYPE>{}\n<DTPOSTED>{}\n<TRNAMT>{:.2}\n<FITID>{}\n<CHECKNUM>{}\n<NAME>{}\n<MEMO>{}\n</STMTTRN>\n",
                trn_type,
                dt_posted,
                (signed_cents as f64) / 100.0,
                fit_id,
                sanitize_iif_field(&row.entry_number),
                &name.chars().take(32).collect::<String>(),
                &memo.chars().take(64).collect::<String>()
            ));
        }

        let end_bal = (reg.ending_balance_cents as f64) / 100.0;
        if is_cc {
            ofx.push_str(&format!(
                "</BANKTRANLIST>\n<LEDGERBAL>\n<BALAMT>{end_bal:.2}\n<DTASOF>{dt_server}\n</LEDGERBAL>\n</CCSTMTRS>\n</CCSTMTTRNRS>\n</CREDITCARDMSGSRSV1>\n</OFX>\n"
            ));
        } else {
            ofx.push_str(&format!(
                "</BANKTRANLIST>\n<LEDGERBAL>\n<BALAMT>{end_bal:.2}\n<DTASOF>{dt_server}\n</LEDGERBAL>\n</STMTRS>\n</STMTTRNRS>\n</BANKMSGSRSV1>\n</OFX>\n"
            ));
        }

        Ok(ofx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::ChartTemplate;

    #[test]
    fn test_full_quickbooks_export_suite_validation_qbo_zip_qbxml_and_ofx() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "QB Export Co".to_string(),
                legal_name: "QB Export Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        let validation = storage.validate_qb_export().unwrap();
        assert!(validation.is_balanced);
        assert_eq!(validation.trial_balance_diff_cents, 0);
        assert!(validation.accounts_count > 10);
        assert!(validation.errors.is_empty());

        let iif = storage.export_company_to_iif().unwrap();
        assert!(iif.contains("!ACCNT\tNAME\tACCNTTYPE"));
        assert!(iif.contains("!CLASS\tNAME"));
        assert!(iif.contains("!TERMS\tNAME\tDUEDAYS"));
        assert!(iif.contains("!TRNS\tTRNSTYPE\tDATE\tACCNT\tNAME\tCLASS\tAMOUNT\tDOCNUM\tMEMO\tCLEAR"));
        assert!(!iif.contains("\t2026-11-")); // dates converted to MM/DD/YYYY

        // Round-trip re-import parse still works!
        let reimport = storage.preview_qb_import("roundtrip.iif", &iif).unwrap();
        assert!(reimport.is_balanced);
        assert!(!reimport.transactions.is_empty());

        // QBO Migration Pack ZIP
        let zip_b64 = storage.export_qbo_migration_pack_zip().unwrap();
        let zip_bytes = BASE64.decode(zip_b64).unwrap();
        assert_eq!(&zip_bytes[0..4], &[0x50, 0x4B, 0x03, 0x04]);

        // QBXML
        let qbxml = storage.export_company_to_qbxml().unwrap();
        assert!(qbxml.contains("<?qbxml version=\"13.0\"?>"));
        assert!(qbxml.contains("<AccountAddRq"));
        assert!(qbxml.contains("<JournalEntryAddRq"));

        // Bank .QBO export
        let bank_id = storage
            .list_accounts_with_balances(false, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.code == "1000")
            .unwrap()
            .account
            .id;
        let qbo = storage.export_account_to_qbo(&bank_id).unwrap();
        assert!(qbo.contains("<OFX>"));
        assert!(qbo.contains("<STMTTRN>"));
    }
}
