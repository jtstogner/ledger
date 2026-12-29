use crate::qb_export::{
    iso_to_qb_date, map_source_type_to_qb_trnstype, map_subtype_to_qb_accnttype, sanitize_iif_field,
};
use crate::{
    LedgerStorage, QbImportPreview, StagedQbAccount, StagedQbEntity, StagedQbLine,
    StagedQbTransaction,
};
use chrono::{NaiveDate, Utc};
use ledger_core::{
    AccountSubtype, AccountType, AccountWithBalance, EntryStatus, JournalEntry, LedgerError,
    LedgerResult, Money,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QbExportScope {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub adjusting_only: bool,
    pub enforce_qb_name_limits: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QbDuplicateMatch {
    pub staged_index: usize,
    pub doc_number: String,
    pub entry_date: String,
    pub amount_cents: i64,
    pub existing_entry_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QbDuplicateReport {
    pub total_staged: usize,
    pub duplicate_count: usize,
    pub matches: Vec<QbDuplicateMatch>,
}

#[derive(Debug, Clone)]
struct LinkedTxnRef {
    txn_id: String,
    txn_type: &'static str,
    txn_date: String,
    ref_number: String,
    amount_cents: i64,
}

/// Resolves `parent_id` chains into QuickBooks `Parent:SubAccount` colon-delimited paths,
/// guarding against cycles and missing parent references.
pub fn build_account_full_name_map(accounts: &[AccountWithBalance]) -> HashMap<String, String> {
    let by_id: HashMap<&str, (&str, Option<&str>)> = accounts
        .iter()
        .map(|a| {
            (
                a.account.id.as_str(),
                (a.account.name.as_str(), a.account.parent_id.as_deref()),
            )
        })
        .collect();

    let mut out = HashMap::with_capacity(accounts.len());
    for acc in accounts {
        let mut segments: Vec<&str> = Vec::new();
        let mut visited: HashSet<&str> = HashSet::new();
        let mut current = Some(acc.account.id.as_str());

        while let Some(cur_id) = current {
            if !visited.insert(cur_id) {
                break; // Cycle guard
            }
            if let Some(&(name, parent_id)) = by_id.get(cur_id) {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    segments.push(trimmed);
                }
                current = parent_id;
            } else {
                break;
            }
        }

        segments.reverse();
        let full_name = if segments.is_empty() {
            acc.account.name.trim().to_string()
        } else {
            segments.join(":")
        };
        out.insert(acc.account.id.clone(), full_name);
    }

    out
}

/// Strips QuickBooks Desktop forbidden characters (`:`, `"`, `\t`, `\r`, `\n`) and truncates
/// to `max_len` Unicode characters when `max_len > 0` (e.g. 31 chars for QB Desktop).
pub fn sanitize_qb_desktop_name(name: &str, max_len: usize) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !matches!(c, ':' | '"' | '\t' | '\r' | '\n'))
        .collect();
    let trimmed = cleaned.trim();
    if max_len > 0 {
        trimmed.chars().take(max_len).collect::<String>().trim().to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_qb_path(full_name: &str, enforce_limits: bool) -> String {
    if !enforce_limits {
        return full_name.trim().to_string();
    }
    full_name
        .split(':')
        .map(|seg| sanitize_qb_desktop_name(seg, 31))
        .filter(|seg| !seg.is_empty())
        .collect::<Vec<_>>()
        .join(":")
}

fn format_qb_leaf(name: &str, enforce_limits: bool) -> String {
    if enforce_limits {
        sanitize_qb_desktop_name(name, 31)
    } else {
        name.trim().to_string()
    }
}

fn account_depth(acc_id: &str, parent_map: &HashMap<&str, Option<&str>>) -> usize {
    let mut depth = 0usize;
    let mut visited = HashSet::new();
    let mut cur = parent_map.get(acc_id).copied().flatten();
    while let Some(pid) = cur {
        if !visited.insert(pid) {
            break;
        }
        depth += 1;
        cur = parent_map.get(pid).copied().flatten();
    }
    depth
}

fn is_adjusting_entry(je: &JournalEntry) -> bool {
    let src = je.source_type.trim().to_uppercase();
    if matches!(
        src.as_str(),
        "ADJUSTMENT"
            | "ADJUSTING"
            | "ADJUSTING_ENTRY"
            | "ADJUSTING_JOURNAL"
            | "AJE"
            | "YEAR_END_CLOSE"
            | "CLOSING"
    ) || src.contains("ADJUST")
    {
        return true;
    }
    let num = je.entry_number.trim().to_uppercase();
    if num.starts_with("AJE") || num.starts_with("ADJ-") || num.starts_with("ADJ_") {
        return true;
    }
    let memo = je.memo.trim().to_uppercase();
    memo.contains("[ADJ]") || memo.contains("ADJUSTING ENTRY")
}

fn entry_matches_scope(je: &JournalEntry, scope: Option<&QbExportScope>) -> bool {
    if je.status == EntryStatus::Voided {
        return false;
    }
    let Some(s) = scope else {
        return true;
    };
    if let Some(ref from) = s.date_from {
        let f = from.trim();
        if !f.is_empty() && je.entry_date.as_str() < f {
            return false;
        }
    }
    if let Some(ref to) = s.date_to {
        let t = to.trim();
        if !t.is_empty() && je.entry_date.as_str() > t {
            return false;
        }
    }
    if s.adjusting_only && !is_adjusting_entry(je) {
        return false;
    }
    true
}

fn date_matches_scope(date: &str, scope: Option<&QbExportScope>) -> bool {
    let Some(s) = scope else {
        return true;
    };
    if let Some(ref from) = s.date_from {
        let f = from.trim();
        if !f.is_empty() && date < f {
            return false;
        }
    }
    if let Some(ref to) = s.date_to {
        let t = to.trim();
        if !t.is_empty() && date > t {
            return false;
        }
    }
    true
}

fn escape_xml(val: &str) -> String {
    val.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn unescape_xml(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    let mut rest = val;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let entity = &after[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                s if s.starts_with("#x") || s.starts_with("#X") => {
                    u32::from_str_radix(&s[2..], 16).ok().and_then(char::from_u32)
                }
                s if s.starts_with('#') => s[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn strip_xml_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 4..].find("-->") {
            rest = &rest[start + 4 + end + 3..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

/// Finds all inner slices for matching `<tag ...>...</tag>` elements (handles attributes & nesting).
fn extract_xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut blocks = Vec::new();
    let open_prefix = format!("<{}", tag);
    let close_tag = format!("</{}>", tag);
    let mut cursor = 0usize;

    while cursor < xml.len() {
        let Some(rel_start) = xml[cursor..].find(&open_prefix) else {
            break;
        };
        let start = cursor + rel_start;
        let after_name = start + open_prefix.len();
        let next_byte = xml.as_bytes().get(after_name).copied();
        let valid_boundary = matches!(
            next_byte,
            Some(b'>') | Some(b'/') | Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n')
        );
        if !valid_boundary {
            cursor = after_name;
            continue;
        }

        let Some(rel_gt) = xml[after_name..].find('>') else {
            break;
        };
        let open_end = after_name + rel_gt + 1;
        let is_self_closing = xml[after_name..after_name + rel_gt].trim_end().ends_with('/');
        if is_self_closing {
            cursor = open_end;
            continue;
        }

        // Walk forward tracking nested occurrences of the same tag name.
        let mut depth = 1usize;
        let mut scan = open_end;
        let mut found_close = None;

        while scan < xml.len() {
            let next_open = xml[scan..].find(&open_prefix).map(|p| scan + p);
            let next_close = xml[scan..].find(&close_tag).map(|p| scan + p);

            match (next_open, next_close) {
                (_, None) => break,
                (Some(op), Some(cl)) if op < cl => {
                    let op_after = op + open_prefix.len();
                    let op_boundary = matches!(
                        xml.as_bytes().get(op_after).copied(),
                        Some(b'>') | Some(b'/') | Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n')
                    );
                    if op_boundary {
                        if let Some(rel_ogt) = xml[op_after..].find('>') {
                            let is_sc =
                                xml[op_after..op_after + rel_ogt].trim_end().ends_with('/');
                            if !is_sc {
                                depth += 1;
                            }
                            scan = op_after + rel_ogt + 1;
                            continue;
                        }
                    }
                    scan = op_after;
                }
                (_, Some(cl)) => {
                    depth -= 1;
                    if depth == 0 {
                        found_close = Some((cl, cl + close_tag.len()));
                        break;
                    }
                    scan = cl + close_tag.len();
                }
            }
        }

        if let Some((close_start, close_end)) = found_close {
            blocks.push(&xml[open_end..close_start]);
            cursor = close_end;
        } else {
            break;
        }
    }

    blocks
}

/// Extracts the unescaped text of the first `<tag>...</tag>` child element.
fn extract_xml_text(xml: &str, tag: &str) -> String {
    extract_xml_blocks(xml, tag)
        .into_iter()
        .next()
        .map(|s| unescape_xml(s.trim()))
        .unwrap_or_default()
}

/// Extracts `<container><FullName>...</FullName></container>` or falls back to `<container><Name>...</Name></container>`.
fn extract_xml_ref_fullname(xml: &str, container_tag: &str) -> String {
    for inner in extract_xml_blocks(xml, container_tag) {
        let full = extract_xml_text(inner, "FullName");
        if !full.is_empty() {
            return full;
        }
        let name = extract_xml_text(inner, "Name");
        if !name.is_empty() {
            return name;
        }
    }
    String::new()
}

fn parse_xml_date(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return "2026-10-01".to_string();
    }
    if s.len() >= 10 && NaiveDate::parse_from_str(&s[..10], "%Y-%m-%d").is_ok() {
        return s[..10].to_string();
    }
    for fmt in ["%m/%d/%Y", "%m/%d/%y", "%m-%d-%Y", "%Y%m%d"] {
        if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
            return d.format("%Y-%m-%d").to_string();
        }
    }
    "2026-10-01".to_string()
}

fn map_qbxml_account_type(raw: &str) -> AccountSubtype {
    match raw.trim().to_uppercase().as_str() {
        "BANK" => AccountSubtype::Bank,
        "ACCOUNTSRECEIVABLE" | "AR" => AccountSubtype::AccountsReceivable,
        "OTHERCURRENTASSET" | "OCASSET" => AccountSubtype::OtherCurrentAsset,
        "INVENTORY" | "INV" => AccountSubtype::Inventory,
        "FIXEDASSET" | "FIXASSET" => AccountSubtype::FixedAsset,
        "OTHERASSET" | "OASSET" => AccountSubtype::OtherAsset,
        "ACCOUNTSPAYABLE" | "AP" => AccountSubtype::AccountsPayable,
        "CREDITCARD" | "CCARD" => AccountSubtype::CreditCard,
        "OTHERCURRENTLIABILITY" | "OCLIAB" => AccountSubtype::OtherCurrentLiability,
        "LONGTERMLIABILITY" | "LTLIAB" => AccountSubtype::LongTermLiability,
        "EQUITY" => AccountSubtype::OwnersEquity,
        "INCOME" | "INC" => AccountSubtype::Income,
        "OTHERINCOME" | "EXINC" => AccountSubtype::OtherIncome,
        "COSTOFGOODSSOLD" | "COGS" => AccountSubtype::CostOfGoodsSold,
        "EXPENSE" | "EXP" => AccountSubtype::Expense,
        "OTHEREXPENSE" | "EXEXP" => AccountSubtype::OtherExpense,
        _ => AccountSubtype::Expense,
    }
}

fn infer_qbxml_subtype(name: &str) -> AccountSubtype {
    let lower = name.to_lowercase();
    if lower.contains("checking") || lower.contains("savings") || lower.contains("bank") || lower.contains("cash") {
        AccountSubtype::Bank
    } else if lower.contains("receivable") {
        AccountSubtype::AccountsReceivable
    } else if lower.contains("undeposited") || lower.contains("prepaid") {
        AccountSubtype::OtherCurrentAsset
    } else if lower.contains("inventory") {
        AccountSubtype::Inventory
    } else if lower.contains("equipment") || lower.contains("depreciation") || lower.contains("furniture") || lower.contains("vehicle") {
        AccountSubtype::FixedAsset
    } else if lower.contains("payable") {
        AccountSubtype::AccountsPayable
    } else if lower.contains("credit card") || lower.contains("visa") || lower.contains("amex") || lower.contains("mastercard") {
        AccountSubtype::CreditCard
    } else if lower.contains("tax payable") || lower.contains("payroll liab") || lower.contains("unearned") {
        AccountSubtype::OtherCurrentLiability
    } else if lower.contains("loan") || lower.contains("note payable") || lower.contains("mortgage") {
        AccountSubtype::LongTermLiability
    } else if lower.contains("retained earnings") {
        AccountSubtype::RetainedEarnings
    } else if lower.contains("opening balance") {
        AccountSubtype::OpeningBalanceEquity
    } else if lower.contains("equity") || lower.contains("capital") || lower.contains("draw") {
        AccountSubtype::OwnersEquity
    } else if lower.contains("revenue") || lower.contains("sales") || lower.contains("income") || lower.contains("consulting") {
        AccountSubtype::Income
    } else if lower.contains("cogs") || lower.contains("cost of goods") {
        AccountSubtype::CostOfGoodsSold
    } else {
        AccountSubtype::Expense
    }
}

fn map_subtype_to_qbxml_type(subtype: AccountSubtype) -> &'static str {
    match subtype {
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
    }
}

struct RoundtripCodeGen {
    used: HashSet<String>,
    next_by_base: HashMap<u32, u32>,
}

impl RoundtripCodeGen {
    fn new(used: HashSet<String>) -> Self {
        let mut next_by_base = HashMap::new();
        for base in [1000, 2000, 3000, 4000, 5000, 6000] {
            next_by_base.insert(base, base + 10);
        }
        Self { used, next_by_base }
    }

    fn assign(&mut self, explicit: Option<&str>, subtype: AccountSubtype) -> String {
        if let Some(c) = explicit {
            let trimmed = c.trim();
            if !trimmed.is_empty() && self.used.insert(trimmed.to_string()) {
                return trimmed.to_string();
            }
        }
        let base = match subtype {
            AccountSubtype::CostOfGoodsSold => 5000,
            _ => match subtype.account_type() {
                AccountType::Asset => 1000,
                AccountType::Liability => 2000,
                AccountType::Equity => 3000,
                AccountType::Revenue => 4000,
                AccountType::Expense => 6000,
            },
        };
        let counter = self.next_by_base.entry(base).or_insert(base + 10);
        loop {
            let cand = counter.to_string();
            *counter += 10;
            if self.used.insert(cand.clone()) {
                return cand;
            }
        }
    }
}

fn normalize_doc_number(raw: &str) -> String {
    let lower = raw.trim().to_lowercase();
    for prefix in ["qb-", "qbo-", "xml-"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    lower
}

fn extract_fitid_token(text: &str) -> Option<String> {
    let upper = text.to_uppercase();
    for marker in ["FITID:", "FITID=", "FITID "] {
        if let Some(idx) = upper.find(marker) {
            let after = &text[idx + marker.len()..];
            let token: String = after
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect();
            if !token.is_empty() {
                return Some(token.to_lowercase());
            }
        }
    }
    None
}

impl LedgerStorage {
    fn build_linked_txn_map(&self) -> HashMap<String, Vec<LinkedTxnRef>> {
        let mut map: HashMap<String, Vec<LinkedTxnRef>> = HashMap::new();

        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT cp.journal_entry_id, pa.invoice_id, pa.invoice_number, COALESCE(i.invoice_date, ''), pa.amount_cents
             FROM payment_allocations pa
             JOIN customer_payments cp ON cp.id = pa.payment_id
             LEFT JOIN invoices i ON i.id = pa.invoice_id",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            }) {
                for (je_id, inv_id, inv_num, inv_date, amt) in rows.flatten() {
                    map.entry(je_id).or_default().push(LinkedTxnRef {
                        txn_id: inv_id,
                        txn_type: "Invoice",
                        txn_date: inv_date,
                        ref_number: inv_num,
                        amount_cents: amt,
                    });
                }
            }
        }

        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT vbp.journal_entry_id, bpa.bill_id, bpa.bill_number, COALESCE(b.bill_date, ''), bpa.applied_cents
             FROM bill_payment_allocations bpa
             JOIN vendor_bill_payments vbp ON vbp.id = bpa.bill_payment_id
             LEFT JOIN vendor_bills b ON b.id = bpa.bill_id",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            }) {
                for (je_id, bill_id, bill_num, bill_date, amt) in rows.flatten() {
                    map.entry(je_id).or_default().push(LinkedTxnRef {
                        txn_id: bill_id,
                        txn_type: "Bill",
                        txn_date: bill_date,
                        ref_number: bill_num,
                        amount_cents: amt,
                    });
                }
            }
        }

        map
    }

    /// Exports journal entries in QuickBooks Accountant `.QBJ` JSON format containing `Header`,
    /// `JournalEntries` (with `IsAdjustment` and `Parent:SubAccount` names), and `entries`
    /// matching the exact schema parsed by `qbx.rs::parse_qbj_preview`.
    pub fn export_company_to_qbj(&self, scope: Option<QbExportScope>) -> LedgerResult<String> {
        #[derive(Serialize)]
        #[serde(rename_all = "PascalCase")]
        struct QbjHeader {
            format: String,
            version: String,
            company_name: String,
            currency_code: String,
            exported_at: String,
            date_from: Option<String>,
            date_to: Option<String>,
            adjusting_only: bool,
            enforce_qb_name_limits: bool,
            entry_count: usize,
            total_debit_cents: i64,
            total_credit_cents: i64,
        }

        #[derive(Serialize)]
        #[serde(rename_all = "PascalCase")]
        struct QbjAccountantLine {
            line_type: &'static str,
            account_code: String,
            account_name: String,
            description: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            entity_name: Option<String>,
            debit_cents: i64,
            credit_cents: i64,
            amount_cents: i64,
        }

        #[derive(Serialize)]
        #[serde(rename_all = "PascalCase")]
        struct QbjAccountantEntry {
            entry_number: String,
            txn_date: String,
            memo: String,
            is_adjustment: bool,
            source_type: String,
            lines: Vec<QbjAccountantLine>,
        }

        #[derive(Serialize)]
        struct QbjCompatLine {
            account_name: String,
            account_code: String,
            description: String,
            debit_cents: i64,
            credit_cents: i64,
        }

        #[derive(Serialize)]
        struct QbjCompatEntry {
            entry_number: String,
            entry_date: String,
            memo: String,
            is_adjustment: bool,
            lines: Vec<QbjCompatLine>,
        }

        #[derive(Serialize)]
        struct QbjDocument {
            #[serde(rename = "Header")]
            header: QbjHeader,
            #[serde(rename = "JournalEntries")]
            journal_entries: Vec<QbjAccountantEntry>,
            entries: Vec<QbjCompatEntry>,
        }

        let enforce_limits = scope
            .as_ref()
            .map(|s| s.enforce_qb_name_limits)
            .unwrap_or(false);
        let accounts = self.list_accounts_with_balances(true, None)?;
        let full_names = build_account_full_name_map(&accounts);
        let source_names = self.build_source_entity_name_map();
        let meta = self.get_company_metadata()?;
        let entries_raw = self.list_journal_entries(None, None)?;

        let mut total_dr = 0i64;
        let mut total_cr = 0i64;
        let mut qb_entries = Vec::new();
        let mut compat_entries = Vec::new();

        for je in entries_raw.into_iter().rev() {
            if je.lines.len() < 2 || !entry_matches_scope(&je, scope.as_ref()) {
                continue;
            }
            let is_adj = is_adjusting_entry(&je);
            let entity = je
                .source_id
                .as_ref()
                .and_then(|sid| source_names.get(sid))
                .cloned()
                .filter(|s| !s.is_empty());

            let mut qb_lines = Vec::with_capacity(je.lines.len());
            let mut compat_lines = Vec::with_capacity(je.lines.len());

            for line in &je.lines {
                let raw_full = full_names
                    .get(&line.account_id)
                    .map(|s| s.as_str())
                    .unwrap_or(line.account_name.as_str());
                let acc_name = format_qb_path(raw_full, enforce_limits);
                total_dr += line.debit_cents;
                total_cr += line.credit_cents;

                let (line_type, amt) = if line.debit_cents > 0 {
                    ("DEBIT", line.debit_cents)
                } else {
                    ("CREDIT", line.credit_cents)
                };

                qb_lines.push(QbjAccountantLine {
                    line_type,
                    account_code: line.account_code.clone(),
                    account_name: acc_name.clone(),
                    description: line.description.clone(),
                    entity_name: entity.clone(),
                    debit_cents: line.debit_cents,
                    credit_cents: line.credit_cents,
                    amount_cents: amt,
                });

                compat_lines.push(QbjCompatLine {
                    account_name: acc_name,
                    account_code: line.account_code.clone(),
                    description: line.description.clone(),
                    debit_cents: line.debit_cents,
                    credit_cents: line.credit_cents,
                });
            }

            qb_entries.push(QbjAccountantEntry {
                entry_number: je.entry_number.clone(),
                txn_date: je.entry_date.clone(),
                memo: je.memo.clone(),
                is_adjustment: is_adj,
                source_type: je.source_type.clone(),
                lines: qb_lines,
            });

            compat_entries.push(QbjCompatEntry {
                entry_number: je.entry_number,
                entry_date: je.entry_date,
                memo: je.memo,
                is_adjustment: is_adj,
                lines: compat_lines,
            });
        }

        let doc = QbjDocument {
            header: QbjHeader {
                format: "QBJ".to_string(),
                version: "1.0".to_string(),
                company_name: meta
                    .as_ref()
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| "Ledger Company".to_string()),
                currency_code: meta
                    .as_ref()
                    .map(|m| m.currency_code.clone())
                    .unwrap_or_else(|| "USD".to_string()),
                exported_at: Utc::now().to_rfc3339(),
                date_from: scope.as_ref().and_then(|s| s.date_from.clone()),
                date_to: scope.as_ref().and_then(|s| s.date_to.clone()),
                adjusting_only: scope.as_ref().map(|s| s.adjusting_only).unwrap_or(false),
                enforce_qb_name_limits: enforce_limits,
                entry_count: compat_entries.len(),
                total_debit_cents: total_dr,
                total_credit_cents: total_cr,
            },
            journal_entries: qb_entries,
            entries: compat_entries,
        };

        serde_json::to_string_pretty(&doc)
            .map_err(|e| LedgerError::Storage(format!("Failed to serialize QBJ JSON: {}", e)))
    }

    /// Exports the company in strict `.IIF` v2 format with date/adjusting filtering,
    /// `Parent:SubAccount` hierarchy, `CLEAR` (`Y`/`N`) status, and `LINKEDTXN` memo tags
    /// for invoice/bill payments.
    pub fn export_company_to_iif_scoped(
        &self,
        scope: Option<QbExportScope>,
    ) -> LedgerResult<String> {
        let enforce_limits = scope
            .as_ref()
            .map(|s| s.enforce_qb_name_limits)
            .unwrap_or(false);
        let adjusting_only = scope.as_ref().map(|s| s.adjusting_only).unwrap_or(false);

        let accounts = self.list_accounts_with_balances(true, None)?;
        let full_names = build_account_full_name_map(&accounts);
        let mut acc_id_to_export_name: HashMap<String, String> = HashMap::new();

        let mut out = String::new();
        out.push_str("!ACCNT\tNAME\tACCNTTYPE\tACCNUM\tDESC\tHIDDEN\n");
        for a in &accounts {
            let raw_full = full_names
                .get(&a.account.id)
                .map(|s| s.as_str())
                .unwrap_or(a.account.name.as_str());
            let export_name = format_qb_path(raw_full, enforce_limits);
            acc_id_to_export_name.insert(a.account.id.clone(), export_name.clone());
            let qb_type = map_subtype_to_qb_accnttype(a.account.account_subtype);
            out.push_str(&format!(
                "ACCNT\t{}\t{}\t{}\t{}\t{}\n",
                sanitize_iif_field(&export_name),
                qb_type,
                sanitize_iif_field(&a.account.code),
                sanitize_iif_field(&a.account.description),
                if a.account.is_active { "N" } else { "Y" }
            ));
        }

        out.push_str("!TERMS\tNAME\tDUEDAYS\tDISCPCT\tDISCDAYS\n");
        for (tname, days) in [
            ("Due on receipt", 0),
            ("Net 15", 15),
            ("Net 30", 30),
            ("Net 60", 60),
        ] {
            out.push_str(&format!("TERMS\t{}\t{}\t0\t0\n", tname, days));
        }

        if let Ok(classes) = self.list_classes() {
            if !classes.is_empty() {
                out.push_str("!CLASS\tNAME\tHIDDEN\n");
                for cl in classes {
                    let cname = format_qb_leaf(&cl.name, enforce_limits);
                    out.push_str(&format!(
                        "CLASS\t{}\t{}\n",
                        sanitize_iif_field(&cname),
                        if cl.is_active { "N" } else { "Y" }
                    ));
                }
            }
        }

        let customers = self.list_customers()?;
        if !customers.is_empty() {
            out.push_str("!CUST\tNAME\tCOMPANYNAME\tBADDR1\tPHONE1\tEMAIL\tTERMS\tLIMIT\n");
            for c in customers {
                let cname = format_qb_leaf(&c.name, enforce_limits);
                out.push_str(&format!(
                    "CUST\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\n",
                    sanitize_iif_field(&cname),
                    sanitize_iif_field(&c.company_name),
                    sanitize_iif_field(&c.billing_address),
                    sanitize_iif_field(&c.phone),
                    sanitize_iif_field(&c.email),
                    sanitize_iif_field(&c.terms),
                    (c.credit_limit_cents as f64) / 100.0
                ));
            }
        }

        let vendors = self.list_vendors()?;
        if !vendors.is_empty() {
            out.push_str("!VEND\tNAME\tCOMPANYNAME\tADDR1\tPHONE1\tEMAIL\tTERMS\tTAXID\t1099\n");
            for v in vendors {
                let vname = format_qb_leaf(&v.name, enforce_limits);
                out.push_str(&format!(
                    "VEND\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                    sanitize_iif_field(&vname),
                    sanitize_iif_field(&v.company_name),
                    sanitize_iif_field(&v.address),
                    sanitize_iif_field(&v.phone),
                    sanitize_iif_field(&v.email),
                    sanitize_iif_field(&v.terms),
                    sanitize_iif_field(&v.tax_id),
                    if v.is_1099_eligible { "Y" } else { "N" }
                ));
            }
        }

        let items = self.list_items()?;
        if !items.is_empty() {
            out.push_str(
                "!INVITEM\tNAME\tINVITEMTYPE\tDESC\tACCNT\tASSETACCNT\tCOGSACCNT\tPRICE\tCOST\tQOH\n",
            );
            for it in items {
                let qb_item_type = match it.item_type.to_uppercase().as_str() {
                    "INVENTORY" => "INVENTORY",
                    "NON_INVENTORY" | "PART" => "PART",
                    _ => "SERV",
                };
                let iname = format_qb_leaf(&it.name, enforce_limits);
                let inc_acc = it
                    .income_account_id
                    .as_ref()
                    .and_then(|id| acc_id_to_export_name.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let asset_acc = it
                    .asset_account_id
                    .as_ref()
                    .and_then(|id| acc_id_to_export_name.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let cogs_acc = it
                    .expense_account_id
                    .as_ref()
                    .and_then(|id| acc_id_to_export_name.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("");
                out.push_str(&format!(
                    "INVITEM\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{}\n",
                    sanitize_iif_field(&iname),
                    qb_item_type,
                    sanitize_iif_field(&it.description),
                    sanitize_iif_field(inc_acc),
                    sanitize_iif_field(asset_acc),
                    sanitize_iif_field(cogs_acc),
                    (it.sales_price_cents as f64) / 100.0,
                    (it.purchase_cost_cents as f64) / 100.0,
                    it.quantity_on_hand
                ));
            }
        }

        let source_names = self.build_source_entity_name_map();
        let reconciled_lines = self.build_reconciled_line_set();
        let linked_txns = self.build_linked_txn_map();

        out.push_str("!TRNS\tTRNSTYPE\tDATE\tACCNT\tNAME\tCLASS\tAMOUNT\tDOCNUM\tMEMO\tCLEAR\n");
        out.push_str("!SPL\tTRNSTYPE\tDATE\tACCNT\tNAME\tCLASS\tAMOUNT\tDOCNUM\tMEMO\tCLEAR\n");
        out.push_str("!ENDTRNS\n");

        let entries = self.list_journal_entries(None, None)?;
        for je in entries.into_iter().rev() {
            if je.lines.len() < 2 || !entry_matches_scope(&je, scope.as_ref()) {
                continue;
            }
            let qb_trns_type = map_source_type_to_qb_trnstype(&je.source_type);
            let qb_date = iso_to_qb_date(&je.entry_date);
            let entity_name = je
                .source_id
                .as_ref()
                .and_then(|sid| source_names.get(sid))
                .map(|s| sanitize_iif_field(&format_qb_leaf(s, enforce_limits)))
                .unwrap_or_default();
            let linked_tag = linked_txns.get(&je.id).map(|refs| {
                let parts: Vec<String> = refs
                    .iter()
                    .map(|r| format!("{}:{}", r.txn_type, sanitize_iif_field(&r.ref_number)))
                    .collect();
                format!("LINKEDTXN={}", parts.join(","))
            });

            for (idx, line) in je.lines.iter().enumerate() {
                let signed_cents = line.debit_cents - line.credit_cents;
                let amt_str = format!("{:.2}", (signed_cents as f64) / 100.0);
                let row_tag = if idx == 0 { "TRNS" } else { "SPL" };
                let cleared = if reconciled_lines.contains(&line.id) {
                    "Y"
                } else {
                    "N"
                };
                let acc_name = acc_id_to_export_name
                    .get(&line.account_id)
                    .map(|s| s.as_str())
                    .unwrap_or(line.account_name.as_str());
                let memo = if idx == 0 {
                    match &linked_tag {
                        Some(tag) if !line.description.trim().is_empty() => {
                            format!("{} [{}]", line.description.trim(), tag)
                        }
                        Some(tag) => format!("[{}]", tag),
                        None => line.description.clone(),
                    }
                } else {
                    line.description.clone()
                };
                out.push_str(&format!(
                    "{}\t{}\t{}\t{}\t{}\t\t{}\t{}\t{}\t{}\n",
                    row_tag,
                    qb_trns_type,
                    qb_date,
                    sanitize_iif_field(acc_name),
                    entity_name,
                    amt_str,
                    sanitize_iif_field(&je.entry_number),
                    sanitize_iif_field(&memo),
                    cleared
                ));
            }
            out.push_str("ENDTRNS\n");
        }

        if !adjusting_only {
            if let Ok(mut stmt) = self.sqlite.prepare(
                "SELECT id, po_number, vendor_name, po_date, memo, total_cents
                 FROM purchase_orders ORDER BY po_date, po_number",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                }) {
                    for (po_id, po_num, vend_name, po_date, memo, total_c) in rows.flatten() {
                        if !date_matches_scope(&po_date, scope.as_ref()) {
                            continue;
                        }
                        let qb_date = iso_to_qb_date(&po_date);
                        let vend_clean =
                            sanitize_iif_field(&format_qb_leaf(&vend_name, enforce_limits));
                        out.push_str(&format!(
                            "TRNS\tPURCHORD\t{}\tPurchase Orders\t{}\t\t{:.2}\t{}\t{}\tN\n",
                            qb_date,
                            vend_clean,
                            -(total_c as f64) / 100.0,
                            sanitize_iif_field(&po_num),
                            sanitize_iif_field(&memo)
                        ));
                        if let Ok(mut lstmt) = self.sqlite.prepare(
                            "SELECT expense_account_id, description, amount_cents, COALESCE(class_name, '')
                             FROM purchase_order_lines WHERE po_id = ?1 ORDER BY line_number",
                        ) {
                            if let Ok(lrows) = lstmt.query_map(params![po_id], |lr| {
                                Ok((
                                    lr.get::<_, String>(0)?,
                                    lr.get::<_, String>(1)?,
                                    lr.get::<_, i64>(2)?,
                                    lr.get::<_, String>(3)?,
                                ))
                            }) {
                                for (exp_id, desc, amt_c, cls_name) in lrows.flatten() {
                                    let acct_name = acc_id_to_export_name
                                        .get(&exp_id)
                                        .map(|s| s.as_str())
                                        .unwrap_or("Inventory Asset");
                                    out.push_str(&format!(
                                        "SPL\tPURCHORD\t{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\tN\n",
                                        qb_date,
                                        sanitize_iif_field(acct_name),
                                        vend_clean,
                                        sanitize_iif_field(&cls_name),
                                        (amt_c as f64) / 100.0,
                                        sanitize_iif_field(&po_num),
                                        sanitize_iif_field(&desc)
                                    ));
                                }
                            }
                        }
                        out.push_str("ENDTRNS\n");
                    }
                }
            }

            if let Ok(mut stmt) = self.sqlite.prepare(
                "SELECT id, estimate_number, customer_name, estimate_date, memo, total_cents
                 FROM estimates ORDER BY estimate_date, estimate_number",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                }) {
                    for (est_id, est_num, cust_name, est_date, memo, total_c) in rows.flatten() {
                        if !date_matches_scope(&est_date, scope.as_ref()) {
                            continue;
                        }
                        let qb_date = iso_to_qb_date(&est_date);
                        let cust_clean =
                            sanitize_iif_field(&format_qb_leaf(&cust_name, enforce_limits));
                        out.push_str(&format!(
                            "TRNS\tESTIMATE\t{}\tEstimates\t{}\t\t{:.2}\t{}\t{}\tN\n",
                            qb_date,
                            cust_clean,
                            (total_c as f64) / 100.0,
                            sanitize_iif_field(&est_num),
                            sanitize_iif_field(&memo)
                        ));
                        if let Ok(mut lstmt) = self.sqlite.prepare(
                            "SELECT income_account_id, description, amount_cents, COALESCE(class_name, '')
                             FROM estimate_lines WHERE estimate_id = ?1 ORDER BY line_number",
                        ) {
                            if let Ok(lrows) = lstmt.query_map(params![est_id], |lr| {
                                Ok((
                                    lr.get::<_, String>(0)?,
                                    lr.get::<_, String>(1)?,
                                    lr.get::<_, i64>(2)?,
                                    lr.get::<_, String>(3)?,
                                ))
                            }) {
                                for (inc_id, desc, amt_c, cls_name) in lrows.flatten() {
                                    let acct_name = acc_id_to_export_name
                                        .get(&inc_id)
                                        .map(|s| s.as_str())
                                        .unwrap_or("Sales Income");
                                    out.push_str(&format!(
                                        "SPL\tESTIMATE\t{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\tN\n",
                                        qb_date,
                                        sanitize_iif_field(acct_name),
                                        cust_clean,
                                        sanitize_iif_field(&cls_name),
                                        -(amt_c as f64) / 100.0,
                                        sanitize_iif_field(&est_num),
                                        sanitize_iif_field(&desc)
                                    ));
                                }
                            }
                        }
                        out.push_str("ENDTRNS\n");
                    }
                }
            }
        }

        Ok(out)
    }

    /// Exports the company in date-filtered Intuit qbXML 13.0 format with `<ParentRef>` sub-accounts
    /// and `<LinkedTxn>` references on payment journal entries.
    pub fn export_company_to_qbxml_scoped(
        &self,
        scope: Option<QbExportScope>,
    ) -> LedgerResult<String> {
        let enforce_limits = scope
            .as_ref()
            .map(|s| s.enforce_qb_name_limits)
            .unwrap_or(false);
        let mut accounts = self.list_accounts_with_balances(true, None)?;
        let full_names_raw = build_account_full_name_map(&accounts);
        let classes = self.list_classes()?;
        let customers = self.list_customers()?;
        let vendors = self.list_vendors()?;
        let items = self.list_items()?;
        let entries = self.list_journal_entries(None, None)?;
        let source_names = self.build_source_entity_name_map();
        let linked_txns = self.build_linked_txn_map();

        let parent_lookup: HashMap<String, Option<String>> = accounts
            .iter()
            .map(|a| (a.account.id.clone(), a.account.parent_id.clone()))
            .collect();
        let parent_lookup_ref: HashMap<&str, Option<&str>> = parent_lookup
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_deref()))
            .collect();
        accounts.sort_by_key(|a| {
            (
                account_depth(&a.account.id, &parent_lookup_ref),
                a.account.code.clone(),
            )
        });

        let mut acc_id_to_full: HashMap<String, String> = HashMap::new();
        for a in &accounts {
            let raw = full_names_raw
                .get(&a.account.id)
                .map(|s| s.as_str())
                .unwrap_or(a.account.name.as_str());
            acc_id_to_full.insert(a.account.id.clone(), format_qb_path(raw, enforce_limits));
        }

        let mut xml = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
            <?qbxml version=\"13.0\"?>\n\
            <QBXML>\n\
              <QBXMLMsgsRq onError=\"continueOnError\">\n",
        );

        let mut req_id = 1usize;
        for a in &accounts {
            let qbxml_type = map_subtype_to_qbxml_type(a.account.account_subtype);
            let leaf_name = format_qb_leaf(&a.account.name, enforce_limits);
            let parent_xml = a
                .account
                .parent_id
                .as_ref()
                .and_then(|pid| acc_id_to_full.get(pid))
                .map(|pfull| {
                    format!(
                        "        <ParentRef><FullName>{}</FullName></ParentRef>\n",
                        escape_xml(pfull)
                    )
                })
                .unwrap_or_default();

            xml.push_str(&format!(
                "    <AccountAddRq requestID=\"{}\">\n      <AccountAdd>\n        <Name>{}</Name>\n{}        <AccountType>{}</AccountType>\n        <AccountNumber>{}</AccountNumber>\n        <Desc>{}</Desc>\n      </AccountAdd>\n    </AccountAddRq>\n",
                req_id,
                escape_xml(&leaf_name),
                parent_xml,
                qbxml_type,
                escape_xml(&a.account.code),
                escape_xml(&a.account.description)
            ));
            req_id += 1;
        }

        let class_name_by_id: HashMap<String, String> = classes
            .iter()
            .map(|c| (c.id.clone(), format_qb_leaf(&c.name, enforce_limits)))
            .collect();
        for cl in &classes {
            let cname = format_qb_leaf(&cl.name, enforce_limits);
            let parent_xml = cl
                .parent_id
                .as_ref()
                .and_then(|pid| class_name_by_id.get(pid))
                .map(|pname| {
                    format!(
                        "        <ParentRef><FullName>{}</FullName></ParentRef>\n",
                        escape_xml(pname)
                    )
                })
                .unwrap_or_default();
            xml.push_str(&format!(
                "    <ClassAddRq requestID=\"{}\">\n      <ClassAdd>\n        <Name>{}</Name>\n{}      </ClassAdd>\n    </ClassAddRq>\n",
                req_id,
                escape_xml(&cname),
                parent_xml
            ));
            req_id += 1;
        }

        let cust_name_by_id: HashMap<String, String> = customers
            .iter()
            .map(|c| (c.id.clone(), format_qb_leaf(&c.name, enforce_limits)))
            .collect();
        for c in &customers {
            let cname = format_qb_leaf(&c.name, enforce_limits);
            let parent_xml = c
                .parent_id
                .as_ref()
                .and_then(|pid| cust_name_by_id.get(pid))
                .map(|pname| {
                    format!(
                        "        <ParentRef><FullName>{}</FullName></ParentRef>\n",
                        escape_xml(pname)
                    )
                })
                .unwrap_or_default();
            xml.push_str(&format!(
                "    <CustomerAddRq requestID=\"{}\">\n      <CustomerAdd>\n        <Name>{}</Name>\n{}        <CompanyName>{}</CompanyName>\n        <Phone>{}</Phone>\n        <Email>{}</Email>\n        <BillAddress><Addr1>{}</Addr1></BillAddress>\n      </CustomerAdd>\n    </CustomerAddRq>\n",
                req_id,
                escape_xml(&cname),
                parent_xml,
                escape_xml(&c.company_name),
                escape_xml(&c.phone),
                escape_xml(&c.email),
                escape_xml(&c.billing_address)
            ));
            req_id += 1;
        }

        for v in &vendors {
            let vname = format_qb_leaf(&v.name, enforce_limits);
            xml.push_str(&format!(
                "    <VendorAddRq requestID=\"{}\">\n      <VendorAdd>\n        <Name>{}</Name>\n        <CompanyName>{}</CompanyName>\n        <Phone>{}</Phone>\n        <Email>{}</Email>\n        <VendorTaxIdent>{}</VendorTaxIdent>\n        <IsVendorEligibleFor1099>{}</IsVendorEligibleFor1099>\n        <VendorAddress><Addr1>{}</Addr1></VendorAddress>\n      </VendorAdd>\n    </VendorAddRq>\n",
                req_id,
                escape_xml(&vname),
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
            let iname = format_qb_leaf(&it.name, enforce_limits);
            let inc = it
                .income_account_id
                .as_ref()
                .and_then(|id| acc_id_to_full.get(id))
                .map(|s| s.as_str())
                .unwrap_or("Sales");
            if it.item_type.eq_ignore_ascii_case("INVENTORY") {
                let cogs = it
                    .expense_account_id
                    .as_ref()
                    .and_then(|id| acc_id_to_full.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("Cost of Goods Sold");
                let asset = it
                    .asset_account_id
                    .as_ref()
                    .and_then(|id| acc_id_to_full.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("Inventory Asset");
                xml.push_str(&format!(
                    "    <ItemInventoryAddRq requestID=\"{}\">\n      <ItemInventoryAdd>\n        <Name>{}</Name>\n        <SalesDesc>{}</SalesDesc>\n        <SalesPrice>{:.2}</SalesPrice>\n        <IncomeAccountRef><FullName>{}</FullName></IncomeAccountRef>\n        <PurchaseCost>{:.2}</PurchaseCost>\n        <COGSAccountRef><FullName>{}</FullName></COGSAccountRef>\n        <AssetAccountRef><FullName>{}</FullName></AssetAccountRef>\n      </ItemInventoryAdd>\n    </ItemInventoryAddRq>\n",
                    req_id,
                    escape_xml(&iname),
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
                    escape_xml(&iname),
                    escape_xml(&it.description),
                    (it.sales_price_cents as f64) / 100.0,
                    escape_xml(inc)
                ));
            }
            req_id += 1;
        }

        for je in entries.into_iter().rev() {
            if je.lines.len() < 2 || !entry_matches_scope(&je, scope.as_ref()) {
                continue;
            }
            let entity = je
                .source_id
                .as_ref()
                .and_then(|s| source_names.get(s))
                .map(|s| format_qb_leaf(s, enforce_limits))
                .unwrap_or_default();
            let is_adj = is_adjusting_entry(&je);

            xml.push_str(&format!(
                "    <JournalEntryAddRq requestID=\"{}\">\n      <JournalEntryAdd>\n        <TxnDate>{}</TxnDate>\n        <RefNumber>{}</RefNumber>\n        <Memo>{}</Memo>\n        <IsAdjustment>{}</IsAdjustment>\n",
                req_id,
                escape_xml(&je.entry_date),
                escape_xml(&je.entry_number),
                escape_xml(&je.memo),
                if is_adj { "true" } else { "false" }
            ));

            if let Some(refs) = linked_txns.get(&je.id) {
                for r in refs {
                    xml.push_str(&format!(
                        "        <LinkedTxn>\n          <TxnID>{}</TxnID>\n          <TxnType>{}</TxnType>\n          <TxnDate>{}</TxnDate>\n          <RefNumber>{}</RefNumber>\n          <Amount>{:.2}</Amount>\n        </LinkedTxn>\n",
                        escape_xml(&r.txn_id),
                        r.txn_type,
                        escape_xml(&r.txn_date),
                        escape_xml(&r.ref_number),
                        (r.amount_cents as f64) / 100.0
                    ));
                }
            }

            for line in &je.lines {
                let (tag, amt) = if line.debit_cents > 0 {
                    ("JournalDebitLine", line.debit_cents)
                } else {
                    ("JournalCreditLine", line.credit_cents)
                };
                let acc_full = acc_id_to_full
                    .get(&line.account_id)
                    .map(|s| s.as_str())
                    .unwrap_or(line.account_name.as_str());
                xml.push_str(&format!(
                    "        <{}>\n          <AccountRef><FullName>{}</FullName></AccountRef>\n          <Amount>{:.2}</Amount>\n          <Memo>{}</Memo>\n",
                    tag,
                    escape_xml(acc_full),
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

    /// Zero-dependency qbXML parser handling both `*Ret` responses and `*AddRq` requests for
    /// Accounts, Customers, Vendors, Items, Invoices, Bills, Checks, and JournalEntries so
    /// Ledger's own `.QBXML` export round-trips cleanly.
    pub fn parse_qbxml_preview(
        &self,
        file_name: &str,
        xml_content: &str,
    ) -> LedgerResult<QbImportPreview> {
        let cleaned = strip_xml_comments(xml_content);
        let trimmed = cleaned.trim();
        if trimmed.is_empty() || (!trimmed.contains('<') && !trimmed.contains('>')) {
            return Err(LedgerError::Validation(
                "Invalid QBXML content: no XML elements found".to_string(),
            ));
        }

        let existing_accounts = self.list_accounts_with_balances(true, None)?;
        let existing_full_names = build_account_full_name_map(&existing_accounts);
        let mut existing_by_name: HashMap<String, (String, AccountSubtype)> = HashMap::new();
        let mut existing_by_code: HashMap<String, (String, AccountSubtype)> = HashMap::new();
        let mut used_codes: HashSet<String> = HashSet::new();

        for acc in &existing_accounts {
            existing_by_name.insert(
                acc.account.name.trim().to_lowercase(),
                (acc.account.code.clone(), acc.account.account_subtype),
            );
            if let Some(full) = existing_full_names.get(&acc.account.id) {
                existing_by_name.insert(
                    full.trim().to_lowercase(),
                    (acc.account.code.clone(), acc.account.account_subtype),
                );
            }
            existing_by_code.insert(
                acc.account.code.clone(),
                (acc.account.name.clone(), acc.account.account_subtype),
            );
            used_codes.insert(acc.account.code.clone());
        }

        let mut code_gen = RoundtripCodeGen::new(used_codes);
        let mut accounts_map: HashMap<String, StagedQbAccount> = HashMap::new();
        let mut entities: Vec<StagedQbEntity> = Vec::new();
        let mut transactions: Vec<StagedQbTransaction> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut auto_seq = 1usize;

        let stage_account = |raw_name: &str,
                             explicit_code: Option<&str>,
                             hint_subtype: Option<AccountSubtype>,
                             desc: &str,
                             opening_cents: i64,
                             accounts_map: &mut HashMap<String, StagedQbAccount>,
                             code_gen: &mut RoundtripCodeGen|
         -> StagedQbAccount {
            let trimmed_name = raw_name.trim();
            let key = trimmed_name.to_lowercase();
            if let Some(found) = accounts_map.get(&key) {
                return found.clone();
            }
            if let Some((code, subtype)) = existing_by_name.get(&key) {
                let acc_type = subtype.account_type();
                let staged = StagedQbAccount {
                    code: code.clone(),
                    name: trimmed_name.to_string(),
                    subtype: *subtype,
                    account_type: acc_type,
                    normal_balance: acc_type.normal_balance(),
                    description: if desc.is_empty() {
                        "Matched existing Ledger account".to_string()
                    } else {
                        desc.to_string()
                    },
                    opening_balance_cents: opening_cents,
                    exists_in_ledger: true,
                };
                accounts_map.insert(key, staged.clone());
                return staged;
            }
            let subtype = hint_subtype.unwrap_or_else(|| infer_qbxml_subtype(trimmed_name));
            if let Some(c) = explicit_code {
                let tc = c.trim();
                if let Some((ex_name, ex_sub)) = existing_by_code.get(tc) {
                    if *ex_sub == subtype && !accounts_map.values().any(|a| a.code == tc) {
                        let acc_type = ex_sub.account_type();
                        let staged = StagedQbAccount {
                            code: tc.to_string(),
                            name: ex_name.clone(),
                            subtype: *ex_sub,
                            account_type: acc_type,
                            normal_balance: acc_type.normal_balance(),
                            description: if desc.is_empty() {
                                "Matched existing Ledger account by code".to_string()
                            } else {
                                desc.to_string()
                            },
                            opening_balance_cents: opening_cents,
                            exists_in_ledger: true,
                        };
                        accounts_map.insert(key, staged.clone());
                        return staged;
                    }
                }
            }
            let acc_type = subtype.account_type();
            let code = code_gen.assign(explicit_code, subtype);
            let staged = StagedQbAccount {
                code,
                name: trimmed_name.to_string(),
                subtype,
                account_type: acc_type,
                normal_balance: acc_type.normal_balance(),
                description: if desc.is_empty() {
                    "Imported from QBXML".to_string()
                } else {
                    desc.to_string()
                },
                opening_balance_cents: opening_cents,
                exists_in_ledger: false,
            };
            accounts_map.insert(key, staged.clone());
            staged
        };

        // 1. Accounts (AccountRet / AccountAdd)
        for tag in ["AccountRet", "AccountAdd"] {
            for block in extract_xml_blocks(&cleaned, tag) {
                let full_name_tag = extract_xml_text(block, "FullName");
                let leaf_name = extract_xml_text(block, "Name");
                let parent_full = extract_xml_ref_fullname(block, "ParentRef");
                let name = if !full_name_tag.is_empty() {
                    full_name_tag
                } else if !parent_full.is_empty() && !leaf_name.is_empty() {
                    format!("{}:{}", parent_full, leaf_name)
                } else {
                    leaf_name
                };
                if name.is_empty() {
                    continue;
                }
                let acc_type_raw = extract_xml_text(block, "AccountType");
                let acc_num = extract_xml_text(block, "AccountNumber");
                let desc = extract_xml_text(block, "Desc");
                let bal_cents = Money::parse_decimal(&extract_xml_text(block, "Balance"))
                    .map(|m| m.cents())
                    .unwrap_or(0);
                let hint = if acc_type_raw.is_empty() {
                    None
                } else {
                    Some(map_qbxml_account_type(&acc_type_raw))
                };
                stage_account(
                    &name,
                    if acc_num.is_empty() {
                        None
                    } else {
                        Some(acc_num.as_str())
                    },
                    hint,
                    &desc,
                    bal_cents,
                    &mut accounts_map,
                    &mut code_gen,
                );
            }
        }

        // 2. Classes (ClassRet / ClassAdd)
        for tag in ["ClassRet", "ClassAdd"] {
            for block in extract_xml_blocks(&cleaned, tag) {
                let full = extract_xml_text(block, "FullName");
                let leaf = extract_xml_text(block, "Name");
                let parent = extract_xml_ref_fullname(block, "ParentRef");
                let name = if !full.is_empty() {
                    full
                } else if !parent.is_empty() && !leaf.is_empty() {
                    format!("{}:{}", parent, leaf)
                } else {
                    leaf
                };
                if !name.is_empty() {
                    entities.push(StagedQbEntity {
                        entity_kind: "CLASS".to_string(),
                        name,
                        company_name: String::new(),
                        details: "Imported from QBXML".to_string(),
                    });
                }
            }
        }

        // 3. Customers (CustomerRet / CustomerAdd)
        for tag in ["CustomerRet", "CustomerAdd"] {
            for block in extract_xml_blocks(&cleaned, tag) {
                let full = extract_xml_text(block, "FullName");
                let leaf = extract_xml_text(block, "Name");
                let parent = extract_xml_ref_fullname(block, "ParentRef");
                let name = if !full.is_empty() {
                    full
                } else if !parent.is_empty() && !leaf.is_empty() {
                    format!("{}:{}", parent, leaf)
                } else {
                    leaf
                };
                if name.is_empty() {
                    continue;
                }
                let company = extract_xml_text(block, "CompanyName");
                let addr = extract_xml_blocks(block, "BillAddress")
                    .into_iter()
                    .next()
                    .map(|b| extract_xml_text(b, "Addr1"))
                    .unwrap_or_default();
                entities.push(StagedQbEntity {
                    entity_kind: "CUSTOMER".to_string(),
                    name,
                    company_name: company,
                    details: addr,
                });
            }
        }

        // 4. Vendors (VendorRet / VendorAdd)
        for tag in ["VendorRet", "VendorAdd"] {
            for block in extract_xml_blocks(&cleaned, tag) {
                let name = {
                    let n = extract_xml_text(block, "Name");
                    if n.is_empty() {
                        extract_xml_text(block, "FullName")
                    } else {
                        n
                    }
                };
                if name.is_empty() {
                    continue;
                }
                let company = extract_xml_text(block, "CompanyName");
                let addr = extract_xml_blocks(block, "VendorAddress")
                    .into_iter()
                    .next()
                    .map(|b| extract_xml_text(b, "Addr1"))
                    .unwrap_or_default();
                entities.push(StagedQbEntity {
                    entity_kind: "VENDOR".to_string(),
                    name,
                    company_name: company,
                    details: addr,
                });
            }
        }

        // 5. Items
        let item_tags = [
            ("ItemServiceRet", "SERVICE"),
            ("ItemServiceAdd", "SERVICE"),
            ("ItemInventoryRet", "INVENTORY"),
            ("ItemInventoryAdd", "INVENTORY"),
            ("ItemNonInventoryRet", "NON_INVENTORY"),
            ("ItemNonInventoryAdd", "NON_INVENTORY"),
            ("ItemOtherChargeRet", "SERVICE"),
            ("ItemOtherChargeAdd", "SERVICE"),
        ];
        for (tag, kind) in item_tags {
            for block in extract_xml_blocks(&cleaned, tag) {
                let name = {
                    let n = extract_xml_text(block, "Name");
                    if n.is_empty() {
                        extract_xml_text(block, "FullName")
                    } else {
                        n
                    }
                };
                if name.is_empty() {
                    continue;
                }
                let desc = {
                    let d = extract_xml_text(block, "SalesDesc");
                    if !d.is_empty() {
                        d
                    } else {
                        extract_xml_text(block, "Desc")
                    }
                };
                let price = {
                    let p = extract_xml_text(block, "SalesPrice");
                    if !p.is_empty() {
                        p
                    } else {
                        extract_xml_text(block, "Price")
                    }
                };
                let cost = extract_xml_text(block, "PurchaseCost");
                let mut details = if !desc.is_empty() && !price.is_empty() {
                    format!("{} | ${}", desc, price)
                } else if !price.is_empty() {
                    format!("${}", price)
                } else {
                    desc
                };
                if !cost.is_empty() {
                    details.push_str(&format!(" | COST:${}", cost));
                }
                entities.push(StagedQbEntity {
                    entity_kind: "ITEM".to_string(),
                    name,
                    company_name: kind.to_string(),
                    details,
                });
            }
        }

        // 6. JournalEntries (JournalEntryRet / JournalEntryAdd)
        for tag in ["JournalEntryRet", "JournalEntryAdd"] {
            for block in extract_xml_blocks(&cleaned, tag) {
                let entry_date = parse_xml_date(&extract_xml_text(block, "TxnDate"));
                let ref_num = extract_xml_text(block, "RefNumber");
                let memo = extract_xml_text(block, "Memo");
                let is_adj = extract_xml_text(block, "IsAdjustment")
                    .eq_ignore_ascii_case("true");
                let linked_refs: Vec<String> = extract_xml_blocks(block, "LinkedTxn")
                    .into_iter()
                    .filter_map(|lt| {
                        let ttype = extract_xml_text(lt, "TxnType");
                        let rnum = extract_xml_text(lt, "RefNumber");
                        if rnum.is_empty() {
                            None
                        } else if ttype.is_empty() {
                            Some(rnum)
                        } else {
                            Some(format!("{}:{}", ttype, rnum))
                        }
                    })
                    .collect();

                let entry_number = if !ref_num.is_empty() {
                    ref_num
                } else {
                    let n = format!("XML-JE-{:04}", auto_seq);
                    auto_seq += 1;
                    n
                };

                let mut lines = Vec::new();
                for (line_tag, is_debit) in [
                    ("JournalDebitLine", true),
                    ("JournalCreditLine", false),
                ] {
                    for lblock in extract_xml_blocks(block, line_tag) {
                        let acc_name = extract_xml_ref_fullname(lblock, "AccountRef");
                        let amt_cents = Money::parse_decimal(&extract_xml_text(lblock, "Amount"))
                            .map(|m| m.cents().abs())
                            .unwrap_or(0);
                        if acc_name.is_empty() || amt_cents == 0 {
                            continue;
                        }
                        let acc = stage_account(
                            &acc_name,
                            None,
                            None,
                            "",
                            0,
                            &mut accounts_map,
                            &mut code_gen,
                        );
                        let line_memo = extract_xml_text(lblock, "Memo");
                        let entity_name = extract_xml_ref_fullname(lblock, "EntityRef");
                        let class_name = extract_xml_ref_fullname(lblock, "ClassRef");
                        lines.push(StagedQbLine {
                            account_code: acc.code,
                            account_name: acc.name,
                            description: if line_memo.is_empty() {
                                memo.clone()
                            } else {
                                line_memo
                            },
                            entity_name: if entity_name.is_empty() {
                                None
                            } else {
                                Some(entity_name)
                            },
                            class_name: if class_name.is_empty() {
                                None
                            } else {
                                Some(class_name)
                            },
                            debit_cents: if is_debit { amt_cents } else { 0 },
                            credit_cents: if is_debit { 0 } else { amt_cents },
                        });
                    }
                }

                if lines.is_empty() {
                    continue;
                }
                let dr: i64 = lines.iter().map(|l| l.debit_cents).sum();
                let cr: i64 = lines.iter().map(|l| l.credit_cents).sum();
                let balanced = lines.len() >= 2 && dr > 0 && dr == cr;
                if !balanced {
                    warnings.push(format!(
                        "QBXML JournalEntry {} Debits ({}) != Credits ({})",
                        entry_number, dr, cr
                    ));
                }
                let full_memo = if linked_refs.is_empty() {
                    memo
                } else if memo.is_empty() {
                    format!("[LINKEDTXN={}]", linked_refs.join(","))
                } else {
                    format!("{} [LINKEDTXN={}]", memo, linked_refs.join(","))
                };

                transactions.push(StagedQbTransaction {
                    entry_number,
                    entry_date,
                    trns_type: if is_adj {
                        "ADJUSTMENT".to_string()
                    } else {
                        "GENERAL_JOURNAL".to_string()
                    },
                    memo: full_memo,
                    lines,
                    total_debit_cents: dr,
                    total_credit_cents: cr,
                    is_balanced: balanced,
                });
            }
        }

        // 7. Invoices (InvoiceRet / InvoiceAdd)
        for tag in ["InvoiceRet", "InvoiceAdd"] {
            for block in extract_xml_blocks(&cleaned, tag) {
                let entry_date = parse_xml_date(&extract_xml_text(block, "TxnDate"));
                let ref_num = extract_xml_text(block, "RefNumber");
                let memo = extract_xml_text(block, "Memo");
                let customer = extract_xml_ref_fullname(block, "CustomerRef");
                let ar_name = {
                    let a = extract_xml_ref_fullname(block, "ARAccountRef");
                    if a.is_empty() {
                        "Accounts Receivable (A/R)".to_string()
                    } else {
                        a
                    }
                };
                let ar_acc = stage_account(
                    &ar_name,
                    None,
                    Some(AccountSubtype::AccountsReceivable),
                    "",
                    0,
                    &mut accounts_map,
                    &mut code_gen,
                );
                let mut rev_lines = Vec::new();
                for ltag in ["InvoiceLineRet", "InvoiceLineAdd"] {
                    for lblock in extract_xml_blocks(block, ltag) {
                        let amt = Money::parse_decimal(&extract_xml_text(lblock, "Amount"))
                            .map(|m| m.cents().abs())
                            .unwrap_or(0);
                        if amt == 0 {
                            continue;
                        }
                        let inc_name = {
                            let a = extract_xml_ref_fullname(lblock, "AccountRef");
                            if a.is_empty() {
                                "Sales Income".to_string()
                            } else {
                                a
                            }
                        };
                        let inc_acc = stage_account(
                            &inc_name,
                            None,
                            Some(AccountSubtype::Income),
                            "",
                            0,
                            &mut accounts_map,
                            &mut code_gen,
                        );
                        let desc = extract_xml_text(lblock, "Desc");
                        let cls = extract_xml_ref_fullname(lblock, "ClassRef");
                        rev_lines.push(StagedQbLine {
                            account_code: inc_acc.code,
                            account_name: inc_acc.name,
                            description: if desc.is_empty() {
                                memo.clone()
                            } else {
                                desc
                            },
                            entity_name: if customer.is_empty() {
                                None
                            } else {
                                Some(customer.clone())
                            },
                            class_name: if cls.is_empty() { None } else { Some(cls) },
                            debit_cents: 0,
                            credit_cents: amt,
                        });
                    }
                }
                let total_cr: i64 = rev_lines.iter().map(|l| l.credit_cents).sum();
                let header_amt = if total_cr > 0 {
                    total_cr
                } else {
                    let sub_str = extract_xml_text(block, "Subtotal");
                    let amt_str = if !sub_str.is_empty() {
                        sub_str
                    } else {
                        extract_xml_text(block, "BalanceRemaining")
                    };
                    Money::parse_decimal(&amt_str)
                        .map(|m| m.cents().abs())
                        .unwrap_or(0)
                };
                if header_amt == 0 {
                    continue;
                }
                if rev_lines.is_empty() {
                    let inc_acc = stage_account(
                        "Sales Income",
                        None,
                        Some(AccountSubtype::Income),
                        "",
                        0,
                        &mut accounts_map,
                        &mut code_gen,
                    );
                    rev_lines.push(StagedQbLine {
                        account_code: inc_acc.code,
                        account_name: inc_acc.name,
                        description: memo.clone(),
                        entity_name: if customer.is_empty() {
                            None
                        } else {
                            Some(customer.clone())
                        },
                        class_name: None,
                        debit_cents: 0,
                        credit_cents: header_amt,
                    });
                }
                let mut lines = vec![StagedQbLine {
                    account_code: ar_acc.code,
                    account_name: ar_acc.name,
                    description: memo.clone(),
                    entity_name: if customer.is_empty() {
                        None
                    } else {
                        Some(customer.clone())
                    },
                    class_name: None,
                    debit_cents: header_amt,
                    credit_cents: 0,
                }];
                lines.extend(rev_lines);
                let entry_number = if !ref_num.is_empty() {
                    ref_num
                } else {
                    let n = format!("INV-XML-{:04}", auto_seq);
                    auto_seq += 1;
                    n
                };
                transactions.push(StagedQbTransaction {
                    entry_number,
                    entry_date,
                    trns_type: "INVOICE".to_string(),
                    memo,
                    lines,
                    total_debit_cents: header_amt,
                    total_credit_cents: header_amt,
                    is_balanced: true,
                });
            }
        }

        // 8. Bills (BillRet / BillAdd)
        for tag in ["BillRet", "BillAdd"] {
            for block in extract_xml_blocks(&cleaned, tag) {
                let entry_date = parse_xml_date(&extract_xml_text(block, "TxnDate"));
                let ref_num = extract_xml_text(block, "RefNumber");
                let memo = extract_xml_text(block, "Memo");
                let vendor = extract_xml_ref_fullname(block, "VendorRef");
                let ap_name = {
                    let a = extract_xml_ref_fullname(block, "APAccountRef");
                    if a.is_empty() {
                        "Accounts Payable (A/P)".to_string()
                    } else {
                        a
                    }
                };
                let ap_acc = stage_account(
                    &ap_name,
                    None,
                    Some(AccountSubtype::AccountsPayable),
                    "",
                    0,
                    &mut accounts_map,
                    &mut code_gen,
                );
                let mut exp_lines = Vec::new();
                for ltag in ["ExpenseLineRet", "ExpenseLineAdd"] {
                    for lblock in extract_xml_blocks(block, ltag) {
                        let amt = Money::parse_decimal(&extract_xml_text(lblock, "Amount"))
                            .map(|m| m.cents().abs())
                            .unwrap_or(0);
                        if amt == 0 {
                            continue;
                        }
                        let exp_name = {
                            let a = extract_xml_ref_fullname(lblock, "AccountRef");
                            if a.is_empty() {
                                "Operating Expense".to_string()
                            } else {
                                a
                            }
                        };
                        let exp_acc = stage_account(
                            &exp_name,
                            None,
                            Some(AccountSubtype::Expense),
                            "",
                            0,
                            &mut accounts_map,
                            &mut code_gen,
                        );
                        let desc = extract_xml_text(lblock, "Memo");
                        let cls = extract_xml_ref_fullname(lblock, "ClassRef");
                        exp_lines.push(StagedQbLine {
                            account_code: exp_acc.code,
                            account_name: exp_acc.name,
                            description: if desc.is_empty() {
                                memo.clone()
                            } else {
                                desc
                            },
                            entity_name: if vendor.is_empty() {
                                None
                            } else {
                                Some(vendor.clone())
                            },
                            class_name: if cls.is_empty() { None } else { Some(cls) },
                            debit_cents: amt,
                            credit_cents: 0,
                        });
                    }
                }
                let total_dr: i64 = exp_lines.iter().map(|l| l.debit_cents).sum();
                let header_amt = if total_dr > 0 {
                    total_dr
                } else {
                    Money::parse_decimal(&extract_xml_text(block, "AmountDue"))
                        .map(|m| m.cents().abs())
                        .unwrap_or(0)
                };
                if header_amt == 0 {
                    continue;
                }
                if exp_lines.is_empty() {
                    let exp_acc = stage_account(
                        "Operating Expense",
                        None,
                        Some(AccountSubtype::Expense),
                        "",
                        0,
                        &mut accounts_map,
                        &mut code_gen,
                    );
                    exp_lines.push(StagedQbLine {
                        account_code: exp_acc.code,
                        account_name: exp_acc.name,
                        description: memo.clone(),
                        entity_name: if vendor.is_empty() {
                            None
                        } else {
                            Some(vendor.clone())
                        },
                        class_name: None,
                        debit_cents: header_amt,
                        credit_cents: 0,
                    });
                }
                let mut lines = exp_lines;
                lines.push(StagedQbLine {
                    account_code: ap_acc.code,
                    account_name: ap_acc.name,
                    description: memo.clone(),
                    entity_name: if vendor.is_empty() {
                        None
                    } else {
                        Some(vendor.clone())
                    },
                    class_name: None,
                    debit_cents: 0,
                    credit_cents: header_amt,
                });
                let entry_number = if !ref_num.is_empty() {
                    ref_num
                } else {
                    let n = format!("BILL-XML-{:04}", auto_seq);
                    auto_seq += 1;
                    n
                };
                transactions.push(StagedQbTransaction {
                    entry_number,
                    entry_date,
                    trns_type: "BILL".to_string(),
                    memo,
                    lines,
                    total_debit_cents: header_amt,
                    total_credit_cents: header_amt,
                    is_balanced: true,
                });
            }
        }

        // 9. Checks (CheckRet / CheckAdd)
        for tag in ["CheckRet", "CheckAdd"] {
            for block in extract_xml_blocks(&cleaned, tag) {
                let entry_date = parse_xml_date(&extract_xml_text(block, "TxnDate"));
                let ref_num = extract_xml_text(block, "RefNumber");
                let memo = extract_xml_text(block, "Memo");
                let payee = extract_xml_ref_fullname(block, "PayeeEntityRef");
                let bank_name = {
                    let a = extract_xml_ref_fullname(block, "AccountRef");
                    if a.is_empty() {
                        "Operating Checking".to_string()
                    } else {
                        a
                    }
                };
                let bank_acc = stage_account(
                    &bank_name,
                    None,
                    Some(AccountSubtype::Bank),
                    "",
                    0,
                    &mut accounts_map,
                    &mut code_gen,
                );
                let mut exp_lines = Vec::new();
                for ltag in ["ExpenseLineRet", "ExpenseLineAdd"] {
                    for lblock in extract_xml_blocks(block, ltag) {
                        let amt = Money::parse_decimal(&extract_xml_text(lblock, "Amount"))
                            .map(|m| m.cents().abs())
                            .unwrap_or(0);
                        if amt == 0 {
                            continue;
                        }
                        let exp_name = {
                            let a = extract_xml_ref_fullname(lblock, "AccountRef");
                            if a.is_empty() {
                                "Operating Expense".to_string()
                            } else {
                                a
                            }
                        };
                        let exp_acc = stage_account(
                            &exp_name,
                            None,
                            Some(AccountSubtype::Expense),
                            "",
                            0,
                            &mut accounts_map,
                            &mut code_gen,
                        );
                        let desc = extract_xml_text(lblock, "Memo");
                        let cls = extract_xml_ref_fullname(lblock, "ClassRef");
                        exp_lines.push(StagedQbLine {
                            account_code: exp_acc.code,
                            account_name: exp_acc.name,
                            description: if desc.is_empty() {
                                memo.clone()
                            } else {
                                desc
                            },
                            entity_name: if payee.is_empty() {
                                None
                            } else {
                                Some(payee.clone())
                            },
                            class_name: if cls.is_empty() { None } else { Some(cls) },
                            debit_cents: amt,
                            credit_cents: 0,
                        });
                    }
                }
                let total_dr: i64 = exp_lines.iter().map(|l| l.debit_cents).sum();
                let header_amt = if total_dr > 0 {
                    total_dr
                } else {
                    Money::parse_decimal(&extract_xml_text(block, "Amount"))
                        .map(|m| m.cents().abs())
                        .unwrap_or(0)
                };
                if header_amt == 0 {
                    continue;
                }
                if exp_lines.is_empty() {
                    let exp_acc = stage_account(
                        "Operating Expense",
                        None,
                        Some(AccountSubtype::Expense),
                        "",
                        0,
                        &mut accounts_map,
                        &mut code_gen,
                    );
                    exp_lines.push(StagedQbLine {
                        account_code: exp_acc.code,
                        account_name: exp_acc.name,
                        description: memo.clone(),
                        entity_name: if payee.is_empty() {
                            None
                        } else {
                            Some(payee.clone())
                        },
                        class_name: None,
                        debit_cents: header_amt,
                        credit_cents: 0,
                    });
                }
                let mut lines = exp_lines;
                lines.push(StagedQbLine {
                    account_code: bank_acc.code,
                    account_name: bank_acc.name,
                    description: memo.clone(),
                    entity_name: if payee.is_empty() {
                        None
                    } else {
                        Some(payee.clone())
                    },
                    class_name: None,
                    debit_cents: 0,
                    credit_cents: header_amt,
                });
                let entry_number = if !ref_num.is_empty() {
                    ref_num
                } else {
                    let n = format!("CHK-XML-{:04}", auto_seq);
                    auto_seq += 1;
                    n
                };
                transactions.push(StagedQbTransaction {
                    entry_number,
                    entry_date,
                    trns_type: "CHECK".to_string(),
                    memo,
                    lines,
                    total_debit_cents: header_amt,
                    total_credit_cents: header_amt,
                    is_balanced: true,
                });
            }
        }

        let mut accounts: Vec<StagedQbAccount> = accounts_map.into_values().collect();
        accounts.sort_by(|a, b| a.code.cmp(&b.code));
        let total_debit_cents: i64 = transactions.iter().map(|t| t.total_debit_cents).sum();
        let total_credit_cents: i64 = transactions.iter().map(|t| t.total_credit_cents).sum();
        let diff = (total_debit_cents - total_credit_cents).abs();
        let all_balanced = diff == 0 && transactions.iter().all(|t| t.is_balanced);

        Ok(QbImportPreview {
            file_name: file_name.to_string(),
            detected_format: "QBXML".to_string(),
            accounts,
            entities,
            transactions,
            total_debit_cents,
            total_credit_cents,
            trial_balance_discrepancy_cents: diff,
            is_balanced: all_balanced,
            warnings,
            is_encrypted: false,
            encryption_status: "NONE".to_string(),
            encryption_cipher: None,
        })
    }

    /// Detects duplicate staged QuickBooks transactions against existing `POSTED` and `DRAFT`
    /// journal entries by `(entry_date, doc_number, debit_total_cents)` or `FITID` / memo reference.
    pub fn analyze_qb_import_duplicates(
        &self,
        preview: &QbImportPreview,
    ) -> LedgerResult<QbDuplicateReport> {
        struct ExistingEntry {
            id: String,
            entry_number: String,
            entry_date: String,
            memo: String,
            debit_total_cents: i64,
        }

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT je.id, je.entry_number, je.entry_date, je.memo,
                        COALESCE(SUM(jl.debit_cents), 0) AS debit_total_cents
                 FROM journal_entries je
                 LEFT JOIN journal_lines jl ON jl.journal_entry_id = je.id
                 WHERE je.status IN ('POSTED', 'DRAFT')
                 GROUP BY je.id, je.entry_number, je.entry_date, je.memo",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let existing: Vec<ExistingEntry> = stmt
            .query_map([], |r| {
                Ok(ExistingEntry {
                    id: r.get(0)?,
                    entry_number: r.get(1)?,
                    entry_date: r.get(2)?,
                    memo: r.get(3)?,
                    debit_total_cents: r.get(4)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        // Index bank_feed_items FITIDs that already exist / matched
        let mut bank_fitids: HashMap<String, String> = HashMap::new();
        if let Ok(mut fstmt) = self.sqlite.prepare(
            "SELECT fit_id, COALESCE(matched_journal_entry_id, id) FROM bank_feed_items",
        ) {
            if let Ok(rows) = fstmt.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for (fit_id, target_id) in rows.flatten() {
                    let key = fit_id.trim().to_lowercase();
                    if !key.is_empty() {
                        bank_fitids.insert(key, target_id);
                    }
                }
            }
        }

        let mut matches = Vec::new();

        for (staged_index, tx) in preview.transactions.iter().enumerate() {
            let amount_cents = tx.total_debit_cents.max(tx.total_credit_cents);
            let staged_doc_norm = normalize_doc_number(&tx.entry_number);
            let staged_memo_low = tx.memo.trim().to_lowercase();
            let staged_fitid = extract_fitid_token(&tx.memo).or_else(|| {
                let low = tx.entry_number.trim().to_lowercase();
                low.strip_prefix("qbo-")
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
            });

            let mut found: Option<QbDuplicateMatch> = None;

            // 1. Exact (entry_date, doc_number, debit_total_cents) match
            if !staged_doc_norm.is_empty() {
                if let Some(ex) = existing.iter().find(|ex| {
                    ex.entry_date == tx.entry_date
                        && ex.debit_total_cents == amount_cents
                        && normalize_doc_number(&ex.entry_number) == staged_doc_norm
                }) {
                    found = Some(QbDuplicateMatch {
                        staged_index,
                        doc_number: tx.entry_number.clone(),
                        entry_date: tx.entry_date.clone(),
                        amount_cents,
                        existing_entry_id: ex.id.clone(),
                        reason: "Matching entry date, document number, and amount".to_string(),
                    });
                }
            }

            // 2. FITID match against bank_feed_items or existing journal entry memo/number
            if found.is_none() {
                if let Some(ref fitid) = staged_fitid {
                    if let Some(existing_id) = bank_fitids.get(fitid) {
                        found = Some(QbDuplicateMatch {
                            staged_index,
                            doc_number: tx.entry_number.clone(),
                            entry_date: tx.entry_date.clone(),
                            amount_cents,
                            existing_entry_id: existing_id.clone(),
                            reason: format!("Matching bank feed FITID '{}'", fitid),
                        });
                    } else if let Some(ex) = existing.iter().find(|ex| {
                        ex.memo.to_lowercase().contains(fitid)
                            || ex.entry_number.to_lowercase().contains(fitid)
                    }) {
                        found = Some(QbDuplicateMatch {
                            staged_index,
                            doc_number: tx.entry_number.clone(),
                            entry_date: tx.entry_date.clone(),
                            amount_cents,
                            existing_entry_id: ex.id.clone(),
                            reason: format!("Matching FITID reference '{}'", fitid),
                        });
                    }
                }
            }

            // 3. Same date + amount + memo reference match
            if found.is_none() && staged_memo_low.len() >= 4 {
                if let Some(ex) = existing.iter().find(|ex| {
                    ex.entry_date == tx.entry_date
                        && ex.debit_total_cents == amount_cents
                        && !ex.memo.trim().is_empty()
                        && ex.memo.trim().to_lowercase() == staged_memo_low
                }) {
                    found = Some(QbDuplicateMatch {
                        staged_index,
                        doc_number: tx.entry_number.clone(),
                        entry_date: tx.entry_date.clone(),
                        amount_cents,
                        existing_entry_id: ex.id.clone(),
                        reason: "Matching entry date, amount, and memo reference".to_string(),
                    });
                }
            }

            if let Some(m) = found {
                matches.push(m);
            }
        }

        Ok(QbDuplicateReport {
            total_staged: preview.transactions.len(),
            duplicate_count: matches.len(),
            matches,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{
        ChartTemplate, NewAccountInput, NewJournalEntryInput, NewJournalLineInput,
    };

    fn setup_company() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Roundtrip Corp".to_string(),
                legal_name: "Roundtrip Corp LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();
        storage
    }

    #[test]
    fn test_account_hierarchy_and_31_char_sanitization() {
        let mut storage = setup_company();
        let parent = storage
            .create_account(NewAccountInput {
                code: "6910".to_string(),
                name: "Marketing & \"Advertising\":Global\tDept".to_string(),
                account_subtype: AccountSubtype::Expense,
                parent_id: None,
                description: "Parent expense".to_string(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .unwrap();
        let child = storage
            .create_account(NewAccountInput {
                code: "6911".to_string(),
                name: "Digital Paid Search Campaigns North America Region".to_string(),
                account_subtype: AccountSubtype::Expense,
                parent_id: Some(parent.account.id.clone()),
                description: "Sub account".to_string(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .unwrap();

        let accounts = storage.list_accounts_with_balances(true, None).unwrap();
        let full_map = build_account_full_name_map(&accounts);
        let child_full = full_map.get(&child.account.id).unwrap();
        assert!(child_full.contains(':'));
        assert!(child_full.starts_with("Marketing & \"Advertising\":Global\tDept:"));

        let clean = sanitize_qb_desktop_name("Alpha:Beta\"Gamma\tDelta\r\nEpsilon Zeta Theta", 31);
        assert!(!clean.contains([':', '"', '\t', '\r', '\n']));
        assert!(clean.chars().count() <= 31);
        assert_eq!(clean, "AlphaBetaGammaDeltaEpsilon Zeta");

        let scoped_qbj = storage
            .export_company_to_qbj(Some(QbExportScope {
                enforce_qb_name_limits: true,
                ..Default::default()
            }))
            .unwrap();
        assert!(scoped_qbj.contains("\"Header\""));
        assert!(scoped_qbj.contains("\"JournalEntries\""));

        // Verify cycle guard does not hang
        let mut cyclic = accounts.clone();
        if cyclic.len() >= 2 {
            let id0 = cyclic[0].account.id.clone();
            let id1 = cyclic[1].account.id.clone();
            cyclic[0].account.parent_id = Some(id1);
            cyclic[1].account.parent_id = Some(id0);
            let cycle_map = build_account_full_name_map(&cyclic);
            assert_eq!(cycle_map.len(), cyclic.len());
        }
    }

    #[test]
    fn test_qbj_export_and_preview_round_trip() {
        let mut storage = setup_company();
        let code_map = storage.get_account_code_to_id_map().unwrap();
        let cash_id = code_map.get("1000").unwrap().clone();
        let exp_id = code_map.get("6600").unwrap().clone();

        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("AJE-2026-01".to_string()),
                entry_date: "2026-12-15".to_string(),
                memo: "Year-end accrued rent adjusting entry".to_string(),
                post_immediately: true,
                source_type: Some("ADJUSTMENT".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: exp_id,
                        description: "Accrued rent".to_string(),
                        debit_cents: 125_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: cash_id,
                        description: "Accrued rent offset".to_string(),
                        debit_cents: 0,
                        credit_cents: 125_000,
                    },
                ],
            })
            .unwrap();

        let qbj_all = storage.export_company_to_qbj(None).unwrap();
        assert!(qbj_all.contains("\"Header\""));
        assert!(qbj_all.contains("\"JournalEntries\""));
        assert!(qbj_all.contains("\"IsAdjustment\": true"));

        let preview = storage.preview_qb_import("export.qbj", &qbj_all).unwrap();
        assert_eq!(preview.detected_format, "QBJ");
        assert!(preview.is_balanced);
        assert_eq!(preview.trial_balance_discrepancy_cents, 0);
        assert!(preview
            .transactions
            .iter()
            .any(|t| t.entry_number == "AJE-2026-01"));

        // Adjusting-only filter
        let qbj_adj = storage
            .export_company_to_qbj(Some(QbExportScope {
                adjusting_only: true,
                ..Default::default()
            }))
            .unwrap();
        let adj_preview = storage.preview_qb_import("adj.qbj", &qbj_adj).unwrap();
        assert_eq!(adj_preview.transactions.len(), 1);
        assert_eq!(adj_preview.transactions[0].entry_number, "AJE-2026-01");
    }

    #[test]
    fn test_qbxml_export_and_parse_round_trip_with_parent_ref_and_ret_tags() {
        let mut storage = setup_company();
        let code_map = storage.get_account_code_to_id_map().unwrap();
        let parent_id = code_map.get("6600").cloned();
        let sub = storage
            .create_account(NewAccountInput {
                code: "6605".to_string(),
                name: "Storage Unit".to_string(),
                account_subtype: AccountSubtype::Expense,
                parent_id,
                description: "Sub-account under Rent".to_string(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .unwrap();
        let cash_id = code_map.get("1000").unwrap().clone();
        storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: Some("JE-SUB-1".to_string()),
                entry_date: "2026-11-10".to_string(),
                memo: "Storage unit rental".to_string(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: sub.account.id,
                        description: "Monthly storage".to_string(),
                        debit_cents: 45_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: cash_id,
                        description: "Paid cash".to_string(),
                        debit_cents: 0,
                        credit_cents: 45_000,
                    },
                ],
            })
            .unwrap();

        let qbxml = storage
            .export_company_to_qbxml_scoped(Some(QbExportScope {
                date_from: Some("2026-11-01".to_string()),
                date_to: Some("2026-11-30".to_string()),
                ..Default::default()
            }))
            .unwrap();
        assert!(qbxml.contains("<?qbxml version=\"13.0\"?>"));
        assert!(qbxml.contains("<ParentRef><FullName>"));
        assert!(qbxml.contains("JE-SUB-1"));

        let preview = storage
            .parse_qbxml_preview("roundtrip.qbxml", &qbxml)
            .unwrap();
        assert_eq!(preview.detected_format, "QBXML");
        assert!(preview.is_balanced);
        assert!(preview
            .transactions
            .iter()
            .any(|t| t.entry_number == "JE-SUB-1"));
        assert!(preview
            .transactions
            .iter()
            .all(|t| t.entry_date.as_str() >= "2026-11-01"
                && t.entry_date.as_str() <= "2026-11-30"));

        // Also test *Ret tags for Invoice, Bill, and Check
        let ret_xml = r#"<?xml version="1.0"?>
        <QBXML>
          <QBXMLMsgsRs>
            <InvoiceQueryRs>
              <InvoiceRet>
                <TxnDate>2026-11-15</TxnDate>
                <RefNumber>INV-777</RefNumber>
                <CustomerRef><FullName>Acme Corp</FullName></CustomerRef>
                <Memo>Consulting</Memo>
                <InvoiceLineRet><Amount>1500.00</Amount><Desc>Work</Desc></InvoiceLineRet>
              </InvoiceRet>
            </InvoiceQueryRs>
            <BillQueryRs>
              <BillRet>
                <TxnDate>2026-11-16</TxnDate>
                <RefNumber>BILL-888</RefNumber>
                <VendorRef><FullName>Cloud Host</FullName></VendorRef>
                <Memo>Hosting</Memo>
                <ExpenseLineRet><Amount>300.00</Amount><Memo>Servers</Memo></ExpenseLineRet>
              </BillRet>
            </BillQueryRs>
            <CheckQueryRs>
              <CheckRet>
                <TxnDate>2026-11-17</TxnDate>
                <RefNumber>CHK-999</RefNumber>
                <PayeeEntityRef><FullName>Office Depot</FullName></PayeeEntityRef>
                <Memo>Supplies</Memo>
                <ExpenseLineRet><Amount>85.50</Amount><Memo>Paper</Memo></ExpenseLineRet>
              </CheckRet>
            </CheckQueryRs>
          </QBXMLMsgsRs>
        </QBXML>"#;
        let ret_preview = storage.parse_qbxml_preview("rets.qbxml", ret_xml).unwrap();
        assert!(ret_preview.is_balanced);
        assert_eq!(ret_preview.transactions.len(), 3);
    }

    #[test]
    fn test_iif_scoped_clear_flag_and_date_filter() {
        let storage = setup_company();
        let entries = storage.list_journal_entries(None, None).unwrap();
        let first_line_id = entries[0].lines[0].id.clone();
        let first_entry_date = entries[0].entry_date.clone();
        storage
            .sqlite
            .execute(
                "INSERT INTO journal_line_clearance (line_id, cleared_status, reconciliation_id, updated_at)
                 VALUES (?1, 'RECONCILED', NULL, '2026-10-31T00:00:00Z')",
                params![first_line_id],
            )
            .unwrap();

        let iif = storage
            .export_company_to_iif_scoped(Some(QbExportScope {
                date_from: Some(first_entry_date.clone()),
                date_to: Some(first_entry_date),
                ..Default::default()
            }))
            .unwrap();
        assert!(iif.contains("!TRNS\tTRNSTYPE\tDATE\tACCNT\tNAME\tCLASS\tAMOUNT\tDOCNUM\tMEMO\tCLEAR"));
        assert!(iif.contains("\tY\n"));
        assert!(iif.contains("\tN\n"));
    }

    #[test]
    fn test_duplicate_detection() {
        let storage = setup_company();
        let qbj = storage.export_company_to_qbj(None).unwrap();
        let mut preview = storage.preview_qb_import("dups.qbj", &qbj).unwrap();

        let existing_count = preview.transactions.len();
        assert!(existing_count > 0);

        // Add a brand-new non-duplicate transaction
        preview.transactions.push(StagedQbTransaction {
            entry_number: "JE-NEW-999".to_string(),
            entry_date: "2026-12-30".to_string(),
            trns_type: "GENERAL_JOURNAL".to_string(),
            memo: "Unique new transaction".to_string(),
            lines: vec![],
            total_debit_cents: 12_345,
            total_credit_cents: 12_345,
            is_balanced: true,
        });

        let report = storage.analyze_qb_import_duplicates(&preview).unwrap();
        assert_eq!(report.total_staged, existing_count + 1);
        assert_eq!(report.duplicate_count, existing_count);

        // Also test FITID detection
        let code_map = storage.get_account_code_to_id_map().unwrap();
        let cash_id = code_map.get("1000").unwrap().clone();
        storage
            .sqlite
            .execute(
                "INSERT INTO bank_feed_items (id, bank_account_id, fit_id, posted_date, payee_name, memo, amount_cents, trn_type, status, created_at)
                 VALUES ('bf-1', ?1, 'FITID12345', '2026-11-05', 'Stripe', 'Payout', 50000, 'CREDIT', 'MATCHED', '2026-11-05T00:00:00Z')",
                params![cash_id],
            )
            .unwrap();
        let fitid_preview = QbImportPreview {
            file_name: "bank.qbo".to_string(),
            detected_format: "QBO_OFX".to_string(),
            accounts: vec![],
            entities: vec![],
            transactions: vec![StagedQbTransaction {
                entry_number: "QBO-FITID12345".to_string(),
                entry_date: "2026-11-05".to_string(),
                trns_type: "DEPOSIT".to_string(),
                memo: "Stripe FITID:FITID12345".to_string(),
                lines: vec![],
                total_debit_cents: 50_000,
                total_credit_cents: 50_000,
                is_balanced: true,
            }],
            total_debit_cents: 50_000,
            total_credit_cents: 50_000,
            trial_balance_discrepancy_cents: 0,
            is_balanced: true,
            warnings: vec![],
            is_encrypted: false,
            encryption_status: "NONE".to_string(),
            encryption_cipher: None,
        };
        let fit_report = storage
            .analyze_qb_import_duplicates(&fitid_preview)
            .unwrap();
        assert_eq!(fit_report.duplicate_count, 1);
        assert!(fit_report.matches[0].reason.contains("FITID"));
    }
}
