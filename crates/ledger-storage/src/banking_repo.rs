use crate::LedgerStorage;
use chrono::{NaiveDate, Utc};
use ledger_core::{
     validate_iso_date, AcceptBankFeedItemInput, AccountSubtype, AccountType, BankFeedItem,
    BankFeedRule, BankReconciliationRecord, FinishReconciliationInput, FundsTransferRecord,
    ImportBankFeedInput, LedgerError, LedgerResult, Money, NewBankFeedRuleInput,
    NewFundsTransferInput, NewJournalEntryInput, NewJournalLineInput, ReconciliationCandidateLine,
    ReconciliationWorkspace,
};
use rusqlite::{params, OptionalExtension};
use std::str::FromStr;
use uuid::Uuid;

impl LedgerStorage {
    /// Seeds realistic QuickBooks-style Bank Feed Categorization Rules and sample downloaded Bank Feed transactions.
    pub fn seed_sample_banking_data(&mut self) -> LedgerResult<()> {
        let code_map = self.get_account_code_to_id_map()?;
        let get_id = |code: &str| -> Option<String> { code_map.get(code).cloned() };

        // 1. Seed default categorization rules
        let default_rules = [
            (
                "AWS / Cloud Hosting Rule",
                "AWS",
                "OUTFLOW",
                "Apex Cloud Services",
                "6700",
                Some("Enterprise"),
                10,
            ),
            (
                "GitHub & DevTools Rule",
                "GITHUB",
                "OUTFLOW",
                "GitHub Inc.",
                "6700",
                Some("R&D Internal"),
                20,
            ),
            (
                "Commercial Office Lease Rule",
                "METRO COMMERCIAL",
                "OUTFLOW",
                "Metro Commercial Properties",
                "6600",
                Some("Commercial"),
                30,
            ),
            (
                "Fiber & Electric Utilities Rule",
                "FIBER",
                "OUTFLOW",
                "City Fiber & Power",
                "6800",
                Some("Commercial"),
                40,
            ),
            (
                "Client Consulting Wire Rule",
                "HORIZON BIOTECH",
                "INFLOW",
                "Horizon Biotech",
                "4000",
                Some("Enterprise"),
                50,
            ),
        ];

        for (rule_name, match_text, direction, payee, acc_code, class_name, priority) in
            default_rules
        {
            if let Some(target_acc_id) = get_id(acc_code) {
                let _ = self.create_bank_feed_rule(NewBankFeedRuleInput {
                    rule_name: rule_name.to_string(),
                    match_text: match_text.to_string(),
                    direction: direction.to_string(),
                    assign_payee: payee.to_string(),
                    target_account_id: target_acc_id,
                    class_name: class_name.map(|s| s.to_string()),
                    auto_clear: true,
                    priority,
                });
            }
        }

        // 2. Mark initial October opening capital deposit (JE-0001 line on 1000) as CLEARED (*)
        //    so the user immediately sees cleared vs uncleared items in the Reconcile workspace.
        if let Some(bank_1000_id) = get_id("1000") {
            let line_ids: Vec<String> = {
                let mut stmt = self
                    .sqlite
                    .prepare(
                        "SELECT jl.id
                         FROM journal_lines jl
                         JOIN journal_entries je ON je.id = jl.journal_entry_id
                         WHERE jl.account_id = ?1
                           AND je.entry_number IN ('JE-0001', 'JE-0002', 'JE-0003')",
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;
                let rows = stmt
                    .query_map(params![bank_1000_id], |r| r.get::<_, String>(0))
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;
                rows.filter_map(Result::ok).collect()
            };
            for lid in line_ids {
                let _ = self.set_line_cleared_status(&lid, "CLEARED");
            }

            // 3. Import a sample Web Connect (.QBO) feed into 1000 Operating Checking
            let sample_qbo = Self::generate_sample_bank_feed_qbo();
            let _ = self.import_bank_feed(ImportBankFeedInput {
                bank_account_id: bank_1000_id,
                file_name: "chase_operating_nov2026.qbo".to_string(),
                content: sample_qbo,
            });
        }

        Ok(())
    }

    pub fn generate_sample_bank_feed_qbo() -> String {
        r#"OFXHEADER:100
DATA:OFXSGML
VERSION:102
<OFX>
<BANKMSGSRSV1>
<STMTTRNRS>
<STMTRS>
<CURDEF>USD
<BANKTRANLIST>
<STMTTRN>
<TRNTYPE>CREDIT
<DTPOSTED>20261018120000
<TRNAMT>12000.00
<FITID>FIT-20261018-ACME
<NAME>ACME MANUFACTURING WIRE
<MEMO>Partial wire payment Inv #INV-1001
</STMTTRN>
<STMTTRN>
<TRNTYPE>DEBIT
<DTPOSTED>20261103120000
<TRNAMT>-1800.00
<FITID>FIT-20261103-STUDIOK
<NAME>STUDIO K DESIGN ACH-9920
<MEMO>ACH Bill Payment Studio K Design LLC
</STMTTRN>
<STMTTRN>
<TRNTYPE>CHECK
<DTPOSTED>20261104120000
<TRNAMT>-450.00
<FITID>FIT-20261104-CHK5001
<NAME>CHECK #5001 STUDIO K DESIGN
<MEMO>Brand Iconography & Vector Asset Pack
</STMTTRN>
<STMTTRN>
<TRNTYPE>DEBIT
<DTPOSTED>20261104120000
<TRNAMT>-940.00
<FITID>FIT-20261104-AWS
<NAME>AWS CLOUD SERVICES US-EAST
<MEMO>November GPU & Production Kubernetes Cluster
</STMTTRN>
<STMTTRN>
<TRNTYPE>DEBIT
<DTPOSTED>20261104120000
<TRNAMT>-250.00
<FITID>FIT-20261104-GITHUB
<NAME>GITHUB ENTERPRISE CLOUD
<MEMO>Monthly CI/CD & Private Repositories
</STMTTRN>
<STMTTRN>
<TRNTYPE>CREDIT
<DTPOSTED>20261104120000
<TRNAMT>6800.00
<FITID>FIT-20261104-HORIZON
<NAME>HORIZON BIOTECH LABS ACH
<MEMO>November Embedded Telemetry Advisory Retainer
</STMTTRN>
</BANKTRANLIST>
</STMTRS>
</STMTTRNRS>
</BANKMSGSRSV1>
</OFX>"#
            .to_string()
    }

    pub fn list_bank_feed_rules(&self) -> LedgerResult<Vec<BankFeedRule>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT r.id, r.rule_name, r.match_text, r.direction, r.assign_payee,
                        r.target_account_id, a.code, a.name, r.class_name,
                        r.auto_clear, r.priority, r.is_active, r.created_at
                 FROM bank_feed_rules r
                 JOIN accounts a ON a.id = r.target_account_id
                 ORDER BY r.priority ASC, r.rule_name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(BankFeedRule {
                    id: row.get(0)?,
                    rule_name: row.get(1)?,
                    match_text: row.get(2)?,
                    direction: row.get(3)?,
                    assign_payee: row.get(4)?,
                    target_account_id: row.get(5)?,
                    target_account_code: row.get(6)?,
                    target_account_name: row.get(7)?,
                    class_name: row.get(8)?,
                    auto_clear: row.get::<_, i64>(9)? != 0,
                    priority: row.get(10)?,
                    is_active: row.get::<_, i64>(11)? != 0,
                    created_at: row.get(12)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn create_bank_feed_rule(&mut self, input: NewBankFeedRuleInput) -> LedgerResult<BankFeedRule> {
        if input.rule_name.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Rule name cannot be empty".to_string(),
            ));
        }
        if input.match_text.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Match text pattern cannot be empty".to_string(),
            ));
        }

        let dir = match input.direction.trim().to_uppercase().as_str() {
            "INFLOW" => "INFLOW",
            "OUTFLOW" => "OUTFLOW",
            _ => "ANY",
        };

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let class_name = input
            .class_name
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        self.sqlite
            .execute(
                "INSERT INTO bank_feed_rules (
                    id, rule_name, match_text, direction, assign_payee,
                    target_account_id, class_name, auto_clear, priority, is_active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10)",
                params![
                    id,
                    input.rule_name.trim(),
                    input.match_text.trim(),
                    dir,
                    input.assign_payee.trim(),
                    input.target_account_id.trim(),
                    class_name,
                    if input.auto_clear { 1 } else { 0 },
                    input.priority,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to create bank feed rule: {}", e)))?;

        self.list_bank_feed_rules()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| LedgerError::NotFound("Bank feed rule missing after insert".to_string()))
    }

    pub fn delete_bank_feed_rule(&mut self, rule_id: &str) -> LedgerResult<()> {
        self.sqlite
            .execute("DELETE FROM bank_feed_rules WHERE id = ?1", params![rule_id])
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        Ok(())
    }

    /// Parses `.qbo`/`.ofx`/`.qfx` or `.csv` statement transactions into `bank_feed_items`
    /// and returns the updated feed list for `bank_account_id`.
    pub fn import_bank_feed(&mut self, input: ImportBankFeedInput) -> LedgerResult<Vec<BankFeedItem>> {
        let bank_acc = self.get_account_with_balance(input.bank_account_id.trim())?;
        let content = if input.content.trim() == "SAMPLE_STATEMENT" || input.content.trim().is_empty()
        {
            Self::generate_sample_bank_feed_qbo()
        } else {
            input.content
        };

        let mut parsed_rows: Vec<(String, String, String, String, i64, String)> = Vec::new();
        if content.contains("<STMTTRN>") {
            let mut seq = 1usize;
            for block in content.split("<STMTTRN>").skip(1) {
                let end_idx = block.find("</STMTTRN>").unwrap_or(block.len());
                let inner = &block[..end_idx];

                let extract_tag = |tag: &str| -> String {
                    let open = format!("<{}>", tag);
                    if let Some(pos) = inner.find(&open) {
                        let rest = &inner[pos + open.len()..];
                        let end = rest.find(['<', '\r', '\n']).unwrap_or(rest.len());
                        rest[..end].trim().to_string()
                    } else {
                        String::new()
                    }
                };

                let raw_dt = extract_tag("DTPOSTED");
                let posted_date = parse_statement_date(&raw_dt);
                let amt_cents = Money::parse_decimal(&extract_tag("TRNAMT"))
                    .map(|m| m.cents())
                    .unwrap_or(0);
                if amt_cents == 0 {
                    continue;
                }
                let mut fit_id = extract_tag("FITID");
                if fit_id.is_empty() {
                    fit_id = format!("OFX-{}-{:04}", posted_date, seq);
                }
                seq += 1;
                let trn_type = {
                    let t = extract_tag("TRNTYPE");
                    if t.is_empty() {
                        if amt_cents > 0 {
                            "CREDIT".to_string()
                        } else {
                            "DEBIT".to_string()
                        }
                    } else {
                        t
                    }
                };
                let payee = extract_tag("NAME");
                let memo = extract_tag("MEMO");
                parsed_rows.push((fit_id, posted_date, payee, memo, amt_cents, trn_type));
            }
        } else {
            // Parse CSV: Date,Payee/Description,Memo,Amount (or Date,Description,Amount)
            for (idx, raw_line) in content.lines().enumerate() {
                let line = raw_line.trim();
                if line.is_empty()
                    || line.to_lowercase().starts_with("date,")
                    || line.to_lowercase().starts_with("posted")
                {
                    continue;
                }
                let cols: Vec<&str> = line.split(',').map(str::trim).collect();
                if cols.len() >= 3 {
                    let posted_date = parse_statement_date(cols[0]);
                    let payee = cols[1].trim_matches('"').to_string();
                    let (memo, amt_str) = if cols.len() >= 4 {
                        (cols[2].trim_matches('"').to_string(), cols[3])
                    } else {
                        (payee.clone(), cols[2])
                    };
                    if let Ok(m) = Money::parse_decimal(amt_str) {
                        if m.cents() != 0 {
                            let fit_id = format!("CSV-{}-{:04}", posted_date, idx + 1);
                            let trn_type = if m.cents() > 0 { "CREDIT" } else { "DEBIT" }.to_string();
                            parsed_rows.push((
                                fit_id,
                                posted_date,
                                payee,
                                memo,
                                m.cents(),
                                trn_type,
                            ));
                        }
                    }
                }
            }
        }

        let now = Utc::now().to_rfc3339();
        for (fit_id, posted_date, payee, memo, amount_cents, trn_type) in parsed_rows {
            self.sqlite
                .execute(
                    "INSERT INTO bank_feed_items (
                        id, bank_account_id, fit_id, posted_date, payee_name, memo,
                        amount_cents, trn_type, status, matched_journal_entry_id, matched_line_id, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'FOR_REVIEW', NULL, NULL, ?9)
                    ON CONFLICT(bank_account_id, fit_id) DO NOTHING",
                    params![
                        Uuid::new_v4().to_string(),
                        bank_acc.account.id,
                        fit_id,
                        posted_date,
                        payee,
                        memo,
                        amount_cents,
                        trn_type,
                        now
                    ],
                )
                .map_err(|e| LedgerError::Storage(format!("Failed to insert bank feed item: {}", e)))?;
        }

        self.list_bank_feed_items(Some(&bank_acc.account.id))
    }

    /// Lists bank feed items and runs real-time Auto-Match against existing posted GL entries
    /// as well as Categorization Rule suggestions for all `FOR_REVIEW` items.
    pub fn list_bank_feed_items(&self, bank_account_id: Option<&str>) -> LedgerResult<Vec<BankFeedItem>> {
        let rules = self.list_bank_feed_rules()?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT f.id, f.bank_account_id, a.code, a.name, a.account_type,
                        f.fit_id, f.posted_date, f.payee_name, f.memo, f.amount_cents,
                        f.trn_type, f.status, f.matched_journal_entry_id, je.entry_number,
                        f.matched_line_id, f.created_at
                 FROM bank_feed_items f
                 JOIN accounts a ON a.id = f.bank_account_id
                 LEFT JOIN journal_entries je ON je.id = f.matched_journal_entry_id
                 WHERE (?1 IS NULL OR f.bank_account_id = ?1)
                 ORDER BY f.posted_date DESC, f.created_at DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let raw_rows = stmt
            .query_map(params![bank_account_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, i64>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, Option<String>>(12)?,
                    row.get::<_, Option<String>>(13)?,
                    row.get::<_, Option<String>>(14)?,
                    row.get::<_, String>(15)?,
                ))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut items = Vec::new();
        for r in raw_rows {
            let (
                id,
                acc_id,
                acc_code,
                acc_name,
                acc_type_str,
                fit_id,
                posted_date,
                payee_name,
                memo,
                amount_cents,
                trn_type,
                status,
                mut matched_je_id,
                mut matched_entry_num,
                mut matched_line_id,
                created_at,
            ) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;

            let is_liability = acc_type_str == "LIABILITY";

            // 1. If FOR_REVIEW and not yet linked, search for an existing posted GL line on `acc_id`
            //    with the exact signed amount within ±10 days.
            if status == "FOR_REVIEW" && matched_je_id.is_none() {
                if let Some((je_id, je_num, line_id)) = self.find_matching_gl_line(
                    &acc_id,
                    is_liability,
                    &posted_date,
                    amount_cents,
                )? {
                    matched_je_id = Some(je_id);
                    matched_entry_num = Some(je_num);
                    matched_line_id = Some(line_id);
                }
            }

            // 2. Evaluate Categorization Rules against `payee_name` + `memo`
            let mut suggested_rule_id = None;
            let mut suggested_rule_name = None;
            let mut suggested_payee = None;
            let mut suggested_account_id = None;
            let mut suggested_account_code = None;
            let mut suggested_account_name = None;
            let mut suggested_class_name = None;

            let combined_text = format!("{} {}", payee_name, memo).to_lowercase();
            let item_dir = if amount_cents >= 0 {
                "INFLOW"
            } else {
                "OUTFLOW"
            };

            for rule in &rules {
                if !rule.is_active {
                    continue;
                }
                if rule.direction != "ANY" && rule.direction != item_dir {
                    continue;
                }
                if combined_text.contains(&rule.match_text.to_lowercase()) {
                    suggested_rule_id = Some(rule.id.clone());
                    suggested_rule_name = Some(rule.rule_name.clone());
                    suggested_payee = Some(if rule.assign_payee.is_empty() {
                        payee_name.clone()
                    } else {
                        rule.assign_payee.clone()
                    });
                    suggested_account_id = Some(rule.target_account_id.clone());
                    suggested_account_code = Some(rule.target_account_code.clone());
                    suggested_account_name = Some(rule.target_account_name.clone());
                    suggested_class_name = rule.class_name.clone();
                    break;
                }
            }

            items.push(BankFeedItem {
                id,
                bank_account_id: acc_id,
                bank_account_code: acc_code,
                bank_account_name: acc_name,
                fit_id,
                posted_date,
                payee_name,
                memo,
                amount_cents,
                trn_type,
                status,
                matched_journal_entry_id: matched_je_id,
                matched_entry_number: matched_entry_num,
                matched_line_id,
                suggested_rule_id,
                suggested_rule_name,
                suggested_payee,
                suggested_account_id,
                suggested_account_code,
                suggested_account_name,
                suggested_class_name,
                created_at,
            });
        }

        Ok(items)
    }

    fn find_matching_gl_line(
        &self,
        account_id: &str,
        is_liability: bool,
        posted_date: &str,
        amount_cents: i64,
    ) -> LedgerResult<Option<(String, String, String)>> {
        // For Asset/Bank accounts: inflow (+amount) = Debit, outflow (-amount) = Credit.
        // For Credit Card (Liability) accounts: charge (-amount) = Credit, payment (+amount) = Debit.
        let (expected_debit, expected_credit) = if !is_liability {
            if amount_cents >= 0 {
                (amount_cents, 0)
            } else {
                (0, amount_cents.abs())
            }
        } else if amount_cents >= 0 {
            (amount_cents, 0)
        } else {
            (0, amount_cents.abs())
        };

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT je.id, je.entry_number, jl.id, je.entry_date
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 WHERE jl.account_id = ?1
                   AND je.status = 'POSTED'
                   AND jl.debit_cents = ?2
                   AND jl.credit_cents = ?3
                 ORDER BY ABS(julianday(je.entry_date) - julianday(?4)) ASC
                 LIMIT 1",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let candidate = stmt
            .query_row(
                params![account_id, expected_debit, expected_credit, posted_date],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        if let Some((je_id, je_num, line_id, entry_date)) = candidate {
            if let (Ok(d1), Ok(d2)) = (
                NaiveDate::parse_from_str(posted_date, "%Y-%m-%d"),
                NaiveDate::parse_from_str(&entry_date, "%Y-%m-%d"),
            ) {
                if (d1 - d2).num_days().abs() <= 14 {
                    return Ok(Some((je_id, je_num, line_id)));
                }
            } else {
                return Ok(Some((je_id, je_num, line_id)));
            }
        }

        Ok(None)
    }

    /// Accepts, matches, or excludes a downloaded Bank Feed item.
    pub fn accept_bank_feed_item(
        &mut self,
        input: AcceptBankFeedItemInput,
    ) -> LedgerResult<BankFeedItem> {
        let all = self.list_bank_feed_items(None)?;
        let item = all
            .into_iter()
            .find(|i| i.id == input.feed_item_id)
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Bank feed item '{}' not found", input.feed_item_id))
            })?;

        let action = input.action.trim().to_uppercase();
        match action.as_str() {
            "EXCLUDE" => {
                self.sqlite
                    .execute(
                        "UPDATE bank_feed_items SET status = 'EXCLUDED' WHERE id = ?1",
                        params![item.id],
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;
            }
            "MATCH_EXISTING" => {
                let je_id = input
                    .matched_journal_entry_id
                    .or(item.matched_journal_entry_id.clone())
                    .ok_or_else(|| {
                        LedgerError::Validation(
                            "No matching Journal Entry found for this bank feed item".to_string(),
                        )
                    })?;

                let line_id: Option<String> = if let Some(ref lid) = item.matched_line_id {
                    Some(lid.clone())
                } else {
                    self.sqlite
                        .query_row(
                            "SELECT id FROM journal_lines WHERE journal_entry_id = ?1 AND account_id = ?2 LIMIT 1",
                            params![je_id, item.bank_account_id],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(|e| LedgerError::Storage(e.to_string()))?
                };

                self.sqlite
                    .execute(
                        "UPDATE bank_feed_items
                         SET status = 'MATCHED', matched_journal_entry_id = ?1, matched_line_id = ?2
                         WHERE id = ?3",
                        params![je_id, line_id, item.id],
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;

                if let Some(lid) = line_id {
                    self.set_line_cleared_status(&lid, "CLEARED")?;
                }
            }
            "ADD_NEW" => {
                let target_acc_id = input
                    .target_account_id
                    .or(item.suggested_account_id.clone())
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| {
                        LedgerError::Validation(
                            "Please select a target offset account to categorize this bank feed item"
                                .to_string(),
                        )
                    })?;

                let bank_acc = self.get_account_with_balance(&item.bank_account_id)?;
                let is_liability = bank_acc.account.account_type == AccountType::Liability;
                let abs_amt = item.amount_cents.abs();

                let (bank_dr, bank_cr, target_dr, target_cr) = if !is_liability {
                    if item.amount_cents >= 0 {
                        (abs_amt, 0, 0, abs_amt)
                    } else {
                        (0, abs_amt, abs_amt, 0)
                    }
                } else if item.amount_cents >= 0 {
                    (abs_amt, 0, 0, abs_amt)
                } else {
                    (0, abs_amt, abs_amt, 0)
                };

                let payee = input
                    .payee_name
                    .or(item.suggested_payee.clone())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| item.payee_name.clone());
                let memo = input
                    .memo
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| {
                        if item.memo.is_empty() {
                            payee.clone()
                        } else {
                            format!("{} — {}", payee, item.memo)
                        }
                    });

                let je = self.create_journal_entry(NewJournalEntryInput {
                    entry_number: None,
                    entry_date: item.posted_date.clone(),
                    memo: memo.clone(),
                    post_immediately: true,
                    source_type: Some("BANK_FEED".to_string()),
                    lines: vec![
                        NewJournalLineInput {
                            account_id: item.bank_account_id.clone(),
                            description: memo.clone(),
                            debit_cents: bank_dr,
                            credit_cents: bank_cr,
                        },
                        NewJournalLineInput {
                            account_id: target_acc_id,
                            description: memo,
                            debit_cents: target_dr,
                            credit_cents: target_cr,
                        },
                    ],
                })?;

                let bank_line_id = je
                    .lines
                    .iter()
                    .find(|l| l.account_id == item.bank_account_id)
                    .map(|l| l.id.clone());

                self.sqlite
                    .execute(
                        "UPDATE bank_feed_items
                         SET status = 'ADDED', matched_journal_entry_id = ?1, matched_line_id = ?2
                         WHERE id = ?3",
                        params![je.id, bank_line_id, item.id],
                    )
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;

                if let Some(lid) = bank_line_id {
                    self.set_line_cleared_status(&lid, "CLEARED")?;
                }
            }
            other => {
                return Err(LedgerError::Validation(format!(
                    "Unsupported bank feed action '{}'",
                    other
                )))
            }
        }

        self.list_bank_feed_items(Some(&item.bank_account_id))?
            .into_iter()
            .find(|i| i.id == item.id)
            .ok_or_else(|| LedgerError::NotFound("Bank feed item missing after update".to_string()))
    }

    /// Sets the cleared status (`UNCLEARED`, `CLEARED`, `RECONCILED`) on a `journal_lines` row.
    pub fn set_line_cleared_status(&mut self, line_id: &str, status: &str) -> LedgerResult<String> {
        let norm = match status.trim().to_uppercase().as_str() {
            "CLEARED" | "*" => "CLEARED",
            "RECONCILED" | "R" | "✓" => "RECONCILED",
            _ => "UNCLEARED",
        };
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO journal_line_clearance (line_id, cleared_status, reconciliation_id, updated_at)
                 VALUES (?1, ?2, NULL, ?3)
                 ON CONFLICT(line_id) DO UPDATE SET
                    cleared_status = excluded.cleared_status,
                    updated_at = excluded.updated_at",
                params![line_id.trim(), norm, now],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        Ok(norm.to_string())
    }

    /// Builds the QuickBooks Desktop-style Split-Pane Reconciliation Workspace for a Bank or Credit Card account.
    pub fn get_reconciliation_workspace(
        &self,
        account_id: &str,
        statement_date: &str,
    ) -> LedgerResult<ReconciliationWorkspace> {
        let date_bound = if statement_date.trim().is_empty() {
            "2099-12-31".to_string()
        } else {
            validate_iso_date(statement_date)?;
            statement_date.trim().to_string()
        };

        let acc_with_bal = self.get_account_with_balance(account_id.trim())?;
        let acc = &acc_with_bal.account;
        let is_liability = acc.account_type == AccountType::Liability;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT jl.id, je.id, je.entry_number, je.entry_date, je.source_type,
                        je.memo, jl.description, jl.debit_cents, jl.credit_cents,
                        COALESCE(jlc.cleared_status, 'UNCLEARED') AS cleared_status
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 LEFT JOIN journal_line_clearance jlc ON jlc.line_id = jl.id
                 WHERE jl.account_id = ?1
                   AND je.status = 'POSTED'
                   AND je.entry_date <= ?2
                 ORDER BY je.entry_date ASC, je.entry_number ASC, jl.line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![acc.id, date_bound], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, String>(9)?,
                ))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut beginning_balance_cents = 0i64;
        let mut reconciled_count = 0usize;
        let mut outflows = Vec::new();
        let mut inflows = Vec::new();
        let mut cleared_outflows_count = 0usize;
        let mut cleared_outflows_cents = 0i64;
        let mut cleared_inflows_count = 0usize;
        let mut cleared_inflows_cents = 0i64;

        for r in rows {
            let (
                line_id,
                journal_entry_id,
                entry_number,
                entry_date,
                source_type,
                memo,
                line_description,
                debit_cents,
                credit_cents,
                cleared_status,
            ) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;

            let signed_change = acc.normal_balance.compute_balance(debit_cents, credit_cents);

            if cleared_status == "RECONCILED" {
                beginning_balance_cents += signed_change;
                reconciled_count += 1;
                continue;
            }

            // For Bank/Asset accounts: Credits are Outflows (Checks & Payments), Debits are Inflows (Deposits & Credits).
            // For Credit Card (Liability) accounts: Debits are Payments, Credits are Charges.
            // In QuickBooks Reconcile: Left pane = Checks, Payments & Charges; Right pane = Deposits & Other Credits.
            let is_outflow = if !is_liability {
                credit_cents > 0
            } else {
                credit_cents > 0
            };
            let amount_cents = if debit_cents > 0 {
                debit_cents
            } else {
                credit_cents
            };

            if cleared_status == "CLEARED" {
                if is_outflow {
                    cleared_outflows_count += 1;
                    cleared_outflows_cents += amount_cents;
                } else {
                    cleared_inflows_count += 1;
                    cleared_inflows_cents += amount_cents;
                }
            }

            let candidate = ReconciliationCandidateLine {
                line_id,
                journal_entry_id,
                entry_number,
                entry_date,
                source_type,
                memo,
                line_description,
                debit_cents,
                credit_cents,
                is_outflow,
                amount_cents,
                cleared_status,
            };

            if is_outflow {
                outflows.push(candidate);
            } else {
                inflows.push(candidate);
            }
        }

        let cleared_balance_cents = if !is_liability {
            beginning_balance_cents + cleared_inflows_cents - cleared_outflows_cents
        } else {
            beginning_balance_cents + cleared_outflows_cents - cleared_inflows_cents
        };

        Ok(ReconciliationWorkspace {
            account_id: acc.id.clone(),
            account_code: acc.code.clone(),
            account_name: acc.name.clone(),
            account_subtype: acc.account_subtype,
            statement_date: date_bound,
            beginning_balance_cents,
            reconciled_count,
            outflows,
            inflows,
            cleared_outflows_count,
            cleared_outflows_cents,
            cleared_inflows_count,
            cleared_inflows_cents,
            cleared_balance_cents,
            register_ending_balance_cents: acc_with_bal.balance_cents,
        })
    }

    /// Completes a Bank or Credit Card Reconciliation once `Cleared Balance == Statement Ending Balance` (`Difference == $0.00`).
    pub fn finish_reconciliation(
        &mut self,
        input: FinishReconciliationInput,
    ) -> LedgerResult<BankReconciliationRecord> {
        validate_iso_date(&input.statement_date)?;
        let acc_with_bal = self.get_account_with_balance(input.account_id.trim())?;
        let acc = &acc_with_bal.account;
        let is_liability = acc.account_type == AccountType::Liability;

        let mut all_cleared_ids: Vec<String> = input.cleared_line_ids.clone();

        // 1. Optional Bank Service Charge entry
        if input.service_charge_cents > 0 {
            let sc_acc_id = input
                .service_charge_account_id
                .clone()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    LedgerError::Validation(
                        "Service Charge expense account is required when Service Charge > $0.00"
                            .to_string(),
                    )
                })?;
            let sc_date = input
                .service_charge_date
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| input.statement_date.clone());

            let je = self.create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: sc_date,
                memo: format!("Bank Statement Service Charge ({})", input.statement_date),
                post_immediately: true,
                source_type: Some("RECONCILIATION_ADJ".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: sc_acc_id,
                        description: "Bank service charge".to_string(),
                        debit_cents: input.service_charge_cents,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: acc.id.clone(),
                        description: "Bank service charge".to_string(),
                        debit_cents: 0,
                        credit_cents: input.service_charge_cents,
                    },
                ],
            })?;
            if let Some(bank_line) = je.lines.iter().find(|l| l.account_id == acc.id) {
                all_cleared_ids.push(bank_line.id.clone());
            }
        }

        // 2. Optional Interest Earned entry
        if input.interest_earned_cents > 0 {
            let int_acc_id = input
                .interest_earned_account_id
                .clone()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    LedgerError::Validation(
                        "Interest Earned income account is required when Interest Earned > $0.00"
                            .to_string(),
                    )
                })?;
            let int_date = input
                .interest_earned_date
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| input.statement_date.clone());

            let je = self.create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: int_date,
                memo: format!("Bank Statement Interest Earned ({})", input.statement_date),
                post_immediately: true,
                source_type: Some("RECONCILIATION_ADJ".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: acc.id.clone(),
                        description: "Statement interest earned".to_string(),
                        debit_cents: input.interest_earned_cents,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: int_acc_id,
                        description: "Statement interest earned".to_string(),
                        debit_cents: 0,
                        credit_cents: input.interest_earned_cents,
                    },
                ],
            })?;
            if let Some(bank_line) = je.lines.iter().find(|l| l.account_id == acc.id) {
                all_cleared_ids.push(bank_line.id.clone());
            }
        }

        // Sync cleared status for selected line IDs before computing final reconciliation balance
        let ws_initial = self.get_reconciliation_workspace(&acc.id, &input.statement_date)?;
        for cand in ws_initial.outflows.iter().chain(ws_initial.inflows.iter()) {
            let should_clear = all_cleared_ids.contains(&cand.line_id);
            let target_status = if should_clear { "CLEARED" } else { "UNCLEARED" };
            if cand.cleared_status != target_status {
                self.set_line_cleared_status(&cand.line_id, target_status)?;
            }
        }

        let ws = self.get_reconciliation_workspace(&acc.id, &input.statement_date)?;
        let diff = ws.cleared_balance_cents - input.statement_ending_balance_cents;
        if diff != 0 {
            return Err(LedgerError::Validation(format!(
                "Cannot finish reconciliation while Difference is non-zero (Cleared: {}, Statement Ending: {}, Difference: {} cents)",
                ws.cleared_balance_cents, input.statement_ending_balance_cents, diff
            )));
        }

        let rec_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO bank_reconciliations (
                    id, account_id, statement_date, beginning_balance_cents, ending_balance_cents,
                    cleared_inflows_count, cleared_inflows_cents,
                    cleared_outflows_count, cleared_outflows_cents,
                    service_charge_cents, interest_earned_cents, reconciled_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    rec_id,
                    acc.id,
                    input.statement_date.trim(),
                    ws.beginning_balance_cents,
                    input.statement_ending_balance_cents,
                    ws.cleared_inflows_count as i64,
                    ws.cleared_inflows_cents,
                    ws.cleared_outflows_count as i64,
                    ws.cleared_outflows_cents,
                    input.service_charge_cents,
                    input.interest_earned_cents,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to save reconciliation: {}", e)))?;

        for lid in &all_cleared_ids {
            self.sqlite
                .execute(
                    "INSERT INTO journal_line_clearance (line_id, cleared_status, reconciliation_id, updated_at)
                     VALUES (?1, 'RECONCILED', ?2, ?3)
                     ON CONFLICT(line_id) DO UPDATE SET
                        cleared_status = 'RECONCILED',
                        reconciliation_id = excluded.reconciliation_id,
                        updated_at = excluded.updated_at",
                    params![lid, rec_id, now],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        Self::record_audit(
            &self.sqlite,
            "ACCOUNT_RECONCILED",
            "RECONCILIATION",
            &rec_id,
            &format!(
                "Reconciled {} ({}) as of {} — Ending Balance {} cents ({} inflows, {} outflows)",
                acc.name,
                acc.code,
                input.statement_date.trim(),
                input.statement_ending_balance_cents,
                ws.cleared_inflows_count,
                ws.cleared_outflows_count
            ),
        )?;

        let _ = is_liability;
        self.list_reconciliations(Some(&acc.id))?
            .into_iter()
            .find(|r| r.id == rec_id)
            .ok_or_else(|| LedgerError::NotFound("Reconciliation record missing".to_string()))
    }

    pub fn list_reconciliations(
        &self,
        account_id: Option<&str>,
    ) -> LedgerResult<Vec<BankReconciliationRecord>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT r.id, r.account_id, a.code, a.name, r.statement_date,
                        r.beginning_balance_cents, r.ending_balance_cents,
                        r.cleared_inflows_count, r.cleared_inflows_cents,
                        r.cleared_outflows_count, r.cleared_outflows_cents,
                        r.service_charge_cents, r.interest_earned_cents, r.reconciled_at
                 FROM bank_reconciliations r
                 JOIN accounts a ON a.id = r.account_id
                 WHERE (?1 IS NULL OR r.account_id = ?1)
                 ORDER BY r.statement_date DESC, r.reconciled_at DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![account_id], |row| {
                Ok(BankReconciliationRecord {
                    id: row.get(0)?,
                    account_id: row.get(1)?,
                    account_code: row.get(2)?,
                    account_name: row.get(3)?,
                    statement_date: row.get(4)?,
                    beginning_balance_cents: row.get(5)?,
                    ending_balance_cents: row.get(6)?,
                    cleared_inflows_count: row.get::<_, i64>(7)? as usize,
                    cleared_inflows_cents: row.get(8)?,
                    cleared_outflows_count: row.get::<_, i64>(9)? as usize,
                    cleared_outflows_cents: row.get(10)?,
                    service_charge_cents: row.get(11)?,
                    interest_earned_cents: row.get(12)?,
                    reconciled_at: row.get(13)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    /// Transfers funds between two accounts (`Banking -> Transfer Funds Between Accounts`) and posts a balanced `TRANSFER` journal entry.
    pub fn create_funds_transfer(
        &mut self,
        input: NewFundsTransferInput,
    ) -> LedgerResult<FundsTransferRecord> {
        validate_iso_date(&input.transfer_date)?;
        if input.amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Transfer amount must be greater than $0.00".to_string(),
            ));
        }
        if input.from_account_id.trim() == input.to_account_id.trim() {
            return Err(LedgerError::Validation(
                "Transfer From and Transfer To accounts must be different".to_string(),
            ));
        }

        let from_acc = self.get_account_with_balance(input.from_account_id.trim())?;
        let to_acc = self.get_account_with_balance(input.to_account_id.trim())?;

        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM funds_transfers", [], |r| r.get(0))
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        let transfer_number = format!("TRF-{:04}", count + 1);

        let memo = if input.memo.trim().is_empty() {
            format!(
                "Funds transfer from {} to {}",
                from_acc.account.name, to_acc.account.name
            )
        } else {
            input.memo.trim().to_string()
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.transfer_date.trim().to_string(),
            memo: memo.clone(),
            post_immediately: true,
            source_type: Some("TRANSFER".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: to_acc.account.id.clone(),
                    description: memo.clone(),
                    debit_cents: input.amount_cents,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: from_acc.account.id.clone(),
                    description: memo.clone(),
                    debit_cents: 0,
                    credit_cents: input.amount_cents,
                },
            ],
        })?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO funds_transfers (
                    id, transfer_number, transfer_date, from_account_id, to_account_id,
                    amount_cents, memo, journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    transfer_number,
                    input.transfer_date.trim(),
                    from_acc.account.id,
                    to_acc.account.id,
                    input.amount_cents,
                    memo,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to save funds transfer: {}", e)))?;

        let _ = AccountSubtype::from_str("BANK");
        self.list_funds_transfers()?
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| LedgerError::NotFound("Funds transfer missing after insert".to_string()))
    }

    pub fn list_funds_transfers(&self) -> LedgerResult<Vec<FundsTransferRecord>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT t.id, t.transfer_number, t.transfer_date,
                        t.from_account_id, af.code, af.name,
                        t.to_account_id, at.code, at.name,
                        t.amount_cents, t.memo, t.journal_entry_id, t.created_at
                 FROM funds_transfers t
                 JOIN accounts af ON af.id = t.from_account_id
                 JOIN accounts at ON at.id = t.to_account_id
                 ORDER BY t.transfer_date DESC, t.created_at DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(FundsTransferRecord {
                    id: row.get(0)?,
                    transfer_number: row.get(1)?,
                    transfer_date: row.get(2)?,
                    from_account_id: row.get(3)?,
                    from_account_code: row.get(4)?,
                    from_account_name: row.get(5)?,
                    to_account_id: row.get(6)?,
                    to_account_code: row.get(7)?,
                    to_account_name: row.get(8)?,
                    amount_cents: row.get(9)?,
                    memo: row.get(10)?,
                    journal_entry_id: row.get(11)?,
                    created_at: row.get(12)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }
}

fn parse_statement_date(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 8 {
        return format!("{}-{}-{}", &digits[0..4], &digits[4..6], &digits[6..8]);
    }
    if trimmed.contains('/') {
        let parts: Vec<&str> = trimmed.split('/').collect();
        if parts.len() == 3 {
            let m: u32 = parts[0].parse().unwrap_or(1);
            let d: u32 = parts[1].parse().unwrap_or(1);
            let mut y: u32 = parts[2].parse().unwrap_or(2026);
            if y < 100 {
                y += 2000;
            }
            return format!("{:04}-{:02}-{:02}", y, m.clamp(1, 12), d.clamp(1, 31));
        }
    }
    if trimmed.len() >= 10 && trimmed.chars().nth(4) == Some('-') {
        return trimmed[0..10].to_string();
    }
    "2026-11-04".to_string()
}

