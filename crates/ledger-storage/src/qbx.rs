use crate::{
    qbb_crypto::{decode_input_bytes, pack_qbb_container, unpack_qbb_bytes, QbbUnpackOutcome},
    InitCompanyInput, LedgerStorage,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::{NaiveDate, Utc};
use ledger_core::{
    AccountSubtype, AccountType, ChartTemplate, LedgerError, LedgerResult, Money, NewAccountInput,
    NewCatalogItemInput, NewJournalEntryInput, NewJournalLineInput, NormalBalance, ReportEngine,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StagedQbAccount {
    pub code: String,
    pub name: String,
    pub subtype: AccountSubtype,
    pub account_type: AccountType,
    pub normal_balance: NormalBalance,
    pub description: String,
    pub opening_balance_cents: i64,
    pub exists_in_ledger: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StagedQbEntity {
    pub entity_kind: String, // "CUSTOMER", "VENDOR", "ITEM", "CLASS"
    pub name: String,
    pub company_name: String,
    pub details: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StagedQbLine {
    pub account_code: String,
    pub account_name: String,
    pub description: String,
    pub entity_name: Option<String>,
    pub class_name: Option<String>,
    pub debit_cents: i64,
    pub credit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StagedQbTransaction {
    pub entry_number: String,
    pub entry_date: String,
    pub trns_type: String,
    pub memo: String,
    pub lines: Vec<StagedQbLine>,
    pub total_debit_cents: i64,
    pub total_credit_cents: i64,
    pub is_balanced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QbImportPreview {
    pub file_name: String,
    pub detected_format: String, // "IIF", "QBO_OFX", "QBJ", "QB_CSV", "QBB_QBW", "QBB_ENCRYPTED"
    pub accounts: Vec<StagedQbAccount>,
    pub entities: Vec<StagedQbEntity>,
    pub transactions: Vec<StagedQbTransaction>,
    pub total_debit_cents: i64,
    pub total_credit_cents: i64,
    pub trial_balance_discrepancy_cents: i64,
    pub is_balanced: bool,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub is_encrypted: bool,
    #[serde(default)]
    pub encryption_status: String, // "NONE", "UNLOCKED", "PASSWORD_REQUIRED", "INVALID_PASSWORD"
    #[serde(default)]
    pub encryption_cipher: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QbImportCommitResult {
    pub imported_accounts: usize,
    pub imported_entities: usize,
    pub imported_transactions: usize,
    pub trial_balance_total_debits_cents: i64,
    pub trial_balance_total_credits_cents: i64,
    pub is_trial_balance_verified: bool,
}

fn map_qb_accnttype(qb_type: &str) -> AccountSubtype {
    match qb_type.trim().to_uppercase().as_str() {
        "BANK" | "CHECKING" | "SAVINGS" => AccountSubtype::Bank,
        "AR" | "ACCOUNTS RECEIVABLE" => AccountSubtype::AccountsReceivable,
        "OCASSET" | "OTHER CURRENT ASSET" => AccountSubtype::OtherCurrentAsset,
        "INV" | "INVENTORY" | "INVENTORY ASSET" => AccountSubtype::Inventory,
        "FIXASSET" | "FIXED ASSET" => AccountSubtype::FixedAsset,
        "OASSET" | "OTHER ASSET" => AccountSubtype::OtherAsset,
        "AP" | "ACCOUNTS PAYABLE" => AccountSubtype::AccountsPayable,
        "CCARD" | "CREDIT CARD" => AccountSubtype::CreditCard,
        "OCLIAB" | "OTHER CURRENT LIABILITY" => AccountSubtype::OtherCurrentLiability,
        "LTLIAB" | "LONG TERM LIABILITY" => AccountSubtype::LongTermLiability,
        "EQUITY" | "OWNERS EQUITY" => AccountSubtype::OwnersEquity,
        "RET EARNINGS" | "RETAINED EARNINGS" => AccountSubtype::RetainedEarnings,
        "INC" | "INCOME" | "REVENUE" => AccountSubtype::Income,
        "EXINC" | "OTHER INCOME" => AccountSubtype::OtherIncome,
        "COGS" | "COST OF GOODS SOLD" => AccountSubtype::CostOfGoodsSold,
        "EXP" | "EXPENSE" => AccountSubtype::Expense,
        "EXEXP" | "OTHER EXPENSE" => AccountSubtype::OtherExpense,
        _ => AccountSubtype::Expense,
    }
}

fn infer_subtype_from_name(name: &str) -> AccountSubtype {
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
    } else if lower.contains("equity") || lower.contains("capital") || lower.contains("draw") || lower.contains("distribution") {
        AccountSubtype::OwnersEquity
    } else if lower.contains("revenue") || lower.contains("sales") || lower.contains("income") || lower.contains("consulting") || lower.contains("retainer") {
        AccountSubtype::Income
    } else if lower.contains("cogs") || lower.contains("cost of goods") || lower.contains("freight") {
        AccountSubtype::CostOfGoodsSold
    } else {
        AccountSubtype::Expense
    }
}

fn parse_qb_date(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return "2026-10-01".to_string();
    }
    if NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() {
        return s.to_string();
    }
    for fmt in ["%m/%d/%Y", "%m/%d/%y", "%m-%d-%Y", "%Y%m%d"] {
        if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
            return d.format("%Y-%m-%d").to_string();
        }
    }
    // OFX date format e.g. 20261015120000[-5:EST]
    if s.len() >= 8 && s.chars().take(8).all(|c| c.is_ascii_digit()) {
        if let Ok(d) = NaiveDate::parse_from_str(&s[0..8], "%Y%m%d") {
            return d.format("%Y-%m-%d").to_string();
        }
    }
    "2026-10-01".to_string()
}

struct CodeGenerator {
    used_codes: HashSet<String>,
    next_by_prefix: HashMap<u32, u32>,
}

impl CodeGenerator {
    fn new(existing_codes: HashSet<String>) -> Self {
        let mut next_by_prefix = HashMap::new();
        next_by_prefix.insert(1000, 1010);
        next_by_prefix.insert(2000, 2010);
        next_by_prefix.insert(3000, 3010);
        next_by_prefix.insert(4000, 4010);
        next_by_prefix.insert(5000, 5010);
        next_by_prefix.insert(6000, 6010);
        Self {
            used_codes: existing_codes,
            next_by_prefix,
        }
    }

    fn assign_code(&mut self, explicit_code: Option<&str>, subtype: AccountSubtype) -> String {
        if let Some(c) = explicit_code {
            let trimmed = c.trim();
            if !trimmed.is_empty() && !self.used_codes.contains(trimmed) {
                self.used_codes.insert(trimmed.to_string());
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

        let counter = self.next_by_prefix.entry(base).or_insert(base + 10);
        loop {
            let candidate = counter.to_string();
            *counter += 10;
            if !self.used_codes.contains(&candidate) {
                self.used_codes.insert(candidate.clone());
                return candidate;
            }
        }
    }
}

fn decode_prefixed_base64(content: &str, prefix: &str) -> Vec<u8> {
    let trimmed = content.trim();
    if let Some(b64) = trimmed.strip_prefix(prefix) {
        if let Ok(bytes) = BASE64.decode(b64.trim()) {
            return bytes;
        }
    }
    if let Ok(bytes) = BASE64.decode(trimmed) {
        if bytes.starts_with(b"PK") {
            return bytes;
        }
    }
    decode_input_bytes(content)
}

impl LedgerStorage {
    /// Parses a QuickBooks file (.iif, .qbo/.ofx/.qfx, .qbj, .csv, or .qbb/.qbw) into an interactive staging preview.
    pub fn preview_qb_import(
        &self,
        file_name: &str,
        content: &str,
    ) -> LedgerResult<QbImportPreview> {
        self.preview_qb_import_with_password(file_name, content, None)
    }

    /// Parses a QuickBooks file (.iif, .qbo/.ofx/.qfx, .qbj, .csv, or encrypted/unencrypted .qbb/.qbw)
    /// into an interactive staging preview, unlocking encrypted `.qbb` containers with `password`.
    pub fn preview_qb_import_with_password(
        &self,
        file_name: &str,
        content: &str,
        password: Option<&str>,
    ) -> LedgerResult<QbImportPreview> {
        let existing_accounts = self.list_accounts_with_balances(true, None)?;
        let mut existing_by_name: HashMap<String, (String, AccountSubtype)> = HashMap::new();
        let mut existing_by_code: HashMap<String, (String, AccountSubtype)> = HashMap::new();
        let mut used_codes: HashSet<String> = HashSet::new();

        for acc in &existing_accounts {
            let lower = acc.account.name.to_lowercase();
            existing_by_name.insert(
                lower.clone(),
                (acc.account.code.clone(), acc.account.account_subtype),
            );
            if lower == "accounts receivable (a/r)" {
                existing_by_name.insert(
                    "accounts receivable".to_string(),
                    (acc.account.code.clone(), acc.account.account_subtype),
                );
            } else if lower == "accounts payable (a/p)" {
                existing_by_name.insert(
                    "accounts payable".to_string(),
                    (acc.account.code.clone(), acc.account.account_subtype),
                );
            }
            existing_by_code.insert(
                acc.account.code.clone(),
                (acc.account.name.clone(), acc.account.account_subtype),
            );
            used_codes.insert(acc.account.code.clone());
        }

        let lower_name = file_name.trim().to_lowercase();
        let trimmed_content = content.trim();

        if lower_name.ends_with(".qbb")
            || lower_name.ends_with(".qbw")
            || trimmed_content.starts_with("QBB_BASE64:")
        {
            self.parse_qbb_qbw_preview(
                file_name,
                content,
                password,
                &existing_by_name,
                &existing_by_code,
                used_codes,
            )
        } else if lower_name.ends_with(".zip") || trimmed_content.starts_with("ZIP_BASE64:") {
            let bytes = decode_prefixed_base64(content, "ZIP_BASE64:");
            self.parse_qbo_zip_preview(file_name, &bytes)
        } else if lower_name.ends_with(".xlsx") || trimmed_content.starts_with("XLSX_BASE64:") {
            let bytes = decode_prefixed_base64(content, "XLSX_BASE64:");
            self.parse_xlsx_preview(file_name, &bytes)
        } else if lower_name.ends_with(".iif")
            || trimmed_content.starts_with("!ACCNT")
            || trimmed_content.starts_with("!TRNS")
            || trimmed_content.starts_with("!HDR")
        {
            self.parse_iif_preview(
                file_name,
                content,
                &existing_by_name,
                &existing_by_code,
                used_codes,
            )
        } else if lower_name.ends_with(".qbo")
            || lower_name.ends_with(".ofx")
            || lower_name.ends_with(".qfx")
            || trimmed_content.contains("<OFX>")
            || trimmed_content.contains("<STMTTRN>")
        {
            self.parse_qbo_ofx_preview(
                file_name,
                content,
                &existing_by_name,
                &existing_by_code,
                used_codes,
            )
        } else if lower_name.ends_with(".qbxml")
            || trimmed_content.starts_with("<?xml")
            || trimmed_content.starts_with("<QBXML")
        {
            self.parse_qbxml_preview(file_name, content)
        } else if lower_name.ends_with(".qbj") || trimmed_content.starts_with('{') {
            self.parse_qbj_preview(
                file_name,
                content,
                &existing_by_name,
                &existing_by_code,
                used_codes,
            )
        } else {
            self.parse_csv_preview(
                file_name,
                content,
                &existing_by_name,
                &existing_by_code,
                used_codes,
            )
        }
    }

    fn parse_iif_preview(
        &self,
        file_name: &str,
        content: &str,
        existing_by_name: &HashMap<String, (String, AccountSubtype)>,
        existing_by_code: &HashMap<String, (String, AccountSubtype)>,
        used_codes: HashSet<String>,
    ) -> LedgerResult<QbImportPreview> {
        let mut code_gen = CodeGenerator::new(used_codes);
        let mut accounts_map: HashMap<String, StagedQbAccount> = HashMap::new();
        let mut entities: Vec<StagedQbEntity> = Vec::new();
        let mut transactions: Vec<StagedQbTransaction> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();

        let mut accnt_cols: Vec<String> = Vec::new();
        let mut cust_cols: Vec<String> = Vec::new();
        let mut vend_cols: Vec<String> = Vec::new();
        let mut item_cols: Vec<String> = Vec::new();
        let mut class_cols: Vec<String> = Vec::new();
        let mut trns_cols: Vec<String> = Vec::new();
        let mut spl_cols: Vec<String> = Vec::new();

        let mut current_trns: Option<StagedQbTransaction> = None;
        let mut auto_je_seq = 1usize;

        for raw_line in content.lines() {
            let line = raw_line.trim_end_matches(['\r', '\n']);
            if line.trim().is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let tag = fields[0].trim().to_uppercase();

            match tag.as_str() {
                "!ACCNT" => {
                    accnt_cols = fields.iter().map(|s| s.trim().to_uppercase()).collect();
                }
                "!CUST" => {
                    cust_cols = fields.iter().map(|s| s.trim().to_uppercase()).collect();
                }
                "!VEND" => {
                    vend_cols = fields.iter().map(|s| s.trim().to_uppercase()).collect();
                }
                "!INVITEM" => {
                    item_cols = fields.iter().map(|s| s.trim().to_uppercase()).collect();
                }
                "!CLASS" => {
                    class_cols = fields.iter().map(|s| s.trim().to_uppercase()).collect();
                }
                "!TRNS" => {
                    trns_cols = fields.iter().map(|s| s.trim().to_uppercase()).collect();
                }
                "!SPL" => {
                    spl_cols = fields.iter().map(|s| s.trim().to_uppercase()).collect();
                }
                "ACCNT" => {
                    let get_f = |col: &str| -> String {
                        accnt_cols
                            .iter()
                            .position(|c| c == col)
                            .and_then(|i| fields.get(i))
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default()
                    };
                    let name = get_f("NAME");
                    if name.is_empty() {
                        continue;
                    }
                    let qb_type = get_f("ACCNTTYPE");
                    let accnum = get_f("ACCNUM");
                    let desc = get_f("DESC");
                    let subtype = if !qb_type.is_empty() {
                        map_qb_accnttype(&qb_type)
                    } else {
                        infer_subtype_from_name(&name)
                    };
                    let acc_type = subtype.account_type();
                    let normal_balance = acc_type.normal_balance();

                    let (code, exists) = if let Some((existing_code, _)) =
                        existing_by_name.get(&name.to_lowercase())
                    {
                        (existing_code.clone(), true)
                    } else if !accnum.is_empty()
                        && existing_by_code
                            .get(&accnum)
                            .map(|(_, ex_sub)| *ex_sub == subtype)
                            .unwrap_or(false)
                        && !accounts_map.values().any(|a| a.code == accnum)
                    {
                        (accnum, true)
                    } else {
                        (
                            code_gen.assign_code(
                                if accnum.is_empty() {
                                    None
                                } else {
                                    Some(accnum.as_str())
                                },
                                subtype,
                            ),
                            false,
                        )
                    };

                    accounts_map.insert(
                        name.to_lowercase(),
                        StagedQbAccount {
                            code,
                            name,
                            subtype,
                            account_type: acc_type,
                            normal_balance,
                            description: desc,
                            opening_balance_cents: 0,
                            exists_in_ledger: exists,
                        },
                    );
                }
                "CUST" => {
                    let get_f = |col: &str| -> String {
                        cust_cols
                            .iter()
                            .position(|c| c == col)
                            .and_then(|i| fields.get(i))
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default()
                    };
                    let name = get_f("NAME");
                    if !name.is_empty() {
                        entities.push(StagedQbEntity {
                            entity_kind: "CUSTOMER".to_string(),
                            name,
                            company_name: get_f("COMPANYNAME"),
                            details: get_f("BADDR1"),
                        });
                    }
                }
                "VEND" => {
                    let get_f = |col: &str| -> String {
                        vend_cols
                            .iter()
                            .position(|c| c == col)
                            .and_then(|i| fields.get(i))
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default()
                    };
                    let name = get_f("NAME");
                    if !name.is_empty() {
                        entities.push(StagedQbEntity {
                            entity_kind: "VENDOR".to_string(),
                            name,
                            company_name: get_f("COMPANYNAME"),
                            details: get_f("ADDR1"),
                        });
                    }
                }
                "INVITEM" => {
                    let get_f = |col: &str| -> String {
                        item_cols
                            .iter()
                            .position(|c| c == col)
                            .and_then(|i| fields.get(i))
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default()
                    };
                    let name = get_f("NAME");
                    if !name.is_empty() {
                        let desc = get_f("DESC");
                        let price = get_f("PRICE");
                        let cost = get_f("COST");
                        let qoh = get_f("QOH");
                        let mut details = if !price.is_empty() && !desc.is_empty() {
                            format!("{} | ${}", desc, price)
                        } else if !price.is_empty() {
                            format!("${}", price)
                        } else {
                            desc
                        };
                        if !cost.is_empty() {
                            details.push_str(&format!(" | COST:${}", cost));
                        }
                        if !qoh.is_empty() {
                            details.push_str(&format!(" | QOH:{}", qoh));
                        }
                        entities.push(StagedQbEntity {
                            entity_kind: "ITEM".to_string(),
                            name,
                            company_name: get_f("INVITEMTYPE"),
                            details,
                        });
                    }
                }
                "CLASS" => {
                    let get_f = |col: &str| -> String {
                        class_cols
                            .iter()
                            .position(|c| c == col)
                            .and_then(|i| fields.get(i))
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default()
                    };
                    let name = get_f("NAME");
                    if !name.is_empty() {
                        entities.push(StagedQbEntity {
                            entity_kind: "CLASS".to_string(),
                            name,
                            company_name: String::new(),
                            details: "QuickBooks Class".to_string(),
                        });
                    }
                }
                "TRNS" => {
                    if let Some(prev) = current_trns.take() {
                        transactions.push(prev);
                    }
                    let get_f = |col: &str| -> String {
                        trns_cols
                            .iter()
                            .position(|c| c == col)
                            .and_then(|i| fields.get(i))
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default()
                    };
                    let trns_type = {
                        let t = get_f("TRNSTYPE");
                        if t.is_empty() {
                            "GENERAL_JOURNAL".to_string()
                        } else {
                            t
                        }
                    };
                    let date = parse_qb_date(&get_f("DATE"));
                    let accnt_name = get_f("ACCNT");
                    let name_entity = get_f("NAME");
                    let class_name = get_f("CLASS");
                    let amount_cents = Money::parse_decimal(&get_f("AMOUNT"))
                        .map(|m| m.cents())
                        .unwrap_or(0);
                    let docnum = get_f("DOCNUM");
                    let memo = get_f("MEMO");

                    let entry_number = if !docnum.is_empty() {
                        format!("QB-{}", docnum)
                    } else {
                        let n = format!("QB-{:04}", auto_je_seq);
                        auto_je_seq += 1;
                        n
                    };

                    let mut tx = StagedQbTransaction {
                        entry_number,
                        entry_date: date,
                        trns_type,
                        memo: if memo.is_empty() {
                            name_entity.clone()
                        } else {
                            memo.clone()
                        },
                        lines: Vec::new(),
                        total_debit_cents: 0,
                        total_credit_cents: 0,
                        is_balanced: false,
                    };

                    if !accnt_name.is_empty() && amount_cents != 0 {
                        let acc_info = Self::resolve_or_stage_account(
                            &accnt_name,
                            None,
                            &mut accounts_map,
                            existing_by_name,
                            existing_by_code,
                            &mut code_gen,
                        );
                        let (dr, cr) = if amount_cents > 0 {
                            (amount_cents, 0)
                        } else {
                            (0, amount_cents.abs())
                        };
                        tx.lines.push(StagedQbLine {
                            account_code: acc_info.code,
                            account_name: acc_info.name,
                            description: if memo.is_empty() {
                                name_entity.clone()
                            } else {
                                memo
                            },
                            entity_name: if name_entity.is_empty() {
                                None
                            } else {
                                Some(name_entity)
                            },
                            class_name: if class_name.is_empty() {
                                None
                            } else {
                                Some(class_name)
                            },
                            debit_cents: dr,
                            credit_cents: cr,
                        });
                    }
                    current_trns = Some(tx);
                }
                "SPL" => {
                    let get_f = |col: &str| -> String {
                        spl_cols
                            .iter()
                            .position(|c| c == col)
                            .and_then(|i| fields.get(i))
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default()
                    };
                    let accnt_name = get_f("ACCNT");
                    let name_entity = get_f("NAME");
                    let class_name = get_f("CLASS");
                    let memo = get_f("MEMO");
                    let amount_cents = Money::parse_decimal(&get_f("AMOUNT"))
                        .map(|m| m.cents())
                        .unwrap_or(0);

                    if let Some(ref mut tx) = current_trns {
                        if !accnt_name.is_empty() && amount_cents != 0 {
                            let acc_info = Self::resolve_or_stage_account(
                                &accnt_name,
                                None,
                                &mut accounts_map,
                                existing_by_name,
                                existing_by_code,
                                &mut code_gen,
                            );
                            let (dr, cr) = if amount_cents > 0 {
                                (amount_cents, 0)
                            } else {
                                (0, amount_cents.abs())
                            };
                            tx.lines.push(StagedQbLine {
                                account_code: acc_info.code,
                                account_name: acc_info.name,
                                description: if memo.is_empty() {
                                    tx.memo.clone()
                                } else {
                                    memo
                                },
                                entity_name: if name_entity.is_empty() {
                                    None
                                } else {
                                    Some(name_entity)
                                },
                                class_name: if class_name.is_empty() {
                                    None
                                } else {
                                    Some(class_name)
                                },
                                debit_cents: dr,
                                credit_cents: cr,
                            });
                        }
                    }
                }
                "ENDTRNS" => {
                    if let Some(mut tx) = current_trns.take() {
                        tx.total_debit_cents = tx.lines.iter().map(|l| l.debit_cents).sum();
                        tx.total_credit_cents = tx.lines.iter().map(|l| l.credit_cents).sum();
                        tx.is_balanced = tx.lines.len() >= 2
                            && tx.total_debit_cents > 0
                            && tx.total_debit_cents == tx.total_credit_cents;
                        if !tx.is_balanced {
                            warnings.push(format!(
                                "Transaction {} Debits ({}) != Credits ({})",
                                tx.entry_number, tx.total_debit_cents, tx.total_credit_cents
                            ));
                        }
                        transactions.push(tx);
                    }
                }
                _ => {}
            }
        }

        if let Some(mut tx) = current_trns.take() {
            tx.total_debit_cents = tx.lines.iter().map(|l| l.debit_cents).sum();
            tx.total_credit_cents = tx.lines.iter().map(|l| l.credit_cents).sum();
            tx.is_balanced = tx.lines.len() >= 2
                && tx.total_debit_cents > 0
                && tx.total_debit_cents == tx.total_credit_cents;
            transactions.push(tx);
        }

        let mut accounts: Vec<StagedQbAccount> = accounts_map.into_values().collect();
        accounts.sort_by(|a, b| a.code.cmp(&b.code));

        let total_debit_cents: i64 = transactions.iter().map(|t| t.total_debit_cents).sum();
        let total_credit_cents: i64 = transactions.iter().map(|t| t.total_credit_cents).sum();
        let diff = (total_debit_cents - total_credit_cents).abs();

        Ok(QbImportPreview {
            file_name: file_name.to_string(),
            detected_format: "IIF".to_string(),
            accounts,
            entities,
            transactions,
            total_debit_cents,
            total_credit_cents,
            trial_balance_discrepancy_cents: diff,
            is_balanced: diff == 0,
            warnings,
            is_encrypted: false,
            encryption_status: "NONE".to_string(),
            encryption_cipher: None,
        })
    }

    fn parse_qbo_ofx_preview(
        &self,
        file_name: &str,
        content: &str,
        existing_by_name: &HashMap<String, (String, AccountSubtype)>,
        existing_by_code: &HashMap<String, (String, AccountSubtype)>,
        used_codes: HashSet<String>,
    ) -> LedgerResult<QbImportPreview> {
        let mut code_gen = CodeGenerator::new(used_codes);
        let mut accounts_map: HashMap<String, StagedQbAccount> = HashMap::new();
        let mut transactions = Vec::new();
        let mut entities = Vec::new();
        let mut seen_payees = HashSet::new();

        let bank_acc = Self::resolve_or_stage_account(
            "Operating Checking",
            Some(AccountSubtype::Bank),
            &mut accounts_map,
            existing_by_name,
            existing_by_code,
            &mut code_gen,
        );

        // Extract <STMTTRN> ... </STMTTRN> blocks
        let mut seq = 1usize;
        for block in content.split("<STMTTRN>").skip(1) {
            let end_idx = block.find("</STMTTRN>").unwrap_or(block.len());
            let inner = &block[..end_idx];

            let extract_tag = |tag: &str| -> String {
                let open = format!("<{}>", tag);
                if let Some(pos) = inner.find(&open) {
                    let rest = &inner[pos + open.len()..];
                    let end = rest
                        .find(['<', '\r', '\n'])
                        .unwrap_or(rest.len());
                    rest[..end].trim().to_string()
                } else {
                    String::new()
                }
            };

            let dt_posted = parse_qb_date(&extract_tag("DTPOSTED"));
            let trn_amt = Money::parse_decimal(&extract_tag("TRNAMT"))
                .map(|m| m.cents())
                .unwrap_or(0);
            if trn_amt == 0 {
                continue;
            }
            let fitid = extract_tag("FITID");
            let payee = extract_tag("NAME");
            let memo = extract_tag("MEMO");

            if !payee.is_empty() && seen_payees.insert(payee.clone()) {
                entities.push(StagedQbEntity {
                    entity_kind: if trn_amt > 0 {
                        "CUSTOMER".to_string()
                    } else {
                        "VENDOR".to_string()
                    },
                    name: payee.clone(),
                    company_name: payee.clone(),
                    details: "Imported from QBO/OFX Web Connect".to_string(),
                });
            }

            let offset_name = if trn_amt > 0 {
                "Service & Consulting Revenue"
            } else if payee.to_lowercase().contains("aws")
                || payee.to_lowercase().contains("github")
                || payee.to_lowercase().contains("cloud")
            {
                "Software & Cloud Subscriptions"
            } else if payee.to_lowercase().contains("rent")
                || payee.to_lowercase().contains("properties")
            {
                "Rent & Lease"
            } else {
                "Office Supplies & Postage"
            };

            let offset_subtype = if trn_amt > 0 {
                AccountSubtype::Income
            } else {
                AccountSubtype::Expense
            };

            let offset_acc = Self::resolve_or_stage_account(
                offset_name,
                Some(offset_subtype),
                &mut accounts_map,
                existing_by_name,
                existing_by_code,
                &mut code_gen,
            );

            let abs_amt = trn_amt.abs();
            let (bank_dr, bank_cr, off_dr, off_cr) = if trn_amt > 0 {
                (abs_amt, 0, 0, abs_amt)
            } else {
                (0, abs_amt, abs_amt, 0)
            };

            let entry_number = if !fitid.is_empty() {
                format!("QBO-{}", &fitid[..fitid.len().min(8)])
            } else {
                let s = format!("QBO-{:04}", seq);
                seq += 1;
                s
            };

            let full_memo = if memo.is_empty() {
                payee.clone()
            } else if payee.is_empty() {
                memo
            } else {
                format!("{} — {}", payee, memo)
            };

            transactions.push(StagedQbTransaction {
                entry_number,
                entry_date: dt_posted,
                trns_type: if trn_amt > 0 {
                    "DEPOSIT".to_string()
                } else {
                    "CHECK".to_string()
                },
                memo: full_memo.clone(),
                lines: vec![
                    StagedQbLine {
                        account_code: bank_acc.code.clone(),
                        account_name: bank_acc.name.clone(),
                        description: full_memo.clone(),
                        entity_name: if payee.is_empty() {
                            None
                        } else {
                            Some(payee.clone())
                        },
                        class_name: None,
                        debit_cents: bank_dr,
                        credit_cents: bank_cr,
                    },
                    StagedQbLine {
                        account_code: offset_acc.code,
                        account_name: offset_acc.name,
                        description: full_memo,
                        entity_name: if payee.is_empty() { None } else { Some(payee) },
                        class_name: None,
                        debit_cents: off_dr,
                        credit_cents: off_cr,
                    },
                ],
                total_debit_cents: abs_amt,
                total_credit_cents: abs_amt,
                is_balanced: true,
            });
        }

        let mut accounts: Vec<StagedQbAccount> = accounts_map.into_values().collect();
        accounts.sort_by(|a, b| a.code.cmp(&b.code));
        let total_debit_cents: i64 = transactions.iter().map(|t| t.total_debit_cents).sum();
        let total_credit_cents: i64 = transactions.iter().map(|t| t.total_credit_cents).sum();

        Ok(QbImportPreview {
            file_name: file_name.to_string(),
            detected_format: "QBO_OFX".to_string(),
            accounts,
            entities,
            transactions,
            total_debit_cents,
            total_credit_cents,
            trial_balance_discrepancy_cents: 0,
            is_balanced: true,
            warnings: Vec::new(),
            is_encrypted: false,
            encryption_status: "NONE".to_string(),
            encryption_cipher: None,
        })
    }

    fn parse_qbj_preview(
        &self,
        file_name: &str,
        content: &str,
        existing_by_name: &HashMap<String, (String, AccountSubtype)>,
        existing_by_code: &HashMap<String, (String, AccountSubtype)>,
        used_codes: HashSet<String>,
    ) -> LedgerResult<QbImportPreview> {
        #[derive(Deserialize)]
        struct QbjLine {
            account_name: String,
            #[serde(default)]
            account_code: String,
            #[serde(default)]
            description: String,
            #[serde(default)]
            debit_cents: i64,
            #[serde(default)]
            credit_cents: i64,
        }
        #[derive(Deserialize)]
        struct QbjEntry {
            entry_number: String,
            entry_date: String,
            memo: String,
            lines: Vec<QbjLine>,
        }
        #[derive(Deserialize)]
        struct QbjRoot {
            entries: Vec<QbjEntry>,
        }

        let parsed: QbjRoot = serde_json::from_str(content).map_err(|e| {
            LedgerError::Validation(format!("Invalid QBJ JSON structure: {}", e))
        })?;

        let mut code_gen = CodeGenerator::new(used_codes);
        let mut accounts_map: HashMap<String, StagedQbAccount> = HashMap::new();
        let mut transactions = Vec::new();

        for je in parsed.entries {
            let mut staged_lines = Vec::new();
            for l in je.lines {
                let acc = Self::resolve_or_stage_account_with_code(
                    &l.account_name,
                    if l.account_code.is_empty() {
                        None
                    } else {
                        Some(l.account_code.as_str())
                    },
                    None,
                    &mut accounts_map,
                    existing_by_name,
                    existing_by_code,
                    &mut code_gen,
                );
                staged_lines.push(StagedQbLine {
                    account_code: acc.code,
                    account_name: acc.name,
                    description: l.description,
                    entity_name: None,
                    class_name: None,
                    debit_cents: l.debit_cents,
                    credit_cents: l.credit_cents,
                });
            }
            let dr: i64 = staged_lines.iter().map(|l| l.debit_cents).sum();
            let cr: i64 = staged_lines.iter().map(|l| l.credit_cents).sum();
            transactions.push(StagedQbTransaction {
                entry_number: je.entry_number,
                entry_date: parse_qb_date(&je.entry_date),
                trns_type: "GENERAL_JOURNAL".to_string(),
                memo: je.memo,
                lines: staged_lines,
                total_debit_cents: dr,
                total_credit_cents: cr,
                is_balanced: dr > 0 && dr == cr,
            });
        }

        let mut accounts: Vec<StagedQbAccount> = accounts_map.into_values().collect();
        accounts.sort_by(|a, b| a.code.cmp(&b.code));
        let total_debit_cents: i64 = transactions.iter().map(|t| t.total_debit_cents).sum();
        let total_credit_cents: i64 = transactions.iter().map(|t| t.total_credit_cents).sum();
        let diff = (total_debit_cents - total_credit_cents).abs();

        Ok(QbImportPreview {
            file_name: file_name.to_string(),
            detected_format: "QBJ".to_string(),
            accounts,
            entities: Vec::new(),
            transactions,
            total_debit_cents,
            total_credit_cents,
            trial_balance_discrepancy_cents: diff,
            is_balanced: diff == 0,
            warnings: Vec::new(),
            is_encrypted: false,
            encryption_status: "NONE".to_string(),
            encryption_cipher: None,
        })
    }

    fn parse_csv_preview(
        &self,
        file_name: &str,
        content: &str,
        existing_by_name: &HashMap<String, (String, AccountSubtype)>,
        existing_by_code: &HashMap<String, (String, AccountSubtype)>,
        used_codes: HashSet<String>,
    ) -> LedgerResult<QbImportPreview> {
        let mut code_gen = CodeGenerator::new(used_codes);
        let mut accounts_map: HashMap<String, StagedQbAccount> = HashMap::new();
        let mut by_entry_num: HashMap<String, StagedQbTransaction> = HashMap::new();
        let mut entry_order: Vec<String> = Vec::new();

        for (idx, raw_line) in content.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let cols: Vec<String> = line
                .split(',')
                .map(|c| c.trim().trim_matches('"').to_string())
                .collect();
            if idx == 0 && cols.iter().any(|c| c.to_lowercase().contains("account") || c.to_lowercase().contains("date")) {
                continue;
            }
            // Expected columns: EntryNumber, Date, AccountName, Memo, Debit, Credit
            if cols.len() >= 6 {
                let entry_num = if cols[0].is_empty() {
                    format!("CSV-{:04}", idx)
                } else {
                    cols[0].clone()
                };
                let date = parse_qb_date(&cols[1]);
                let acc_name = &cols[2];
                let memo = &cols[3];
                let dr = Money::parse_decimal(&cols[4]).map(|m| m.cents()).unwrap_or(0);
                let cr = Money::parse_decimal(&cols[5]).map(|m| m.cents()).unwrap_or(0);
                if acc_name.is_empty() || (dr == 0 && cr == 0) {
                    continue;
                }
                let acc = Self::resolve_or_stage_account(
                    acc_name,
                    None,
                    &mut accounts_map,
                    existing_by_name,
                    existing_by_code,
                    &mut code_gen,
                );
                let tx = by_entry_num.entry(entry_num.clone()).or_insert_with(|| {
                    entry_order.push(entry_num.clone());
                    StagedQbTransaction {
                        entry_number: entry_num,
                        entry_date: date,
                        trns_type: "GENERAL_JOURNAL".to_string(),
                        memo: memo.clone(),
                        lines: Vec::new(),
                        total_debit_cents: 0,
                        total_credit_cents: 0,
                        is_balanced: false,
                    }
                });
                tx.lines.push(StagedQbLine {
                    account_code: acc.code,
                    account_name: acc.name,
                    description: memo.clone(),
                    entity_name: None,
                    class_name: None,
                    debit_cents: dr,
                    credit_cents: cr,
                });
            }
        }

        let mut transactions = Vec::new();
        for num in entry_order {
            if let Some(mut tx) = by_entry_num.remove(&num) {
                tx.total_debit_cents = tx.lines.iter().map(|l| l.debit_cents).sum();
                tx.total_credit_cents = tx.lines.iter().map(|l| l.credit_cents).sum();
                tx.is_balanced = tx.lines.len() >= 2
                    && tx.total_debit_cents > 0
                    && tx.total_debit_cents == tx.total_credit_cents;
                transactions.push(tx);
            }
        }

        let mut accounts: Vec<StagedQbAccount> = accounts_map.into_values().collect();
        accounts.sort_by(|a, b| a.code.cmp(&b.code));
        let total_debit_cents: i64 = transactions.iter().map(|t| t.total_debit_cents).sum();
        let total_credit_cents: i64 = transactions.iter().map(|t| t.total_credit_cents).sum();
        let diff = (total_debit_cents - total_credit_cents).abs();

        Ok(QbImportPreview {
            file_name: file_name.to_string(),
            detected_format: "QB_CSV".to_string(),
            accounts,
            entities: Vec::new(),
            transactions,
            total_debit_cents,
            total_credit_cents,
            trial_balance_discrepancy_cents: diff,
            is_balanced: diff == 0,
            warnings: Vec::new(),
            is_encrypted: false,
            encryption_status: "NONE".to_string(),
            encryption_cipher: None,
        })
    }

    fn parse_qbb_qbw_preview(
        &self,
        file_name: &str,
        content: &str,
        password: Option<&str>,
        existing_by_name: &HashMap<String, (String, AccountSubtype)>,
        existing_by_code: &HashMap<String, (String, AccountSubtype)>,
        used_codes: HashSet<String>,
    ) -> LedgerResult<QbImportPreview> {
        let raw_bytes = decode_input_bytes(content);
        match unpack_qbb_bytes(&raw_bytes, password) {
            QbbUnpackOutcome::PasswordRequired {
                container_summary,
                cipher_name,
            } => Ok(QbImportPreview {
                file_name: file_name.to_string(),
                detected_format: "QBB_ENCRYPTED".to_string(),
                accounts: Vec::new(),
                entities: Vec::new(),
                transactions: Vec::new(),
                total_debit_cents: 0,
                total_credit_cents: 0,
                trial_balance_discrepancy_cents: 0,
                is_balanced: true,
                warnings: vec![
                    format!(
                        "Encrypted QuickBooks Backup (.QBB) detected: {} [Cipher: {}].",
                        container_summary, cipher_name
                    ),
                    "Enter the QuickBooks Backup Password / Decryption Key above and click 'Unlock & Decrypt .QBB' to decrypt and stage all lists and transactions.".to_string(),
                ],
                is_encrypted: true,
                encryption_status: "PASSWORD_REQUIRED".to_string(),
                encryption_cipher: Some(cipher_name),
            }),
            QbbUnpackOutcome::InvalidPassword {
                container_summary,
                cipher_name,
            } => Ok(QbImportPreview {
                file_name: file_name.to_string(),
                detected_format: "QBB_ENCRYPTED".to_string(),
                accounts: Vec::new(),
                entities: Vec::new(),
                transactions: Vec::new(),
                total_debit_cents: 0,
                total_credit_cents: 0,
                trial_balance_discrepancy_cents: 0,
                is_balanced: true,
                warnings: vec![
                    format!(
                        "Decryption authentication failed for {}: the supplied backup password did not match the HMAC-SHA256 verification tag [{}].",
                        container_summary, cipher_name
                    ),
                    "Please check your QuickBooks Backup Password and try again.".to_string(),
                ],
                is_encrypted: true,
                encryption_status: "INVALID_PASSWORD".to_string(),
                encryption_cipher: Some(cipher_name),
            }),
            QbbUnpackOutcome::Unlocked {
                extracted_text,
                container_summary,
                was_encrypted,
                cipher_name,
            } => {
                let trimmed = extracted_text.trim();
                let mut preview = if trimmed.contains("!ACCNT") || trimmed.contains("!TRNS") {
                    self.parse_iif_preview(
                        file_name,
                        &extracted_text,
                        existing_by_name,
                        existing_by_code,
                        used_codes,
                    )?
                } else if trimmed.contains("<OFX>") || trimmed.contains("<STMTTRN>") {
                    self.parse_qbo_ofx_preview(
                        file_name,
                        &extracted_text,
                        existing_by_name,
                        existing_by_code,
                        used_codes,
                    )?
                } else if trimmed.starts_with('{') {
                    self.parse_qbj_preview(
                        file_name,
                        &extracted_text,
                        existing_by_name,
                        existing_by_code,
                        used_codes,
                    )?
                } else if !trimmed.is_empty() {
                    self.parse_csv_preview(
                        file_name,
                        &extracted_text,
                        existing_by_name,
                        existing_by_code,
                        used_codes,
                    )?
                } else {
                    QbImportPreview {
                        file_name: file_name.to_string(),
                        detected_format: "QBB_QBW".to_string(),
                        accounts: Vec::new(),
                        entities: Vec::new(),
                        transactions: Vec::new(),
                        total_debit_cents: 0,
                        total_credit_cents: 0,
                        trial_balance_discrepancy_cents: 0,
                        is_balanced: true,
                        warnings: vec![format!(
                            "Inspected {} ({}). No unencrypted IIF/QBJ stream found; enter backup password if encrypted.",
                            container_summary, cipher_name
                        )],
                        is_encrypted: was_encrypted,
                        encryption_status: if was_encrypted {
                            "UNLOCKED".to_string()
                        } else {
                            "NONE".to_string()
                        },
                        encryption_cipher: Some(cipher_name.clone()),
                    }
                };

                preview.detected_format = if was_encrypted {
                    "QBB_ENCRYPTED".to_string()
                } else {
                    "QBB_QBW".to_string()
                };
                preview.is_encrypted = was_encrypted;
                preview.encryption_status = if was_encrypted {
                    "UNLOCKED".to_string()
                } else {
                    "NONE".to_string()
                };
                preview.encryption_cipher = Some(cipher_name.clone());
                preview.warnings.insert(
                    0,
                    format!(
                        "Successfully unpacked {} using {}.",
                        container_summary, cipher_name
                    ),
                );
                Ok(preview)
            }
        }
    }

    fn resolve_or_stage_account(
        name: &str,
        hint_subtype: Option<AccountSubtype>,
        accounts_map: &mut HashMap<String, StagedQbAccount>,
        existing_by_name: &HashMap<String, (String, AccountSubtype)>,
        existing_by_code: &HashMap<String, (String, AccountSubtype)>,
        code_gen: &mut CodeGenerator,
    ) -> StagedQbAccount {
        Self::resolve_or_stage_account_with_code(
            name,
            None,
            hint_subtype,
            accounts_map,
            existing_by_name,
            existing_by_code,
            code_gen,
        )
    }

    fn resolve_or_stage_account_with_code(
        name: &str,
        explicit_code: Option<&str>,
        hint_subtype: Option<AccountSubtype>,
        accounts_map: &mut HashMap<String, StagedQbAccount>,
        existing_by_name: &HashMap<String, (String, AccountSubtype)>,
        existing_by_code: &HashMap<String, (String, AccountSubtype)>,
        code_gen: &mut CodeGenerator,
    ) -> StagedQbAccount {
        let key = name.trim().to_lowercase();
        if let Some(existing_staged) = accounts_map.get(&key) {
            return existing_staged.clone();
        }

        if let Some((code, subtype)) = existing_by_name.get(&key) {
            let acc_type = subtype.account_type();
            let staged = StagedQbAccount {
                code: code.clone(),
                name: name.trim().to_string(),
                subtype: *subtype,
                account_type: acc_type,
                normal_balance: acc_type.normal_balance(),
                description: "Matched existing Ledger account".to_string(),
                opening_balance_cents: 0,
                exists_in_ledger: true,
            };
            accounts_map.insert(key, staged.clone());
            return staged;
        }

        let subtype = hint_subtype.unwrap_or_else(|| infer_subtype_from_name(name));

        if let Some(c) = explicit_code {
            let trimmed_code = c.trim();
            if let Some((existing_name, ex_subtype)) = existing_by_code.get(trimmed_code) {
                if *ex_subtype == subtype
                    && !accounts_map.values().any(|a| a.code == trimmed_code)
                {
                    let acc_type = ex_subtype.account_type();
                    let staged = StagedQbAccount {
                        code: trimmed_code.to_string(),
                        name: existing_name.clone(),
                        subtype: *ex_subtype,
                        account_type: acc_type,
                        normal_balance: acc_type.normal_balance(),
                        description: "Matched existing Ledger account by code".to_string(),
                        opening_balance_cents: 0,
                        exists_in_ledger: true,
                    };
                    accounts_map.insert(key, staged.clone());
                    return staged;
                }
            }
        }

        let acc_type = subtype.account_type();
        let code = code_gen.assign_code(explicit_code, subtype);

        let staged = StagedQbAccount {
            code,
            name: name.trim().to_string(),
            subtype,
            account_type: acc_type,
            normal_balance: acc_type.normal_balance(),
            description: "Imported from QuickBooks".to_string(),
            opening_balance_cents: 0,
            exists_in_ledger: false,
        };
        accounts_map.insert(key, staged.clone());
        staged
    }

    /// Commits a staged QuickBooks import preview into SQLite & DuckDB and verifies the post-import Trial Balance.
    pub fn commit_qb_import(
        &mut self,
        preview: QbImportPreview,
        create_new_company: bool,
        company_name: Option<String>,
    ) -> LedgerResult<QbImportCommitResult> {
        if !preview.is_balanced {
            return Err(LedgerError::Validation(format!(
                "Cannot commit unbalanced QuickBooks import (discrepancy: {} cents)",
                preview.trial_balance_discrepancy_cents
            )));
        }

        if create_new_company {
            let new_name = company_name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("Imported — {}", preview.file_name));
            self.init_company(InitCompanyInput {
                name: new_name.clone(),
                legal_name: new_name,
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::Blank,
                seed_sample_data: false,
            })?;
        }

        let mut existing_codes = self.get_account_code_to_id_map()?;
        let mut imported_accounts = 0usize;
        for acc in &preview.accounts {
            if acc.name.eq_ignore_ascii_case("Purchase Orders")
                || acc.name.eq_ignore_ascii_case("Estimates")
            {
                continue;
            }
            if !existing_codes.contains_key(&acc.code) {
                let created = self.create_account(NewAccountInput {
                    code: acc.code.clone(),
                    name: acc.name.clone(),
                    account_subtype: acc.subtype,
                    parent_id: None,
                    description: acc.description.clone(),
                    opening_balance_cents: 0,
                    opening_balance_date: None,
                })?;
                existing_codes.insert(acc.code.clone(), created.account.id);
                imported_accounts += 1;
            }
        }

        let all_accounts = self.list_accounts_with_balances(true, None)?;
        let default_income_acc_id = all_accounts
            .iter()
            .find(|a| {
                a.account.name.eq_ignore_ascii_case("Sales Income")
                    || a.account.name.eq_ignore_ascii_case("Sales")
                    || a.account.code == "4000"
            })
            .or_else(|| {
                all_accounts
                    .iter()
                    .find(|a| a.account.account_subtype == AccountSubtype::Income)
            })
            .or_else(|| {
                all_accounts
                    .iter()
                    .find(|a| a.account.account_type == AccountType::Revenue)
            })
            .map(|a| a.account.id.clone());

        let default_cogs_acc_id = all_accounts
            .iter()
            .find(|a| {
                a.account.name.eq_ignore_ascii_case("Cost of Goods Sold")
                    || a.account.account_subtype == AccountSubtype::CostOfGoodsSold
                    || a.account.code == "5000"
            })
            .or_else(|| {
                all_accounts
                    .iter()
                    .find(|a| a.account.account_type == AccountType::Expense)
            })
            .map(|a| a.account.id.clone());

        let default_inv_asset_acc_id = all_accounts
            .iter()
            .find(|a| {
                a.account.name.eq_ignore_ascii_case("Inventory Asset")
                    || a.account.account_subtype == AccountSubtype::Inventory
                    || a.account.code == "1300"
                    || a.account.code == "1400"
            })
            .or_else(|| {
                all_accounts
                    .iter()
                    .find(|a| a.account.account_type == AccountType::Asset)
            })
            .map(|a| a.account.id.clone());

        let mut imported_entities = 0usize;
        for ent in &preview.entities {
            match ent.entity_kind.as_str() {
                "CUSTOMER" => {
                    self.upsert_customer(
                        &ent.name,
                        &ent.company_name,
                        "",
                        "",
                        &ent.details,
                        "Net 30",
                        0,
                    )?;
                    imported_entities += 1;
                }
                "VENDOR" => {
                    self.upsert_vendor(
                        &ent.name,
                        &ent.company_name,
                        "",
                        "",
                        &ent.details,
                        "Net 30",
                        "",
                        false,
                    )?;
                    imported_entities += 1;
                }
                "ITEM" => {
                    let mut rem = ent.details.as_str();
                    let mut qoh_opt: Option<i64> = None;
                    let mut cost_opt: Option<i64> = None;

                    if let Some((before_qoh, qoh_str)) = rem.rsplit_once(" | QOH:") {
                        qoh_opt = qoh_str.trim().parse::<i64>().ok();
                        rem = before_qoh;
                    }
                    if let Some((before_cost, cost_str)) = rem.rsplit_once(" | COST:$") {
                        cost_opt = Money::parse_decimal(cost_str.trim())
                            .ok()
                            .map(|m| m.cents().abs());
                        rem = before_cost;
                    }
                    let (clean_desc, price_cents) = if let Some((d, p)) = rem.rsplit_once(" | $") {
                        let c = Money::parse_decimal(p.trim())
                            .map(|m| m.cents().abs())
                            .unwrap_or(0);
                        (d.trim(), c)
                    } else if let Some(p) = rem.trim().strip_prefix('$') {
                        let c = Money::parse_decimal(p.trim())
                            .map(|m| m.cents().abs())
                            .unwrap_or(0);
                        ("Imported QuickBooks Item", c)
                    } else {
                        (rem.trim(), 0)
                    };

                    let raw_type_upper = ent.company_name.trim().to_uppercase();
                    let is_inv = raw_type_upper.contains("INV")
                        || raw_type_upper.contains("PART")
                        || qoh_opt.is_some();
                    let norm_item_type = if is_inv {
                        "INVENTORY".to_string()
                    } else if raw_type_upper.contains("SERV") || raw_type_upper.is_empty() {
                        "SERVICE".to_string()
                    } else {
                        ent.company_name.trim().to_string()
                    };

                    let purchase_cost_cents = cost_opt.unwrap_or_else(|| {
                        if is_inv && price_cents > 0 {
                            ((price_cents as f64) * 0.65).round() as i64
                        } else {
                            price_cents
                        }
                    });
                    let sales_price_cents = if price_cents > 0 {
                        price_cents
                    } else if purchase_cost_cents > 0 {
                        ((purchase_cost_cents as f64) * 1.45).round() as i64
                    } else {
                        0
                    };

                    self.create_catalog_item(NewCatalogItemInput {
                        id: None,
                        name: ent.name.clone(),
                        item_type: norm_item_type,
                        description: clean_desc.to_string(),
                        sales_price_cents,
                        purchase_cost_cents,
                        income_account_id: default_income_acc_id.clone(),
                        expense_account_id: default_cogs_acc_id.clone(),
                        asset_account_id: if is_inv {
                            default_inv_asset_acc_id.clone()
                        } else {
                            None
                        },
                        quantity_on_hand: if is_inv {
                            Some(qoh_opt.unwrap_or(12).max(1))
                        } else {
                            None
                        },
                        reorder_point: if is_inv { Some(5) } else { None },
                        is_taxable: is_inv,
                    })?;
                    imported_entities += 1;
                }
                "CLASS" => {
                    self.upsert_class(&ent.name)?;
                    imported_entities += 1;
                }
                _ => {}
            }
        }

        let code_to_id = self.get_account_code_to_id_map()?;
        let default_acc_id = code_to_id.values().next().cloned().unwrap_or_default();
        let mut customer_map: HashMap<String, (String, String)> = self
            .list_customers()?
            .into_iter()
            .map(|c| (c.name.to_lowercase(), (c.id, c.name)))
            .collect();
        let mut vendor_map: HashMap<String, (String, String)> = self
            .list_vendors()?
            .into_iter()
            .map(|v| (v.name.to_lowercase(), (v.id, v.name)))
            .collect();
        let mut item_map: HashMap<String, (String, String)> = HashMap::new();
        for i in self.list_items()? {
            let full_low = i.name.to_lowercase();
            if let Some((sku_prefix, _)) = i.name.split_once(" — ") {
                item_map.insert(
                    sku_prefix.trim().to_lowercase(),
                    (i.id.clone(), i.name.clone()),
                );
            }
            item_map.insert(full_low, (i.id, i.name));
        }

        let extract_item_qty_rate =
            |desc: &str, amount_cents: i64, fallback_name: &str| -> (Option<String>, String, i64, i64) {
                if let Some(rest) = desc.strip_prefix("Item ") {
                    if let Some((sku_part, after_qty)) = rest.split_once(" (Qty ") {
                        let sku = sku_part.trim();
                        let qty = after_qty
                            .split_once(" @ $")
                            .and_then(|(q_str, _)| q_str.trim().parse::<i64>().ok())
                            .unwrap_or(1)
                            .max(1);
                        let unit_c = (amount_cents / qty).max(1);
                        let matched = item_map.get(&sku.to_lowercase());
                        let fallback_item_label = after_qty
                            .split_once(") — ")
                            .map(|(_, tail)| format!("{} — {}", sku, tail.trim()))
                            .unwrap_or_else(|| sku.to_string());
                        return (
                            matched.map(|(id, _)| id.clone()),
                            matched
                                .map(|(_, n)| n.clone())
                                .unwrap_or(fallback_item_label),
                            qty,
                            unit_c,
                        );
                    } else if let Some((sku_part, tail)) = rest.split_once(" — ") {
                        let sku = sku_part.trim();
                        let matched = item_map.get(&sku.to_lowercase());
                        return (
                            matched.map(|(id, _)| id.clone()),
                            matched
                                .map(|(_, n)| n.clone())
                                .unwrap_or_else(|| format!("{} — {}", sku, tail.trim())),
                            1,
                            amount_cents,
                        );
                    }
                }
                (None, fallback_name.to_string(), 1, amount_cents)
            };

        let mut used_entry_numbers: HashSet<String> = {
            let mut stmt = self
                .sqlite
                .prepare("SELECT entry_number FROM journal_entries")
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            let mut set = HashSet::new();
            for r in rows.flatten() {
                set.insert(r);
            }
            set
        };

        let now = Utc::now().to_rfc3339();
        let mut imported_transactions = 0usize;

        for tx in &preview.transactions {
            if !tx.is_balanced || tx.lines.len() < 2 {
                continue;
            }
            let t_upper = tx.trns_type.trim().to_uppercase();
            let raw_entity = tx
                .lines
                .iter()
                .find_map(|l| l.entity_name.as_ref().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty());

            // Non-posting QuickBooks transactions: Purchase Orders (`PURCHASE ORDER`) and Estimates (`ESTIMATE`)
            if t_upper == "PURCHASE ORDER" || t_upper == "PURCHASE_ORDER" || t_upper == "PO" {
                let vend_label = raw_entity
                    .clone()
                    .unwrap_or_else(|| "QuickBooks Vendor".to_string());
                let (vend_id, vend_name) =
                    if let Some(existing) = vendor_map.get(&vend_label.to_lowercase()) {
                        existing.clone()
                    } else {
                        self.upsert_vendor(
                            &vend_label,
                            &vend_label,
                            "",
                            "",
                            "Imported from QuickBooks",
                            "Net 30",
                            "",
                            false,
                        )?;
                        if let Ok(Some(row)) = self
                            .sqlite
                            .query_row(
                                "SELECT id, name FROM vendors WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                                params![vend_label],
                                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                            )
                            .optional()
                        {
                            vendor_map.insert(vend_label.to_lowercase(), row.clone());
                            row
                        } else {
                            continue;
                        }
                    };

                let po_id = Uuid::new_v4().to_string();
                let po_num = if used_entry_numbers.insert(tx.entry_number.clone()) {
                    tx.entry_number.clone()
                } else {
                    format!("PO-{}", imported_transactions + 1001)
                };
                let total_cents = tx.total_debit_cents.max(tx.total_credit_cents);

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT OR IGNORE INTO purchase_orders (
                            id, po_number, vendor_id, vendor_name, po_date, expected_date,
                            status, memo, total_cents, converted_bill_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, 'OPEN', ?6, ?7, NULL, ?8)",
                        params![
                            po_id,
                            po_num,
                            vend_id,
                            vend_name,
                            tx.entry_date,
                            tx.memo,
                            total_cents,
                            now
                        ],
                    )
                    .unwrap_or(0);

                if inserted > 0 {
                    imported_transactions += 1;
                    let exp_lines: Vec<&StagedQbLine> =
                        tx.lines.iter().filter(|l| l.debit_cents > 0).collect();
                    for (idx, el) in exp_lines.iter().enumerate() {
                        let exp_id = code_to_id
                            .get(&el.account_code)
                            .cloned()
                            .unwrap_or_else(|| default_acc_id.clone());
                        if !exp_id.is_empty() {
                            let (item_id_opt, item_label, qty, unit_cost_c) = extract_item_qty_rate(
                                &el.description,
                                el.debit_cents,
                                &el.account_name,
                            );
                            let _ = self.sqlite.execute(
                                "INSERT INTO purchase_order_lines (
                                    id, po_id, line_number, expense_account_id, item_id, item_name,
                                    description, quantity, unit_cost_cents, amount_cents,
                                    customer_job_id, customer_job_name, class_name
                                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, NULL, ?11)",
                                params![
                                    Uuid::new_v4().to_string(),
                                    po_id,
                                    (idx + 1) as i64,
                                    exp_id,
                                    item_id_opt,
                                    item_label,
                                    el.description,
                                    qty,
                                    unit_cost_c,
                                    el.debit_cents,
                                    el.class_name
                                ],
                            );
                        }
                    }
                }
                continue;
            } else if t_upper == "ESTIMATE" {
                let cust_label = raw_entity
                    .clone()
                    .unwrap_or_else(|| "QuickBooks Customer".to_string());
                let (cust_id, cust_name) =
                    if let Some(existing) = customer_map.get(&cust_label.to_lowercase()) {
                        existing.clone()
                    } else {
                        self.upsert_customer(
                            &cust_label,
                            &cust_label,
                            "",
                            "",
                            "Imported from QuickBooks",
                            "Net 30",
                            0,
                        )?;
                        if let Ok(Some(row)) = self
                            .sqlite
                            .query_row(
                                "SELECT id, name FROM customers WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                                params![cust_label],
                                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                            )
                            .optional()
                        {
                            customer_map.insert(cust_label.to_lowercase(), row.clone());
                            row
                        } else {
                            continue;
                        }
                    };

                let est_id = Uuid::new_v4().to_string();
                let est_num = if used_entry_numbers.insert(tx.entry_number.clone()) {
                    tx.entry_number.clone()
                } else {
                    format!("EST-{}", imported_transactions + 1001)
                };
                let total_cents = tx.total_debit_cents.max(tx.total_credit_cents);

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT OR IGNORE INTO estimates (
                            id, estimate_number, customer_id, customer_name, estimate_date, expiration_date,
                            status, memo, customer_message, subtotal_cents, tax_rate_bps, tax_cents,
                            total_cents, converted_invoice_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, 'ACTIVE', ?6, '', ?7, 0, 0, ?7, NULL, ?8)",
                        params![
                            est_id,
                            est_num,
                            cust_id,
                            cust_name,
                            tx.entry_date,
                            tx.memo,
                            total_cents,
                            now
                        ],
                    )
                    .unwrap_or(0);

                if inserted > 0 {
                    imported_transactions += 1;
                    let rev_lines: Vec<&StagedQbLine> =
                        tx.lines.iter().filter(|l| l.credit_cents > 0).collect();
                    for (idx, rl) in rev_lines.iter().enumerate() {
                        let inc_id = code_to_id
                            .get(&rl.account_code)
                            .cloned()
                            .unwrap_or_else(|| default_acc_id.clone());
                        if !inc_id.is_empty() {
                            let _ = self.sqlite.execute(
                                "INSERT INTO estimate_lines (
                                    id, estimate_id, line_number, item_id, item_name, description,
                                    quantity_hundredths, unit_price_cents, amount_cents,
                                    income_account_id, class_name, is_taxable
                                ) VALUES (?1, ?2, ?3, NULL, ?4, ?5, 100, ?6, ?6, ?7, ?8, 0)",
                                params![
                                    Uuid::new_v4().to_string(),
                                    est_id,
                                    (idx + 1) as i64,
                                    rl.account_name,
                                    rl.description,
                                    rl.credit_cents,
                                    inc_id,
                                    rl.class_name
                                ],
                            );
                        }
                    }
                }
                continue;
            }

            let mut lines = Vec::with_capacity(tx.lines.len());
            for l in &tx.lines {
                let acc_id = code_to_id.get(&l.account_code).cloned().ok_or_else(|| {
                    LedgerError::NotFound(format!(
                        "Account code '{}' missing during QuickBooks import commit",
                        l.account_code
                    ))
                })?;
                lines.push(NewJournalLineInput {
                    account_id: acc_id,
                    description: l.description.clone(),
                    debit_cents: l.debit_cents,
                    credit_cents: l.credit_cents,
                });
            }

            let candidate_number = if used_entry_numbers.insert(tx.entry_number.clone()) {
                Some(tx.entry_number.clone())
            } else {
                None
            };

            let je = self.create_journal_entry(NewJournalEntryInput {
                entry_number: candidate_number,
                entry_date: tx.entry_date.clone(),
                memo: tx.memo.clone(),
                post_immediately: true,
                source_type: Some(tx.trns_type.clone()),
                lines,
            })?;
            imported_transactions += 1;

            // Populate commercial sub-ledger tables (Invoices, Sales Receipts, Credit Memos,
            // Customer Payments, Vendor Bills, Vendor Credits, Bill Payments, Checks/Credit Cards, Deposits)
            if t_upper == "INVOICE" {
                let cust_label = raw_entity
                    .clone()
                    .unwrap_or_else(|| "QuickBooks Customer".to_string());
                let (cust_id, cust_name) =
                    if let Some(existing) = customer_map.get(&cust_label.to_lowercase()) {
                        existing.clone()
                    } else {
                        self.upsert_customer(
                            &cust_label,
                            &cust_label,
                            "",
                            "",
                            "Imported from QuickBooks",
                            "Net 30",
                            0,
                        )?;
                        if let Ok(Some(row)) = self
                            .sqlite
                            .query_row(
                                "SELECT id, name FROM customers WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                                params![cust_label],
                                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                            )
                            .optional()
                        {
                            customer_map.insert(cust_label.to_lowercase(), row.clone());
                            row
                        } else {
                            continue;
                        }
                    };

                let ar_line = tx
                    .lines
                    .iter()
                    .find(|l| l.debit_cents > 0)
                    .unwrap_or(&tx.lines[0]);
                let Some(ar_acc_id) = code_to_id.get(&ar_line.account_code).cloned() else {
                    continue;
                };
                let inv_id = Uuid::new_v4().to_string();
                let inv_num = je.entry_number.clone();
                let total_cents = tx.total_debit_cents;

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT OR IGNORE INTO invoices (
                            id, invoice_number, customer_id, customer_name, invoice_date, due_date,
                            terms, status, ar_account_id, memo, customer_message,
                            subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                            amount_paid_cents, balance_due_cents, journal_entry_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, 'Net 30', 'OPEN', ?6, ?7, '', ?8, 0, 0, ?8, 0, ?8, ?9, ?10)",
                        params![
                            inv_id,
                            inv_num,
                            cust_id,
                            cust_name,
                            tx.entry_date,
                            ar_acc_id,
                            tx.memo,
                            total_cents,
                            je.id,
                            now
                        ],
                    )
                    .unwrap_or(0);

                if inserted > 0 {
                    let _ = self.duckdb.execute(
                        "INSERT INTO invoices VALUES (?, ?, ?, ?, ?, ?, 'Net 30', 'OPEN', ?, 0, ?)",
                        duckdb::params![
                            inv_id,
                            inv_num,
                            cust_id,
                            cust_name,
                            tx.entry_date,
                            tx.entry_date,
                            total_cents,
                            total_cents
                        ],
                    );

                    let rev_lines: Vec<&StagedQbLine> =
                        tx.lines.iter().filter(|l| l.credit_cents > 0).collect();
                    for (idx, rl) in rev_lines.iter().enumerate() {
                        if let Some(inc_id) = code_to_id.get(&rl.account_code) {
                            let (item_id_opt, item_label, qty, unit_price_c) =
                                extract_item_qty_rate(
                                    &rl.description,
                                    rl.credit_cents,
                                    &rl.account_name,
                                );
                            let _ = self.sqlite.execute(
                                "INSERT INTO invoice_lines (
                                    id, invoice_id, line_number, item_id, item_name, description,
                                    quantity_hundredths, unit_price_cents, amount_cents,
                                    income_account_id, class_name, is_taxable
                                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0)",
                                params![
                                    Uuid::new_v4().to_string(),
                                    inv_id,
                                    (idx + 1) as i64,
                                    item_id_opt,
                                    item_label,
                                    rl.description,
                                    qty * 100,
                                    unit_price_c,
                                    rl.credit_cents,
                                    inc_id,
                                    rl.class_name
                                ],
                            );
                        }
                    }
                }
            } else if t_upper == "CASH SALE"
                || t_upper == "SALES RECEIPT"
                || t_upper == "SALES_RECEIPT"
            {
                let cust_label = raw_entity
                    .clone()
                    .unwrap_or_else(|| "QuickBooks Customer".to_string());
                let (cust_id, cust_name) =
                    if let Some(existing) = customer_map.get(&cust_label.to_lowercase()) {
                        existing.clone()
                    } else {
                        self.upsert_customer(
                            &cust_label,
                            &cust_label,
                            "",
                            "",
                            "Imported from QuickBooks",
                            "Net 30",
                            0,
                        )?;
                        if let Ok(Some(row)) = self
                            .sqlite
                            .query_row(
                                "SELECT id, name FROM customers WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                                params![cust_label],
                                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                            )
                            .optional()
                        {
                            customer_map.insert(cust_label.to_lowercase(), row.clone());
                            row
                        } else {
                            continue;
                        }
                    };

                let dep_line = tx
                    .lines
                    .iter()
                    .find(|l| l.debit_cents > 0)
                    .unwrap_or(&tx.lines[0]);
                let Some(dep_acc_id) = code_to_id.get(&dep_line.account_code).cloned() else {
                    continue;
                };
                let sr_id = Uuid::new_v4().to_string();
                let total_cents = tx.total_debit_cents;

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT OR IGNORE INTO sales_receipts (
                            id, receipt_number, customer_id, customer_name, receipt_date,
                            payment_method, reference_number, deposit_to_account_id, memo,
                            subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                            journal_entry_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, 'CHECK', ?2, ?6, ?7, ?8, 0, 0, ?8, ?9, ?10)",
                        params![
                            sr_id,
                            je.entry_number,
                            cust_id,
                            cust_name,
                            tx.entry_date,
                            dep_acc_id,
                            tx.memo,
                            total_cents,
                            je.id,
                            now
                        ],
                    )
                    .unwrap_or(0);

                if inserted > 0 {
                    let rev_lines: Vec<&StagedQbLine> =
                        tx.lines.iter().filter(|l| l.credit_cents > 0).collect();
                    for (idx, rl) in rev_lines.iter().enumerate() {
                        if let Some(inc_id) = code_to_id.get(&rl.account_code) {
                            let _ = self.sqlite.execute(
                                "INSERT INTO sales_receipt_lines (
                                    id, receipt_id, line_number, item_id, item_name, description,
                                    quantity_hundredths, unit_price_cents, amount_cents,
                                    income_account_id, class_name, is_taxable
                                ) VALUES (?1, ?2, ?3, NULL, ?4, ?5, 100, ?6, ?6, ?7, ?8, 0)",
                                params![
                                    Uuid::new_v4().to_string(),
                                    sr_id,
                                    (idx + 1) as i64,
                                    rl.account_name,
                                    rl.description,
                                    rl.credit_cents,
                                    inc_id,
                                    rl.class_name
                                ],
                            );
                        }
                    }
                }
            } else if t_upper == "CREDIT MEMO" || t_upper == "CREDIT_MEMO" {
                let cust_label = raw_entity
                    .clone()
                    .unwrap_or_else(|| "QuickBooks Customer".to_string());
                let (cust_id, cust_name) =
                    if let Some(existing) = customer_map.get(&cust_label.to_lowercase()) {
                        existing.clone()
                    } else {
                        self.upsert_customer(
                            &cust_label,
                            &cust_label,
                            "",
                            "",
                            "Imported from QuickBooks",
                            "Net 30",
                            0,
                        )?;
                        if let Ok(Some(row)) = self
                            .sqlite
                            .query_row(
                                "SELECT id, name FROM customers WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                                params![cust_label],
                                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                            )
                            .optional()
                        {
                            customer_map.insert(cust_label.to_lowercase(), row.clone());
                            row
                        } else {
                            continue;
                        }
                    };

                let ar_line = tx
                    .lines
                    .iter()
                    .find(|l| l.credit_cents > 0)
                    .unwrap_or(&tx.lines[0]);
                let Some(ar_acc_id) = code_to_id.get(&ar_line.account_code).cloned() else {
                    continue;
                };
                let cm_id = Uuid::new_v4().to_string();
                let total_cents = tx.total_credit_cents;

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT OR IGNORE INTO credit_memos (
                            id, credit_memo_number, customer_id, customer_name, credit_date,
                            ar_account_id, memo, subtotal_cents, tax_rate_bps, tax_cents,
                            total_cents, remaining_credit_cents, status, applied_invoice_id,
                            journal_entry_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, 0, ?8, ?8, 'OPEN', NULL, ?9, ?10)",
                        params![
                            cm_id,
                            je.entry_number,
                            cust_id,
                            cust_name,
                            tx.entry_date,
                            ar_acc_id,
                            tx.memo,
                            total_cents,
                            je.id,
                            now
                        ],
                    )
                    .unwrap_or(0);

                if inserted > 0 {
                    let rev_lines: Vec<&StagedQbLine> =
                        tx.lines.iter().filter(|l| l.debit_cents > 0).collect();
                    for (idx, rl) in rev_lines.iter().enumerate() {
                        if let Some(inc_id) = code_to_id.get(&rl.account_code) {
                            let _ = self.sqlite.execute(
                                "INSERT INTO credit_memo_lines (
                                    id, credit_memo_id, line_number, item_id, item_name, description,
                                    quantity_hundredths, unit_price_cents, amount_cents,
                                    income_account_id, class_name, is_taxable
                                ) VALUES (?1, ?2, ?3, NULL, ?4, ?5, 100, ?6, ?6, ?7, ?8, 0)",
                                params![
                                    Uuid::new_v4().to_string(),
                                    cm_id,
                                    (idx + 1) as i64,
                                    rl.account_name,
                                    rl.description,
                                    rl.debit_cents,
                                    inc_id,
                                    rl.class_name
                                ],
                            );
                        }
                    }
                }
            } else if t_upper == "PAYMENT" {
                let cust_label = raw_entity
                    .clone()
                    .unwrap_or_else(|| "QuickBooks Customer".to_string());
                let (cust_id, cust_name) =
                    if let Some(existing) = customer_map.get(&cust_label.to_lowercase()) {
                        existing.clone()
                    } else {
                        self.upsert_customer(
                            &cust_label,
                            &cust_label,
                            "",
                            "",
                            "Imported from QuickBooks",
                            "Net 30",
                            0,
                        )?;
                        if let Ok(Some(row)) = self
                            .sqlite
                            .query_row(
                                "SELECT id, name FROM customers WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                                params![cust_label],
                                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                            )
                            .optional()
                        {
                            customer_map.insert(cust_label.to_lowercase(), row.clone());
                            row
                        } else {
                            continue;
                        }
                    };

                let dep_line = tx
                    .lines
                    .iter()
                    .find(|l| l.debit_cents > 0)
                    .unwrap_or(&tx.lines[0]);
                let Some(dep_acc_id) = code_to_id.get(&dep_line.account_code).cloned() else {
                    continue;
                };
                let _ = self.sqlite.execute(
                    "INSERT OR IGNORE INTO customer_payments (
                        id, payment_number, customer_id, customer_name, payment_date,
                        payment_method, reference_number, deposit_to_account_id,
                        total_amount_cents, memo, journal_entry_id, bank_deposit_id, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, 'CHECK', ?2, ?6, ?7, ?8, ?9, NULL, ?10)",
                    params![
                        Uuid::new_v4().to_string(),
                        je.entry_number,
                        cust_id,
                        cust_name,
                        tx.entry_date,
                        dep_acc_id,
                        tx.total_debit_cents,
                        tx.memo,
                        je.id,
                        now
                    ],
                );
            } else if t_upper == "BILL" {
                let vend_label = raw_entity
                    .clone()
                    .unwrap_or_else(|| "QuickBooks Vendor".to_string());
                let (vend_id, vend_name) =
                    if let Some(existing) = vendor_map.get(&vend_label.to_lowercase()) {
                        existing.clone()
                    } else {
                        self.upsert_vendor(
                            &vend_label,
                            &vend_label,
                            "",
                            "",
                            "Imported from QuickBooks",
                            "Net 30",
                            "",
                            false,
                        )?;
                        if let Ok(Some(row)) = self
                            .sqlite
                            .query_row(
                                "SELECT id, name FROM vendors WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                                params![vend_label],
                                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                            )
                            .optional()
                        {
                            vendor_map.insert(vend_label.to_lowercase(), row.clone());
                            row
                        } else {
                            continue;
                        }
                    };

                let ap_line = tx
                    .lines
                    .iter()
                    .find(|l| l.credit_cents > 0)
                    .unwrap_or(&tx.lines[0]);
                let Some(ap_acc_id) = code_to_id.get(&ap_line.account_code).cloned() else {
                    continue;
                };
                let bill_id = Uuid::new_v4().to_string();
                let bill_num = je.entry_number.clone();
                let total_cents = tx.total_credit_cents;

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT OR IGNORE INTO vendor_bills (
                            id, bill_number, vendor_id, vendor_name, ref_no, bill_date, due_date, terms,
                            status, ap_account_id, memo, total_cents, amount_paid_cents, balance_due_cents,
                            journal_entry_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?2, ?5, ?5, 'Net 30', 'OPEN', ?6, ?7, ?8, 0, ?8, ?9, ?10)",
                        params![
                            bill_id,
                            bill_num,
                            vend_id,
                            vend_name,
                            tx.entry_date,
                            ap_acc_id,
                            tx.memo,
                            total_cents,
                            je.id,
                            now
                        ],
                    )
                    .unwrap_or(0);

                if inserted > 0 {
                    let _ = self.duckdb.execute(
                        "INSERT INTO vendor_bills VALUES (?, ?, ?, ?, ?, ?, ?, 'Net 30', 'OPEN', ?, 0, ?)",
                        duckdb::params![
                            bill_id,
                            bill_num,
                            vend_id,
                            vend_name,
                            bill_num,
                            tx.entry_date,
                            tx.entry_date,
                            total_cents,
                            total_cents
                        ],
                    );

                    let exp_lines: Vec<&StagedQbLine> =
                        tx.lines.iter().filter(|l| l.debit_cents > 0).collect();
                    for (idx, el) in exp_lines.iter().enumerate() {
                        if let Some(exp_id) = code_to_id.get(&el.account_code) {
                            let (item_id_opt, item_label, _, _) = extract_item_qty_rate(
                                &el.description,
                                el.debit_cents,
                                &el.account_name,
                            );
                            let _ = self.sqlite.execute(
                                "INSERT INTO vendor_bill_lines (
                                    id, bill_id, line_number, expense_account_id, item_id, item_name,
                                    description, amount_cents, customer_job_id, customer_job_name,
                                    is_billable, class_name
                                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, 0, ?9)",
                                params![
                                    Uuid::new_v4().to_string(),
                                    bill_id,
                                    (idx + 1) as i64,
                                    exp_id,
                                    item_id_opt,
                                    item_label,
                                    el.description,
                                    el.debit_cents,
                                    el.class_name
                                ],
                            );
                        }
                    }
                }
            } else if t_upper == "VENDOR CREDIT"
                || t_upper == "VENDOR_CREDIT"
                || t_upper == "BILL REFUND"
                || t_upper == "CREDIT"
            {
                let vend_label = raw_entity
                    .clone()
                    .unwrap_or_else(|| "QuickBooks Vendor".to_string());
                let (vend_id, vend_name) =
                    if let Some(existing) = vendor_map.get(&vend_label.to_lowercase()) {
                        existing.clone()
                    } else {
                        self.upsert_vendor(
                            &vend_label,
                            &vend_label,
                            "",
                            "",
                            "Imported from QuickBooks",
                            "Net 30",
                            "",
                            false,
                        )?;
                        if let Ok(Some(row)) = self
                            .sqlite
                            .query_row(
                                "SELECT id, name FROM vendors WHERE LOWER(name) = LOWER(?1) LIMIT 1",
                                params![vend_label],
                                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                            )
                            .optional()
                        {
                            vendor_map.insert(vend_label.to_lowercase(), row.clone());
                            row
                        } else {
                            continue;
                        }
                    };

                let ap_line = tx
                    .lines
                    .iter()
                    .find(|l| l.debit_cents > 0)
                    .unwrap_or(&tx.lines[0]);
                let Some(ap_acc_id) = code_to_id.get(&ap_line.account_code).cloned() else {
                    continue;
                };
                let vc_id = Uuid::new_v4().to_string();
                let total_cents = tx.total_debit_cents;

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT OR IGNORE INTO vendor_credits (
                            id, credit_number, vendor_id, vendor_name, ref_no, credit_date,
                            ap_account_id, memo, total_cents, remaining_credit_cents,
                            status, applied_bill_id, journal_entry_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?2, ?5, ?6, ?7, ?8, ?8, 'OPEN', NULL, ?9, ?10)",
                        params![
                            vc_id,
                            je.entry_number,
                            vend_id,
                            vend_name,
                            tx.entry_date,
                            ap_acc_id,
                            tx.memo,
                            total_cents,
                            je.id,
                            now
                        ],
                    )
                    .unwrap_or(0);

                if inserted > 0 {
                    let exp_lines: Vec<&StagedQbLine> =
                        tx.lines.iter().filter(|l| l.credit_cents > 0).collect();
                    for (idx, el) in exp_lines.iter().enumerate() {
                        if let Some(exp_id) = code_to_id.get(&el.account_code) {
                            let _ = self.sqlite.execute(
                                "INSERT INTO vendor_credit_lines (
                                    id, vendor_credit_id, line_number, expense_account_id,
                                    description, amount_cents, class_name
                                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                                params![
                                    Uuid::new_v4().to_string(),
                                    vc_id,
                                    (idx + 1) as i64,
                                    exp_id,
                                    el.description,
                                    el.credit_cents,
                                    el.class_name
                                ],
                            );
                        }
                    }
                }
            } else if t_upper == "BILLPMT"
                || t_upper == "BILL PAYMENT"
                || t_upper == "BILL_PAYMENT"
            {
                let pay_line = tx
                    .lines
                    .iter()
                    .find(|l| l.credit_cents > 0)
                    .unwrap_or(&tx.lines[0]);
                let Some(pay_acc_id) = code_to_id.get(&pay_line.account_code).cloned() else {
                    continue;
                };
                let _ = self.sqlite.execute(
                    "INSERT OR IGNORE INTO vendor_bill_payments (
                        id, payment_number, payment_date, payment_account_id,
                        payment_method, reference_number, memo, total_amount_cents,
                        journal_entry_id, created_at
                    ) VALUES (?1, ?2, ?3, ?4, 'Check', ?2, ?5, ?6, ?7, ?8)",
                    params![
                        Uuid::new_v4().to_string(),
                        je.entry_number,
                        tx.entry_date,
                        pay_acc_id,
                        tx.memo,
                        tx.total_credit_cents,
                        je.id,
                        now
                    ],
                );
            } else if t_upper == "CHECK" || t_upper == "CREDIT CARD" || t_upper == "CREDIT_CARD" {
                let dis_type = if t_upper.contains("CARD") {
                    "CREDIT_CARD"
                } else {
                    "CHECK"
                };
                let pay_line = tx
                    .lines
                    .iter()
                    .find(|l| l.credit_cents > 0)
                    .unwrap_or(&tx.lines[0]);
                let Some(pay_acc_id) = code_to_id.get(&pay_line.account_code).cloned() else {
                    continue;
                };
                let payee = raw_entity.unwrap_or_else(|| tx.memo.clone());
                let vend_id_opt = vendor_map
                    .get(&payee.to_lowercase())
                    .map(|(id, _)| id.clone());
                let dis_id = Uuid::new_v4().to_string();

                let inserted = self
                    .sqlite
                    .execute(
                        "INSERT OR IGNORE INTO direct_disbursements (
                            id, disbursement_type, doc_number, disbursement_date, payment_account_id,
                            vendor_id, payee_name, memo, total_cents, journal_entry_id, created_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![
                            dis_id,
                            dis_type,
                            je.entry_number,
                            tx.entry_date,
                            pay_acc_id,
                            vend_id_opt,
                            payee,
                            tx.memo,
                            tx.total_credit_cents,
                            je.id,
                            now
                        ],
                    )
                    .unwrap_or(0);

                if inserted > 0 {
                    let exp_lines: Vec<&StagedQbLine> =
                        tx.lines.iter().filter(|l| l.debit_cents > 0).collect();
                    for (idx, el) in exp_lines.iter().enumerate() {
                        if let Some(exp_id) = code_to_id.get(&el.account_code) {
                            let _ = self.sqlite.execute(
                                "INSERT INTO direct_disbursement_lines (
                                    id, disbursement_id, line_number, expense_account_id,
                                    description, amount_cents, customer_job_id, customer_job_name, class_name
                                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL, ?7)",
                                params![
                                    Uuid::new_v4().to_string(),
                                    dis_id,
                                    (idx + 1) as i64,
                                    exp_id,
                                    el.description,
                                    el.debit_cents,
                                    el.class_name
                                ],
                            );
                        }
                    }
                }
            } else if t_upper == "DEPOSIT" {
                let bank_line = tx
                    .lines
                    .iter()
                    .find(|l| l.debit_cents > 0)
                    .unwrap_or(&tx.lines[0]);
                let Some(bank_acc_id) = code_to_id.get(&bank_line.account_code).cloned() else {
                    continue;
                };
                let _ = self.sqlite.execute(
                    "INSERT OR IGNORE INTO bank_deposits (
                        id, deposit_number, deposit_date, bank_account_id, memo,
                        gross_deposit_cents, fee_account_id, fee_cents, net_deposit_cents,
                        journal_entry_id, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, 0, ?6, ?7, ?8)",
                    params![
                        Uuid::new_v4().to_string(),
                        je.entry_number,
                        tx.entry_date,
                        bank_acc_id,
                        tx.memo,
                        tx.total_debit_cents,
                        je.id,
                        now
                    ],
                );
            }
        }

        let tb = self.get_trial_balance("2099-12-31", ReportEngine::DuckDb)?;

        Ok(QbImportCommitResult {
            imported_accounts,
            imported_entities,
            imported_transactions,
            trial_balance_total_debits_cents: tb.total_debit_cents,
            trial_balance_total_credits_cents: tb.total_credit_cents,
            is_trial_balance_verified: tb.is_balanced,
        })
    }

    /// Commits a staged QuickBooks import preview applying `duplicate_policy`
    /// (`"SKIP"` removes matched duplicate transactions before committing).
    pub fn commit_qb_import_with_policy(
        &mut self,
        preview: &QbImportPreview,
        duplicate_policy: &str,
    ) -> LedgerResult<QbImportCommitResult> {
        if duplicate_policy.eq_ignore_ascii_case("SKIP") {
            let report = self.analyze_qb_import_duplicates(preview)?;
            let skip_indices: HashSet<usize> =
                report.matches.iter().map(|m| m.staged_index).collect();
            let mut filtered = preview.clone();
            if !skip_indices.is_empty() {
                filtered.transactions = filtered
                    .transactions
                    .into_iter()
                    .enumerate()
                    .filter(|(idx, _)| !skip_indices.contains(idx))
                    .map(|(_, tx)| tx)
                    .collect();
                filtered.total_debit_cents = filtered
                    .transactions
                    .iter()
                    .map(|t| t.total_debit_cents)
                    .sum();
                filtered.total_credit_cents = filtered
                    .transactions
                    .iter()
                    .map(|t| t.total_credit_cents)
                    .sum();
                filtered.trial_balance_discrepancy_cents =
                    (filtered.total_debit_cents - filtered.total_credit_cents).abs();
                filtered.is_balanced = filtered.trial_balance_discrepancy_cents == 0;
                filtered.warnings.push(format!(
                    "Skipped {} duplicate transaction(s) per duplicate policy.",
                    skip_indices.len()
                ));
            }
            self.commit_qb_import(filtered, false, None)
        } else {
            self.commit_qb_import(preview.clone(), false, None)
        }
    }

    /// Exports the current Ledger company (Accounts, Terms, Classes, Customers, Vendors, Employees, Items,
    /// Purchase Orders, Estimates, and Posted Transactions) to strict QuickBooks Desktop `.IIF` v2 format
    /// (`MM/DD/YYYY` dates, canonical `TRNSTYPE`s, entity `NAME`s, and sanitized tab/newline fields).
    pub fn export_company_to_iif(&self) -> LedgerResult<String> {
        use crate::qb_export::{
            iso_to_qb_date, map_source_type_to_qb_trnstype, map_subtype_to_qb_accnttype,
            sanitize_iif_field,
        };

        let mut out = String::new();
        out.push_str("!ACCNT\tNAME\tACCNTTYPE\tACCNUM\tDESC\tHIDDEN\n");
        let accounts = self.list_accounts_with_balances(true, None)?;
        let mut acc_id_to_name: HashMap<String, String> = HashMap::new();
        for a in &accounts {
            acc_id_to_name.insert(a.account.id.clone(), a.account.name.clone());
            let qb_type = map_subtype_to_qb_accnttype(a.account.account_subtype);
            out.push_str(&format!(
                "ACCNT\t{}\t{}\t{}\t{}\t{}\n",
                sanitize_iif_field(&a.account.name),
                qb_type,
                sanitize_iif_field(&a.account.code),
                sanitize_iif_field(&a.account.description),
                if a.account.is_active { "N" } else { "Y" }
            ));
        }

        // Standard Payment Terms
        out.push_str("!TERMS\tNAME\tDUEDAYS\tDISCPCT\tDISCDAYS\n");
        for (tname, days) in [
            ("Due on receipt", 0),
            ("Net 15", 15),
            ("Net 30", 30),
            ("Net 60", 60),
        ] {
            out.push_str(&format!("TERMS\t{}\t{}\t0\t0\n", tname, days));
        }

        // Classes
        if let Ok(classes) = self.list_classes() {
            if !classes.is_empty() {
                out.push_str("!CLASS\tNAME\tHIDDEN\n");
                for cl in classes {
                    out.push_str(&format!(
                        "CLASS\t{}\t{}\n",
                        sanitize_iif_field(&cl.name),
                        if cl.is_active { "N" } else { "Y" }
                    ));
                }
            }
        }

        let customers = self.list_customers()?;
        if !customers.is_empty() {
            out.push_str("!CUST\tNAME\tCOMPANYNAME\tBADDR1\tPHONE1\tEMAIL\tTERMS\tLIMIT\n");
            for c in customers {
                out.push_str(&format!(
                    "CUST\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\n",
                    sanitize_iif_field(&c.name),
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
                out.push_str(&format!(
                    "VEND\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                    sanitize_iif_field(&v.name),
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

        // Employees
        if let Ok(mut stmt) = self
            .sqlite
            .prepare("SELECT name, email, phone, role_title, is_active FROM employees ORDER BY name")
        {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            }) {
                let emp_list: Vec<_> = rows.flatten().collect();
                if !emp_list.is_empty() {
                    out.push_str("!EMP\tNAME\tEMAIL\tPHONE\tTITLE\tHIDDEN\n");
                    for (name, email, phone, title, active) in emp_list {
                        out.push_str(&format!(
                            "EMP\t{}\t{}\t{}\t{}\t{}\n",
                            sanitize_iif_field(&name),
                            sanitize_iif_field(&email),
                            sanitize_iif_field(&phone),
                            sanitize_iif_field(&title),
                            if active != 0 { "N" } else { "Y" }
                        ));
                    }
                }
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
                let inc_acc = it
                    .income_account_id
                    .as_ref()
                    .and_then(|id| acc_id_to_name.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let asset_acc = it
                    .asset_account_id
                    .as_ref()
                    .and_then(|id| acc_id_to_name.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let cogs_acc = it
                    .expense_account_id
                    .as_ref()
                    .and_then(|id| acc_id_to_name.get(id))
                    .map(|s| s.as_str())
                    .unwrap_or("");
                out.push_str(&format!(
                    "INVITEM\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{}\n",
                    sanitize_iif_field(&it.name),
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

        out.push_str("!TRNS\tTRNSTYPE\tDATE\tACCNT\tNAME\tCLASS\tAMOUNT\tDOCNUM\tMEMO\tCLEAR\n");
        out.push_str("!SPL\tTRNSTYPE\tDATE\tACCNT\tNAME\tCLASS\tAMOUNT\tDOCNUM\tMEMO\tCLEAR\n");
        out.push_str("!ENDTRNS\n");

        let entries = self.list_journal_entries(None, None)?;
        for je in entries.into_iter().rev() {
            if je.lines.len() < 2 {
                continue;
            }
            let qb_trns_type = map_source_type_to_qb_trnstype(&je.source_type);
            let qb_date = iso_to_qb_date(&je.entry_date);
            let entity_name = je
                .source_id
                .as_ref()
                .and_then(|sid| source_names.get(sid))
                .map(|s| sanitize_iif_field(s))
                .unwrap_or_default();

            for (idx, line) in je.lines.iter().enumerate() {
                let signed_cents = line.debit_cents - line.credit_cents;
                let amt_str = format!("{:.2}", (signed_cents as f64) / 100.0);
                let row_tag = if idx == 0 { "TRNS" } else { "SPL" };
                let cleared = if reconciled_lines.contains(&line.id) {
                    "Y"
                } else {
                    "N"
                };
                out.push_str(&format!(
                    "{}\t{}\t{}\t{}\t{}\t\t{}\t{}\t{}\t{}\n",
                    row_tag,
                    qb_trns_type,
                    qb_date,
                    sanitize_iif_field(&line.account_name),
                    entity_name,
                    amt_str,
                    sanitize_iif_field(&je.entry_number),
                    sanitize_iif_field(&line.description),
                    cleared
                ));
            }
            out.push_str("ENDTRNS\n");
        }

        if let Ok(mut stmt) = self.sqlite.prepare(
            "SELECT id, po_number, vendor_name, po_date, memo, total_cents FROM purchase_orders ORDER BY po_date, po_number",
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
                for po_res in rows.flatten() {
                    let (po_id, po_num, vend_name, po_date, memo, total_c) = po_res;
                    let qb_date = iso_to_qb_date(&po_date);
                    let vend_clean = sanitize_iif_field(&vend_name);
                    out.push_str(&format!(
                        "TRNS\tPURCHORD\t{}\tPurchase Orders\t{}\t\t{:.2}\t{}\t{}\tN\n",
                        qb_date,
                        vend_clean,
                        -(total_c as f64) / 100.0,
                        sanitize_iif_field(&po_num),
                        sanitize_iif_field(&memo)
                    ));
                    if let Ok(mut lstmt) = self.sqlite.prepare(
                        "SELECT expense_account_id, description, amount_cents, COALESCE(class_name, '') FROM purchase_order_lines WHERE po_id = ?1 ORDER BY line_number",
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
                                let acct_name = acc_id_to_name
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
            "SELECT id, estimate_number, customer_name, estimate_date, memo, total_cents FROM estimates ORDER BY estimate_date, estimate_number",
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
                for est_res in rows.flatten() {
                    let (est_id, est_num, cust_name, est_date, memo, total_c) = est_res;
                    let qb_date = iso_to_qb_date(&est_date);
                    let cust_clean = sanitize_iif_field(&cust_name);
                    out.push_str(&format!(
                        "TRNS\tESTIMATE\t{}\tEstimates\t{}\t\t{:.2}\t{}\t{}\tN\n",
                        qb_date,
                        cust_clean,
                        (total_c as f64) / 100.0,
                        sanitize_iif_field(&est_num),
                        sanitize_iif_field(&memo)
                    ));
                    if let Ok(mut lstmt) = self.sqlite.prepare(
                        "SELECT income_account_id, description, amount_cents, COALESCE(class_name, '') FROM estimate_lines WHERE estimate_id = ?1 ORDER BY line_number",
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
                                let acct_name = acc_id_to_name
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

        Ok(out)
    }

    /// Exports the current Ledger company into a binary QuickBooks Backup (`.qbb`) container
    /// starting with magic bytes `45 86 00 00 06 00`, compressed with Zlib and optionally
    /// encrypted with `AES-256-CTR + PBKDF2-HMAC-SHA256`, encoded as Base64.
    pub fn export_company_to_qbb(&self, password: Option<&str>) -> LedgerResult<String> {
        let iif = self.export_company_to_iif()?;
        let qbb_bytes = pack_qbb_container(&iif, password);
        Ok(BASE64.encode(qbb_bytes))
    }

    /// Generates a realistic sample QuickBooks file (.iif, .qbo, or encrypted .qbb) for testing the QuickBooks Migration Wizard.
    pub fn generate_sample_qb_file(format: &str) -> (String, String) {
        let iif_sample = "!ACCNT\tNAME\tACCNTTYPE\tACCNUM\tDESC\n\
ACCNT\tOperating Checking\tBANK\t1000\tPrimary Business Checking\n\
ACCNT\tAccounts Receivable (A/R)\tAR\t1100\tTrade Receivables\n\
ACCNT\tInventory Asset\tINV\t1400\tHardware & Components Inventory\n\
ACCNT\tAccounts Payable (A/P)\tAP\t2000\tTrade Payables\n\
ACCNT\tService & Consulting Revenue\tINC\t4000\tEngineering Services\n\
ACCNT\tHardware Product Sales\tINC\t4100\tProduct Revenue\n\
ACCNT\tCost of Goods Sold\tCOGS\t5000\tDirect Hardware Cost\n\
ACCNT\tSoftware & Cloud Subscriptions\tEXP\t6700\tSaaS & Cloud Infrastructure\n\
!CUST\tNAME\tCOMPANYNAME\tBADDR1\n\
CUST\tCascade Robotics Inc\tCascade Robotics Inc\t400 Westlake Ave N, Seattle, WA\n\
CUST\tVertex Aerospace LLC\tVertex Aerospace LLC\t1200 Aviation Blvd, El Segundo, CA\n\
!VEND\tNAME\tCOMPANYNAME\tADDR1\n\
VEND\tSilicon Foundry Corp\tSilicon Foundry Corp\t2500 Augustine Dr, Santa Clara, CA\n\
VEND\tAWS Cloud Services\tAmazon Web Services\t410 Terry Ave N, Seattle, WA\n\
!INVITEM\tNAME\tINVITEMTYPE\tDESC\tPRICE\n\
INVITEM\tEmbedded Controller Rev4\tINVENTORY\tIndustrial ARM Controller Unit\t650.00\n\
INVITEM\tFirmware Engineering\tSERV\tSenior Embedded Rust Consulting\t200.00\n\
!CLASS\tNAME\n\
CLASS\tCommercial Division\n\
CLASS\tDefense & Aerospace\n\
!TRNS\tTRNSTYPE\tDATE\tACCNT\tNAME\tCLASS\tAMOUNT\tDOCNUM\tMEMO\n\
!SPL\tTRNSTYPE\tDATE\tACCNT\tNAME\tCLASS\tAMOUNT\tDOCNUM\tMEMO\n\
!ENDTRNS\n\
TRNS\tPURCHASE ORDER\t10/28/2026\tPurchase Orders\tSilicon Foundry Corp\tCommercial Division\t-12800.00\tPO-5001\tQ4 Embedded Controller Wafer Lot\n\
SPL\tPURCHASE ORDER\t10/28/2026\tInventory Asset\tSilicon Foundry Corp\tCommercial Division\t12800.00\tPO-5001\t20x Embedded Controller Rev4\n\
ENDTRNS\n\
TRNS\tESTIMATE\t10/29/2026\tEstimates\tCascade Robotics Inc\tCommercial Division\t16500.00\tEST-4001\tAutonomous Navigation Firmware Proposal\n\
SPL\tESTIMATE\t10/29/2026\tService & Consulting Revenue\tCascade Robotics Inc\tCommercial Division\t-16500.00\tEST-4001\tFirmware Engineering Proposal\n\
ENDTRNS\n\
TRNS\tINVOICE\t11/01/2026\tAccounts Receivable (A/R)\tVertex Aerospace LLC\tDefense & Aerospace\t24500.00\tINV-3001\tQ4 Avionics Telemetry Integration\n\
SPL\tINVOICE\t11/01/2026\tService & Consulting Revenue\tVertex Aerospace LLC\tDefense & Aerospace\t-18000.00\tINV-3001\tFirmware Engineering (90 hrs @ $200/hr)\n\
SPL\tINVOICE\t11/01/2026\tHardware Product Sales\tVertex Aerospace LLC\tDefense & Aerospace\t-6500.00\tINV-3001\t10x Embedded Controller Rev4\n\
ENDTRNS\n\
TRNS\tBILL\t11/02/2026\tAccounts Payable (A/P)\tSilicon Foundry Corp\tCommercial Division\t-9200.00\tBILL-801\tPCB Assembly Batch #42\n\
SPL\tBILL\t11/02/2026\tInventory Asset\tSilicon Foundry Corp\tCommercial Division\t6400.00\tBILL-801\tInventory Stock Replenishment\n\
SPL\tBILL\t11/02/2026\tCost of Goods Sold\tSilicon Foundry Corp\tDefense & Aerospace\t2800.00\tBILL-801\tDirect COGS for INV-3001\n\
ENDTRNS\n\
TRNS\tPAYMENT\t11/03/2026\tOperating Checking\tVertex Aerospace LLC\tDefense & Aerospace\t24500.00\tPMT-9001\tWire settlement for INV-3001\n\
SPL\tPAYMENT\t11/03/2026\tAccounts Receivable (A/R)\tVertex Aerospace LLC\tDefense & Aerospace\t-24500.00\tPMT-9001\tApplied to INV-3001\n\
ENDTRNS\n";

        match format.trim().to_uppercase().as_str() {
            "QBB_ENCRYPTED" | "QBB" => {
                let encrypted_bytes = pack_qbb_container(iif_sample, Some("quickbooks123"));
                (
                    "cascade_aerospace_2026_encrypted.qbb".to_string(),
                    format!("QBB_BASE64:{}", BASE64.encode(encrypted_bytes)),
                )
            }
            "QBO" | "OFX" => (
                "sample_chase_business_checking.qbo".to_string(),
                r#"OFXHEADER:100
DATA:OFXSGML
VERSION:102
<OFX>
<BANKMSGSRSV1>
<STMTTRNRS>
<STMTRS>
<CURDEF>USD
<BANKACCTFROM>
<BANKID>021000021
<ACCTID>884920119
<ACCTTYPE>CHECKING
</BANKACCTFROM>
<BANKTRANLIST>
<STMTTRN>
<TRNTYPE>CREDIT
<DTPOSTED>20261101120000
<TRNAMT>14500.00
<FITID>20261101001
<NAME>Cascade Robotics Inc
<MEMO>Retainer Invoice #INV-2045 Wire Payment
</STMTTRN>
<STMTTRN>
<TRNTYPE>DEBIT
<DTPOSTED>20261102120000
<TRNAMT>-1850.00
<FITID>20261102002
<NAME>AWS Cloud Services
<MEMO>November GPU & Compute Cluster Hosting
</STMTTRN>
<STMTTRN>
<TRNTYPE>DEBIT
<DTPOSTED>20261103120000
<TRNAMT>-3200.00
<FITID>20261103003
<NAME>Metro Commercial Properties
<MEMO>November Suite 400 Lease
</STMTTRN>
</BANKTRANLIST>
</STMTRS>
</STMTTRNRS>
</BANKMSGSRSV1>
</OFX>"#
                    .to_string(),
            ),
            _ => (
                "quickbooks_desktop_export.iif".to_string(),
                iif_sample.to_string(),
            ),
        }
    }
}

