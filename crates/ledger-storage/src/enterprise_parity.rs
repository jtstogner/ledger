use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{
    validate_iso_date, JournalEntry, LedgerError, LedgerResult, NewJournalEntryInput,
    NewJournalLineInput, NewPurchaseOrderInput, NewPurchaseOrderLineInput, PurchaseOrder,
    ReportEngine,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

fn hash_secret(secret: &str) -> String {
    // Dependency-free 128-bit salted FNV-1a mix for offline closing-date PIN/password verification.
    let salted = format!("ledger-closing-v1::{secret}");
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for b in salted.as_bytes() {
        h1 ^= *b as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 = h2.wrapping_mul(0x100000001b3);
        h2 ^= (*b as u64).rotate_left(3);
    }
    format!("{h1:016x}{h2:016x}")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MileageLog {
    pub id: String,
    pub trip_date: String,
    pub vehicle_name: String,
    pub odometer_start: i64,
    pub odometer_end: i64,
    pub total_miles_hundredths: i64,
    pub rate_cents_per_mile: i64,
    pub deductible_cents: i64,
    pub customer_id: Option<String>,
    pub customer_name: Option<String>,
    pub is_billable: bool,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMileageLogInput {
    pub trip_date: String,
    pub vehicle_name: String,
    pub odometer_start: i64,
    pub odometer_end: i64,
    pub total_miles_hundredths: Option<i64>,
    pub rate_cents_per_mile: i64,
    pub customer_id: Option<String>,
    pub is_billable: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryLot {
    pub id: String,
    pub item_id: String,
    pub item_name: String,
    pub lot_or_serial: String,
    pub warehouse_bin: String,
    pub quantity_hundredths: i64,
    pub expiration_date: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewInventoryLotInput {
    pub item_id: String,
    pub lot_or_serial: String,
    pub warehouse_bin: String,
    pub quantity_hundredths: i64,
    pub expiration_date: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountantsCopyPackage {
    pub company_name: String,
    pub legal_name: String,
    pub currency_code: String,
    pub closing_date: Option<String>,
    pub exported_at: String,
    pub account_count: usize,
    pub trial_balance_debit_cents: i64,
    pub trial_balance_credit_cents: i64,
    pub sample_adjustments_schema: Vec<NewJournalEntryInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountantAdjustmentImportResult {
    pub imported_count: usize,
    pub entry_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payroll941Preview {
    pub year: i32,
    pub quarter: u8,
    pub paycheck_count: usize,
    pub total_wages_cents: i64,
    pub federal_income_tax_withheld_cents: i64,
    pub taxable_ss_wages_cents: i64,
    pub ss_tax_cents: i64,
    pub taxable_medicare_wages_cents: i64,
    pub medicare_tax_cents: i64,
    pub total_taxes_before_adjustments_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollW2Row {
    pub employee_id: String,
    pub employee_name: String,
    pub box1_wages_cents: i64,
    pub box2_fed_tax_cents: i64,
    pub box3_ss_wages_cents: i64,
    pub box4_ss_tax_cents: i64,
    pub box5_medicare_wages_cents: i64,
    pub box6_medicare_tax_cents: i64,
    pub box17_state_tax_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollTaxFormsPreview {
    pub year: i32,
    pub quarter: u8,
    pub form_941: Payroll941Preview,
    pub w2_rows: Vec<PayrollW2Row>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FxRevaluationRow {
    pub currency_code: String,
    pub currency_name: String,
    pub symbol: String,
    pub rate_to_usd_micros: i64,
    pub updated_at: String,
    pub foreign_exposure_cents: i64,
    pub usd_equivalent_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FxRevaluationPreview {
    pub base_currency: String,
    pub rates: Vec<FxRevaluationRow>,
    pub total_usd_equivalent_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostFxRevaluationInput {
    pub revaluation_date: String,
    pub currency_code: String,
    pub foreign_amount_cents: i64,
    pub original_rate_micros: i64,
    pub current_rate_micros: i64,
    pub fx_account_id: String,
    pub gain_loss_account_id: String,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FxRevaluationResult {
    pub journal_entry: JournalEntry,
    pub gain_loss_cents: i64,
    pub original_usd_cents: i64,
    pub revalued_usd_cents: i64,
}

impl LedgerStorage {
    pub fn list_mileage_logs(&self) -> LedgerResult<Vec<MileageLog>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, trip_date, vehicle_name, odometer_start, odometer_end,
                        total_miles_hundredths, rate_cents_per_mile, deductible_cents,
                        customer_id, customer_name, is_billable, notes, created_at
                 FROM mileage_logs
                 ORDER BY trip_date DESC, created_at DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(MileageLog {
                    id: r.get(0)?,
                    trip_date: r.get(1)?,
                    vehicle_name: r.get(2)?,
                    odometer_start: r.get(3)?,
                    odometer_end: r.get(4)?,
                    total_miles_hundredths: r.get(5)?,
                    rate_cents_per_mile: r.get(6)?,
                    deductible_cents: r.get(7)?,
                    customer_id: r.get(8)?,
                    customer_name: r.get(9)?,
                    is_billable: r.get::<_, i64>(10)? != 0,
                    notes: r.get(11)?,
                    created_at: r.get(12)?,
                })
            })
            .map_err(db_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_err)
    }

    pub fn create_mileage_log(&self, input: NewMileageLogInput) -> LedgerResult<MileageLog> {
        validate_iso_date(&input.trip_date)?;
        if input.vehicle_name.trim().is_empty() {
            return Err(LedgerError::Validation("Vehicle name is required".into()));
        }
        let total_miles_hundredths = match input.total_miles_hundredths {
            Some(m) if m > 0 => m,
            _ => {
                if input.odometer_end > input.odometer_start {
                    (input.odometer_end - input.odometer_start) * 100
                } else {
                    return Err(LedgerError::Validation(
                        "Provide positive total miles or odometer end > start".into(),
                    ));
                }
            }
        };
        let rate = input.rate_cents_per_mile.max(0);
        let deductible_cents = ((total_miles_hundredths as i128 * rate as i128) / 100) as i64;
        let customer_name: Option<String> = match &input.customer_id {
            Some(cid) if !cid.trim().is_empty() => self
                .sqlite
                .query_row(
                    "SELECT name FROM customers WHERE id = ?1",
                    params![cid],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?,
            _ => None,
        };
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let cid_opt = input.customer_id.filter(|s| !s.trim().is_empty());
        self.sqlite
            .execute(
                "INSERT INTO mileage_logs (
                    id, trip_date, vehicle_name, odometer_start, odometer_end,
                    total_miles_hundredths, rate_cents_per_mile, deductible_cents,
                    customer_id, customer_name, is_billable, notes, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    id,
                    input.trip_date,
                    input.vehicle_name.trim(),
                    input.odometer_start,
                    input.odometer_end,
                    total_miles_hundredths,
                    rate,
                    deductible_cents,
                    cid_opt,
                    customer_name,
                    if input.is_billable { 1 } else { 0 },
                    input.notes.trim(),
                    now,
                ],
            )
            .map_err(db_err)?;
        Self::record_audit(
            &self.sqlite,
            "CREATE_MILEAGE_LOG",
            "MILEAGE",
            &id,
            &format!(
                "Logged {:.2} mi for {} ({})",
                total_miles_hundredths as f64 / 100.0,
                input.vehicle_name.trim(),
                input.trip_date
            ),
        )?;
        Ok(MileageLog {
            id,
            trip_date: input.trip_date,
            vehicle_name: input.vehicle_name.trim().to_string(),
            odometer_start: input.odometer_start,
            odometer_end: input.odometer_end,
            total_miles_hundredths,
            rate_cents_per_mile: rate,
            deductible_cents,
            customer_id: cid_opt,
            customer_name,
            is_billable: input.is_billable,
            notes: input.notes.trim().to_string(),
            created_at: now,
        })
    }

    pub fn list_inventory_lots(&self, item_id: Option<&str>) -> LedgerResult<Vec<InventoryLot>> {
        let mut stmt = if item_id.is_some() {
            self.sqlite
                .prepare(
                    "SELECT id, item_id, item_name, lot_or_serial, warehouse_bin,
                            quantity_hundredths, expiration_date, notes, created_at
                     FROM inventory_lots WHERE item_id = ?1 ORDER BY created_at DESC",
                )
                .map_err(db_err)?
        } else {
            self.sqlite
                .prepare(
                    "SELECT id, item_id, item_name, lot_or_serial, warehouse_bin,
                            quantity_hundredths, expiration_date, notes, created_at
                     FROM inventory_lots ORDER BY created_at DESC",
                )
                .map_err(db_err)?
        };
        let mapper = |r: &rusqlite::Row<'_>| {
            Ok(InventoryLot {
                id: r.get(0)?,
                item_id: r.get(1)?,
                item_name: r.get(2)?,
                lot_or_serial: r.get(3)?,
                warehouse_bin: r.get(4)?,
                quantity_hundredths: r.get(5)?,
                expiration_date: r.get(6)?,
                notes: r.get(7)?,
                created_at: r.get(8)?,
            })
        };
        let rows = if let Some(iid) = item_id {
            stmt.query_map(params![iid], mapper).map_err(db_err)?
        } else {
            stmt.query_map([], mapper).map_err(db_err)?
        };
        rows.collect::<Result<Vec<_>, _>>().map_err(db_err)
    }

    pub fn create_inventory_lot(&self, input: NewInventoryLotInput) -> LedgerResult<InventoryLot> {
        if input.lot_or_serial.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Lot or serial number is required".into(),
            ));
        }
        if input.quantity_hundredths <= 0 {
            return Err(LedgerError::Validation(
                "Lot quantity must be greater than 0".into(),
            ));
        }
        let item_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM items WHERE id = ?1",
                params![input.item_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Item {} not found", input.item_id)))?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let bin = if input.warehouse_bin.trim().is_empty() {
            "MAIN".to_string()
        } else {
            input.warehouse_bin.trim().to_string()
        };
        self.sqlite
            .execute(
                "INSERT INTO inventory_lots (
                    id, item_id, item_name, lot_or_serial, warehouse_bin,
                    quantity_hundredths, expiration_date, notes, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    input.item_id,
                    item_name,
                    input.lot_or_serial.trim(),
                    bin,
                    input.quantity_hundredths,
                    input.expiration_date.trim(),
                    input.notes.trim(),
                    now,
                ],
            )
            .map_err(db_err)?;
        Ok(InventoryLot {
            id,
            item_id: input.item_id,
            item_name,
            lot_or_serial: input.lot_or_serial.trim().to_string(),
            warehouse_bin: bin,
            quantity_hundredths: input.quantity_hundredths,
            expiration_date: input.expiration_date.trim().to_string(),
            notes: input.notes.trim().to_string(),
            created_at: now,
        })
    }

    pub fn create_po_from_sales_order(
        &mut self,
        so_id: &str,
        vendor_id: &str,
        po_date: &str,
        expected_date: &str,
        memo: &str,
    ) -> LedgerResult<PurchaseOrder> {
        validate_iso_date(po_date)?;
        validate_iso_date(expected_date)?;
        let (so_number, customer_id, customer_name): (String, String, String) = self
            .sqlite
            .query_row(
                "SELECT so_number, customer_id, customer_name FROM sales_orders WHERE id = ?1",
                params![so_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Sales order {so_id} not found")))?;

        let fallback_exp_acct: String = self
            .sqlite
            .query_row(
                "SELECT id FROM accounts WHERE account_type = 'EXPENSE' AND is_active = 1 ORDER BY code ASC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::Validation("No active EXPENSE account found".into()))?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT sol.item_id, sol.item_name, sol.description, sol.quantity_ordered_hundredths,
                        sol.unit_price_cents, sol.class_name, COALESCE(i.purchase_cost_cents, 0),
                        COALESCE(i.expense_account_id, '')
                 FROM sales_order_lines sol
                 LEFT JOIN items i ON i.id = sol.item_id
                 WHERE sol.so_id = ?1
                 ORDER BY sol.line_number ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map(params![so_id], |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, String>(7)?,
                ))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        if rows.is_empty() {
            return Err(LedgerError::Validation(
                "Sales order has no lines to drop-ship".into(),
            ));
        }

        let mut po_lines = Vec::with_capacity(rows.len());
        for (item_id, item_name, desc, qty_h, unit_price, class_name, item_cost, item_exp_acct) in rows {
            let qty = (qty_h / 100).max(1);
            let unit_cost = if item_cost > 0 {
                item_cost
            } else {
                (unit_price * 60) / 100
            };
            let expense_account_id = if item_exp_acct.trim().is_empty() {
                fallback_exp_acct.clone()
            } else {
                item_exp_acct
            };
            po_lines.push(NewPurchaseOrderLineInput {
                expense_account_id,
                item_id,
                item_name: Some(item_name),
                description: format!("{desc} (Drop-ship for {so_number} / {customer_name})"),
                quantity: qty,
                unit_cost_cents: unit_cost,
                amount_cents: qty * unit_cost,
                customer_job_id: Some(customer_id.clone()),
                class_name,
            });
        }

        let po_memo = if memo.trim().is_empty() {
            format!("Drop-ship PO generated from Sales Order {so_number}")
        } else {
            memo.trim().to_string()
        };

        let po = self.create_purchase_order(NewPurchaseOrderInput {
            po_number: None,
            vendor_id: vendor_id.to_string(),
            po_date: po_date.to_string(),
            expected_date: expected_date.to_string(),
            memo: po_memo,
            lines: po_lines,
        })?;

        Self::record_audit(
            &self.sqlite,
            "DROP_SHIP_PO_FROM_SO",
            "PURCHASE_ORDER",
            &po.id,
            &format!("Created PO {} from Sales Order {}", po.po_number, so_number),
        )?;
        Ok(po)
    }

    pub fn set_closing_password(&self, password: &str) -> LedgerResult<()> {
        let now = Utc::now().to_rfc3339();
        let hash = if password.trim().is_empty() {
            String::new()
        } else {
            hash_secret(password.trim())
        };
        self.sqlite
            .execute(
                "INSERT INTO company_security (id, closing_password_hash, updated_at)
                 VALUES ('default', ?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET closing_password_hash = excluded.closing_password_hash,
                                               updated_at = excluded.updated_at",
                params![hash, now],
            )
            .map_err(db_err)?;
        Self::record_audit(
            &self.sqlite,
            "SET_CLOSING_PASSWORD",
            "SECURITY",
            "default",
            if password.trim().is_empty() {
                "Cleared closing-date password"
            } else {
                "Updated closing-date password"
            },
        )?;
        Ok(())
    }

    pub fn has_closing_password(&self) -> LedgerResult<bool> {
        let hash: Option<String> = self
            .sqlite
            .query_row(
                "SELECT closing_password_hash FROM company_security WHERE id = 'default'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        Ok(hash.map(|h| !h.is_empty()).unwrap_or(false))
    }

    pub fn verify_closing_password(&self, password: &str) -> LedgerResult<bool> {
        let hash: Option<String> = self
            .sqlite
            .query_row(
                "SELECT closing_password_hash FROM company_security WHERE id = 'default'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match hash {
            Some(h) if !h.is_empty() => Ok(h == hash_secret(password.trim())),
            _ => Ok(true),
        }
    }

    pub fn void_entry_with_reversal_on_date(
        &mut self,
        entry_id: &str,
        reversal_date: &str,
        closing_password: Option<&str>,
    ) -> LedgerResult<JournalEntry> {
        validate_iso_date(reversal_date)?;
        if self.has_closing_password()? {
            if let Some(meta) = self.get_company_metadata()? {
                if let Some(cd) = meta.closing_date {
                    if reversal_date <= cd.as_str() {
                        let provided = closing_password.unwrap_or("");
                        if !self.verify_closing_password(provided)? {
                            return Err(LedgerError::Validation(format!(
                                "Reversal date {reversal_date} is on or before closing date {cd}; valid closing password is required"
                            )));
                        }
                    }
                }
            }
        }
        let rev = self.reverse_journal_entry(entry_id, reversal_date)?;
        Self::record_audit(
            &self.sqlite,
            "ACCOUNTANT_REVERSING_VOID",
            "JOURNAL_ENTRY",
            &rev.id,
            &format!(
                "Created reversing void {} on {} for entry {}",
                rev.entry_number, reversal_date, entry_id
            ),
        )?;
        Ok(rev)
    }

    pub fn export_accountants_copy_json(&self) -> LedgerResult<String> {
        let meta = self
            .get_company_metadata()?
            .ok_or_else(|| LedgerError::NotFound("Company metadata not initialized".into()))?;
        let as_of = Utc::now().format("%Y-%m-%d").to_string();
        let tb = self.get_trial_balance(&as_of, ReportEngine::Sqlite)?;
        let pkg = AccountantsCopyPackage {
            company_name: meta.name,
            legal_name: meta.legal_name,
            currency_code: meta.currency_code,
            closing_date: meta.closing_date,
            exported_at: Utc::now().to_rfc3339(),
            account_count: tb.rows.len(),
            trial_balance_debit_cents: tb.total_debit_cents,
            trial_balance_credit_cents: tb.total_credit_cents,
            sample_adjustments_schema: Vec::new(),
        };
        serde_json::to_string_pretty(&pkg).map_err(db_err)
    }

    pub fn import_accountant_adjustments_json(
        &mut self,
        json_payload: &str,
    ) -> LedgerResult<AccountantAdjustmentImportResult> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Payload {
            Array(Vec<NewJournalEntryInput>),
            Wrapped { adjustments: Vec<NewJournalEntryInput> },
        }
        let parsed: Payload = serde_json::from_str(json_payload)
            .map_err(|e| LedgerError::Validation(format!("Invalid adjustments JSON: {e}")))?;
        let entries = match parsed {
            Payload::Array(v) => v,
            Payload::Wrapped { adjustments } => adjustments,
        };
        if entries.is_empty() {
            return Err(LedgerError::Validation(
                "No adjusting entries found in JSON payload".into(),
            ));
        }
        let mut entry_ids = Vec::with_capacity(entries.len());
        for je in entries {
            let created = self.create_journal_entry(je)?;
            entry_ids.push(created.id);
        }
        Self::record_audit(
            &self.sqlite,
            "IMPORT_ACCOUNTANT_ADJUSTMENTS",
            "JOURNAL_ENTRY",
            &entry_ids[0],
            &format!("Imported {} accountant adjusting entries", entry_ids.len()),
        )?;
        Ok(AccountantAdjustmentImportResult {
            imported_count: entry_ids.len(),
            entry_ids,
        })
    }

    pub fn get_payroll_tax_forms_preview(
        &self,
        year: i32,
        quarter: u8,
    ) -> LedgerResult<PayrollTaxFormsPreview> {
        if !(1..=4).contains(&quarter) {
            return Err(LedgerError::Validation("Quarter must be 1..=4".into()));
        }
        let start_month = (quarter - 1) * 3 + 1;
        let end_month = quarter * 3;
        let q_start = format!("{year:04}-{start_month:02}-01");
        let q_end = format!("{year:04}-{end_month:02}-31");
        let y_start = format!("{year:04}-01-01");
        let y_end = format!("{year:04}-12-31");

        let (count_941, wages_941, fed_941, emp_ss_941, emp_med_941): (i64, i64, i64, i64, i64) = self
            .sqlite
            .query_row(
                "SELECT COUNT(*),
                        COALESCE(SUM(gross_pay_cents), 0),
                        COALESCE(SUM(federal_withholding_cents), 0),
                        COALESCE(SUM(employee_ss_cents), 0),
                        COALESCE(SUM(employee_medicare_cents), 0)
                 FROM paychecks
                 WHERE pay_date >= ?1 AND pay_date <= ?2",
                params![q_start, q_end],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map_err(db_err)?;

        // Form 941 combines employee + employer SS & Medicare (2x employee share in standard payroll)
        let ss_tax_cents = emp_ss_941 * 2;
        let medicare_tax_cents = emp_med_941 * 2;
        let form_941 = Payroll941Preview {
            year,
            quarter,
            paycheck_count: count_941 as usize,
            total_wages_cents: wages_941,
            federal_income_tax_withheld_cents: fed_941,
            taxable_ss_wages_cents: wages_941,
            ss_tax_cents,
            taxable_medicare_wages_cents: wages_941,
            medicare_tax_cents,
            total_taxes_before_adjustments_cents: fed_941 + ss_tax_cents + medicare_tax_cents,
        };

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT employee_id, employee_name,
                        COALESCE(SUM(gross_pay_cents), 0),
                        COALESCE(SUM(federal_withholding_cents), 0),
                        COALESCE(SUM(employee_ss_cents), 0),
                        COALESCE(SUM(employee_medicare_cents), 0),
                        COALESCE(SUM(state_withholding_cents), 0)
                 FROM paychecks
                 WHERE pay_date >= ?1 AND pay_date <= ?2
                 GROUP BY employee_id, employee_name
                 ORDER BY employee_name ASC",
            )
            .map_err(db_err)?;
        let w2_rows = stmt
            .query_map(params![y_start, y_end], |r| {
                let wages: i64 = r.get(2)?;
                Ok(PayrollW2Row {
                    employee_id: r.get(0)?,
                    employee_name: r.get(1)?,
                    box1_wages_cents: wages,
                    box2_fed_tax_cents: r.get(3)?,
                    box3_ss_wages_cents: wages,
                    box4_ss_tax_cents: r.get(4)?,
                    box5_medicare_wages_cents: wages,
                    box6_medicare_tax_cents: r.get(5)?,
                    box17_state_tax_cents: r.get(6)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        Ok(PayrollTaxFormsPreview {
            year,
            quarter,
            form_941,
            w2_rows,
        })
    }

    pub fn get_fx_revaluation_preview(&self) -> LedgerResult<FxRevaluationPreview> {
        let base_currency = self
            .get_company_metadata()?
            .map(|m| m.currency_code)
            .unwrap_or_else(|| "USD".to_string());
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT currency_code, currency_name, symbol, rate_to_usd_micros, updated_at
                 FROM currency_rates
                 ORDER BY currency_code ASC",
            )
            .map_err(db_err)?;
        let mut rates = stmt
            .query_map([], |r| {
                let rate_micros: i64 = r.get(3)?;
                let sample_exposure_cents: i64 = 100_000; // $1,000.00 equivalent notional exposure baseline
                let usd_equiv = ((sample_exposure_cents as i128 * rate_micros as i128) / 1_000_000) as i64;
                Ok(FxRevaluationRow {
                    currency_code: r.get(0)?,
                    currency_name: r.get(1)?,
                    symbol: r.get(2)?,
                    rate_to_usd_micros: rate_micros,
                    updated_at: r.get(4)?,
                    foreign_exposure_cents: sample_exposure_cents,
                    usd_equivalent_cents: usd_equiv,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        if rates.is_empty() {
            rates.push(FxRevaluationRow {
                currency_code: base_currency.clone(),
                currency_name: "Base Currency".into(),
                symbol: "$".into(),
                rate_to_usd_micros: 1_000_000,
                updated_at: Utc::now().to_rfc3339(),
                foreign_exposure_cents: 0,
                usd_equivalent_cents: 0,
            });
        }
        let total_usd_equivalent_cents = rates.iter().map(|r| r.usd_equivalent_cents).sum();
        Ok(FxRevaluationPreview {
            base_currency,
            rates,
            total_usd_equivalent_cents,
        })
    }

    pub fn post_fx_revaluation(
        &mut self,
        input: PostFxRevaluationInput,
    ) -> LedgerResult<FxRevaluationResult> {
        validate_iso_date(&input.revaluation_date)?;
        if input.currency_code.trim().is_empty() {
            return Err(LedgerError::Validation("Currency code is required".into()));
        }
        if input.foreign_amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Foreign exposure amount must be greater than 0".into(),
            ));
        }
        if input.original_rate_micros <= 0 || input.current_rate_micros <= 0 {
            return Err(LedgerError::Validation(
                "Original and current exchange rates must be greater than 0".into(),
            ));
        }
        if input.fx_account_id.trim().is_empty() || input.gain_loss_account_id.trim().is_empty() {
            return Err(LedgerError::Validation(
                "FX balance sheet account and FX gain/loss account are required".into(),
            ));
        }

        let original_usd_cents =
            ((input.foreign_amount_cents as i128 * input.original_rate_micros as i128) / 1_000_000)
                as i64;
        let revalued_usd_cents =
            ((input.foreign_amount_cents as i128 * input.current_rate_micros as i128) / 1_000_000)
                as i64;
        let gain_loss_cents = revalued_usd_cents - original_usd_cents;
        if gain_loss_cents == 0 {
            return Err(LedgerError::Validation(
                "No FX revaluation difference to post".into(),
            ));
        }

        let ccy = input.currency_code.trim().to_uppercase();
        let memo = if input.memo.trim().is_empty() {
            format!(
                "FX Revaluation ({ccy}) {:.4} -> {:.4}",
                input.original_rate_micros as f64 / 1_000_000.0,
                input.current_rate_micros as f64 / 1_000_000.0
            )
        } else {
            input.memo.trim().to_string()
        };

        let abs_diff = gain_loss_cents.abs();
        let line_desc = format!(
            "{ccy} revaluation ({:.2} foreign @ {:.4} -> {:.4})",
            input.foreign_amount_cents as f64 / 100.0,
            input.original_rate_micros as f64 / 1_000_000.0,
            input.current_rate_micros as f64 / 1_000_000.0
        );

        let lines = if gain_loss_cents > 0 {
            vec![
                NewJournalLineInput {
                    account_id: input.fx_account_id.clone(),
                    description: line_desc.clone(),
                    debit_cents: abs_diff,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: input.gain_loss_account_id.clone(),
                    description: line_desc,
                    debit_cents: 0,
                    credit_cents: abs_diff,
                },
            ]
        } else {
            vec![
                NewJournalLineInput {
                    account_id: input.gain_loss_account_id.clone(),
                    description: line_desc.clone(),
                    debit_cents: abs_diff,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: input.fx_account_id.clone(),
                    description: line_desc,
                    debit_cents: 0,
                    credit_cents: abs_diff,
                },
            ]
        };

        let journal_entry = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.revaluation_date,
            memo,
            post_immediately: true,
            source_type: Some("FX_REVALUATION".into()),
            lines,
        })?;

        Self::record_audit(
            &self.sqlite,
            "POST_FX_REVALUATION",
            "JOURNAL_ENTRY",
            &journal_entry.id,
            &format!("Posted FX revaluation {ccy} ({gain_loss_cents} cents)"),
        )?;

        Ok(FxRevaluationResult {
            journal_entry,
            gain_loss_cents,
            original_usd_cents,
            revalued_usd_cents,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{ChartTemplate, NewJournalLineInput};

    fn test_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Test Co".into(),
                legal_name: "Test Co LLC".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();
        storage
    }

    #[test]
    fn mileage_and_closing_password_and_accountants_copy_work() {
        let mut storage = test_storage();
        let log = storage
            .create_mileage_log(NewMileageLogInput {
                trip_date: "2026-03-15".into(),
                vehicle_name: "2024 Ford F-150".into(),
                odometer_start: 10_000,
                odometer_end: 10_120,
                total_miles_hundredths: None,
                rate_cents_per_mile: 67,
                customer_id: None,
                is_billable: false,
                notes: "Client site visit".into(),
            })
            .unwrap();
        assert_eq!(log.total_miles_hundredths, 12_000);
        assert_eq!(log.deductible_cents, 8040);
        assert_eq!(storage.list_mileage_logs().unwrap().len(), 1);

        storage.set_closing_password("secret123").unwrap();
        assert!(storage.has_closing_password().unwrap());
        assert!(storage.verify_closing_password("secret123").unwrap());
        assert!(!storage.verify_closing_password("wrong").unwrap());

        let copy_json = storage.export_accountants_copy_json().unwrap();
        assert!(copy_json.contains("Test Co"));

        let accts = storage.list_accounts_with_balances(false, None).unwrap();
        let cash = &accts[0].account.id;
        let rev = &accts[accts.len() - 1].account.id;
        let payload = serde_json::json!([
            NewJournalEntryInput {
                entry_number: Some("ADJ-9001".into()),
                entry_date: "2026-03-31".into(),
                memo: "Accountant AJE".into(),
                post_immediately: true,
                source_type: Some("ADJUSTMENT".into()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: cash.clone(),
                        description: "Adj debit".into(),
                        debit_cents: 5000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: rev.clone(),
                        description: "Adj credit".into(),
                        debit_cents: 0,
                        credit_cents: 5000,
                    },
                ],
            }
        ])
        .to_string();
        let imported = storage.import_accountant_adjustments_json(&payload).unwrap();
        assert_eq!(imported.imported_count, 1);

        let tax_preview = storage.get_payroll_tax_forms_preview(2026, 1).unwrap();
        assert_eq!(tax_preview.quarter, 1);
        let fx_preview = storage.get_fx_revaluation_preview().unwrap();
        assert_eq!(fx_preview.base_currency, "USD");
    }

    #[test]
    fn fx_revaluation_posts_balanced_gain_and_loss_entries() {
        let mut storage = test_storage();
        let accts = storage.list_accounts_with_balances(false, None).unwrap();
        let fx_acct = accts[0].account.id.clone();
        let gl_acct = accts[accts.len() - 1].account.id.clone();

        let gain_res = storage
            .post_fx_revaluation(PostFxRevaluationInput {
                revaluation_date: "2026-03-31".into(),
                currency_code: "EUR".into(),
                foreign_amount_cents: 100_000,
                original_rate_micros: 1_050_000,
                current_rate_micros: 1_100_000,
                fx_account_id: fx_acct.clone(),
                gain_loss_account_id: gl_acct.clone(),
                memo: String::new(),
            })
            .unwrap();
        assert_eq!(gain_res.original_usd_cents, 105_000);
        assert_eq!(gain_res.revalued_usd_cents, 110_000);
        assert_eq!(gain_res.gain_loss_cents, 5_000);
        assert_eq!(gain_res.journal_entry.lines[0].account_id, fx_acct);
        assert_eq!(gain_res.journal_entry.lines[0].debit_cents, 5_000);
        assert_eq!(gain_res.journal_entry.lines[1].account_id, gl_acct);
        assert_eq!(gain_res.journal_entry.lines[1].credit_cents, 5_000);

        let loss_res = storage
            .post_fx_revaluation(PostFxRevaluationInput {
                revaluation_date: "2026-04-30".into(),
                currency_code: "EUR".into(),
                foreign_amount_cents: 100_000,
                original_rate_micros: 1_100_000,
                current_rate_micros: 1_020_000,
                fx_account_id: fx_acct.clone(),
                gain_loss_account_id: gl_acct.clone(),
                memo: "Month-end FX loss".into(),
            })
            .unwrap();
        assert_eq!(loss_res.gain_loss_cents, -8_000);
        assert_eq!(loss_res.journal_entry.lines[0].account_id, gl_acct);
        assert_eq!(loss_res.journal_entry.lines[0].debit_cents, 8_000);
        assert_eq!(loss_res.journal_entry.lines[1].account_id, fx_acct);
        assert_eq!(loss_res.journal_entry.lines[1].credit_cents, 8_000);

        let zero_err = storage.post_fx_revaluation(PostFxRevaluationInput {
            revaluation_date: "2026-05-31".into(),
            currency_code: "EUR".into(),
            foreign_amount_cents: 100_000,
            original_rate_micros: 1_050_000,
            current_rate_micros: 1_050_000,
            fx_account_id: fx_acct,
            gain_loss_account_id: gl_acct,
            memo: String::new(),
        });
        assert!(zero_err.is_err());
    }

    #[test]
    fn personal_finance_template_initializes_and_seeds_cleanly() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        let meta = storage
            .init_company(InitCompanyInput {
                name: "My Personal Finances".into(),
                legal_name: "Personal Household".into(),
                currency_code: "USD".into(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::PersonalFinance,
                seed_sample_data: true,
            })
            .unwrap();
        assert_eq!(meta.name, "My Personal Finances");

        let accounts = storage.list_accounts_with_balances(false, None).unwrap();
        assert!(accounts.iter().any(|a| a.account.name == "Personal Checking"));
        assert!(accounts.iter().any(|a| a.account.name == "Groceries"));
        assert!(!accounts.iter().any(|a| a.account.name == "Accounts Receivable (A/R)"));

        let as_of = Utc::now().format("%Y-%m-%d").to_string();
        let tb = storage
            .get_trial_balance(&as_of, ReportEngine::Sqlite)
            .unwrap();
        assert!(tb.is_balanced);
        assert!(tb.total_debit_cents > 0);
    }
}
