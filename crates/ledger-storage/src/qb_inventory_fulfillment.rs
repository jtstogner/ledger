use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{
    validate_iso_date, validate_journal_entry_input, AccountSubtype, LedgerError, LedgerResult,
    NewJournalEntryInput, NewJournalLineInput, NewPurchaseOrderInput, NewPurchaseOrderLineInput,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

const INV_FULFILLMENT_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS inventory_warehouses (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    address TEXT NOT NULL DEFAULT '',
    is_default INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS inventory_site_stock (
    warehouse_id TEXT NOT NULL REFERENCES inventory_warehouses(id) ON DELETE CASCADE,
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    bin_location TEXT NOT NULL DEFAULT '',
    qty_on_hand REAL NOT NULL DEFAULT 0,
    reorder_point REAL NOT NULL DEFAULT 0,
    unit_cost_cents INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (warehouse_id, item_id)
);

CREATE TABLE IF NOT EXISTS inventory_cycle_counts (
    id TEXT PRIMARY KEY,
    count_number TEXT NOT NULL UNIQUE,
    warehouse_id TEXT,
    count_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'COUNTED', 'POSTED', 'VOIDED')),
    notes TEXT NOT NULL DEFAULT '',
    total_variance_value_cents INTEGER NOT NULL DEFAULT 0,
    adjustment_journal_entry_id TEXT REFERENCES journal_entries(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    posted_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_inv_cycle_counts_date ON inventory_cycle_counts(count_date);
CREATE INDEX IF NOT EXISTS idx_inv_cycle_counts_status ON inventory_cycle_counts(status);

CREATE TABLE IF NOT EXISTS inventory_cycle_count_lines (
    id TEXT PRIMARY KEY,
    cycle_count_id TEXT NOT NULL REFERENCES inventory_cycle_counts(id) ON DELETE CASCADE,
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE RESTRICT,
    warehouse_id TEXT,
    system_qty REAL NOT NULL DEFAULT 0,
    counted_qty REAL,
    unit_cost_cents INTEGER NOT NULL DEFAULT 0,
    variance_qty REAL NOT NULL DEFAULT 0,
    variance_value_cents INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_inv_cycle_count_lines_count ON inventory_cycle_count_lines(cycle_count_id);
CREATE INDEX IF NOT EXISTS idx_inv_cycle_count_lines_item ON inventory_cycle_count_lines(item_id);

CREATE TABLE IF NOT EXISTS item_barcodes (
    item_id TEXT PRIMARY KEY,
    barcode_value TEXT NOT NULL UNIQUE,
    barcode_format TEXT NOT NULL DEFAULT 'CODE128',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS drop_ship_orders (
    id TEXT PRIMARY KEY,
    sales_order_id TEXT NOT NULL REFERENCES sales_orders(id) ON DELETE RESTRICT,
    so_number TEXT NOT NULL,
    purchase_order_id TEXT NOT NULL REFERENCES purchase_orders(id) ON DELETE RESTRICT,
    po_number TEXT NOT NULL,
    vendor_id TEXT NOT NULL REFERENCES vendors(id) ON DELETE RESTRICT,
    vendor_name TEXT NOT NULL,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    customer_name TEXT NOT NULL,
    ship_to_name TEXT NOT NULL DEFAULT '',
    ship_to_address TEXT NOT NULL DEFAULT '',
    order_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'ORDERED',
    total_cost_cents INTEGER NOT NULL DEFAULT 0,
    memo TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_drop_ship_so ON drop_ship_orders(sales_order_id);
CREATE INDEX IF NOT EXISTS idx_drop_ship_po ON drop_ship_orders(purchase_order_id);

CREATE TABLE IF NOT EXISTS inventory_serial_numbers (
    id TEXT PRIMARY KEY,
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE RESTRICT,
    serial_number TEXT NOT NULL UNIQUE,
    lot_number TEXT NOT NULL DEFAULT '',
    warehouse_id TEXT,
    status TEXT NOT NULL DEFAULT 'IN_STOCK' CHECK (status IN ('IN_STOCK', 'RESERVED', 'SOLD', 'RETURNED', 'QUARANTINED')),
    received_date TEXT NOT NULL,
    sold_date TEXT,
    customer_id TEXT REFERENCES customers(id) ON DELETE SET NULL,
    invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_inv_serials_item ON inventory_serial_numbers(item_id);
CREATE INDEX IF NOT EXISTS idx_inv_serials_lot ON inventory_serial_numbers(lot_number);
CREATE INDEX IF NOT EXISTS idx_inv_serials_status ON inventory_serial_numbers(status);
"#;

// ─────────────────────────────────────────────────────────────────────────────
// 1. Physical Inventory Cycle Count Types
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryCycleCountSummary {
    pub id: String,
    pub count_number: String,
    pub warehouse_id: Option<String>,
    pub warehouse_name: Option<String>,
    pub count_date: String,
    pub status: String,
    pub notes: String,
    pub line_count: usize,
    pub counted_line_count: usize,
    pub total_variance_value_cents: i64,
    pub adjustment_journal_entry_id: Option<String>,
    pub created_at: String,
    pub posted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryCycleCountLine {
    pub id: String,
    pub cycle_count_id: String,
    pub item_id: String,
    pub item_name: String,
    pub sku: String,
    pub warehouse_id: Option<String>,
    pub warehouse_name: Option<String>,
    pub system_qty: f64,
    pub counted_qty: Option<f64>,
    pub unit_cost_cents: i64,
    pub variance_qty: f64,
    pub variance_value_cents: i64,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryCycleCountDetail {
    pub summary: InventoryCycleCountSummary,
    pub lines: Vec<InventoryCycleCountLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCycleCountLineInput {
    pub line_id: Option<String>,
    pub item_id: Option<String>,
    pub warehouse_id: Option<String>,
    pub counted_qty: f64,
    pub notes: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// 2. Barcode & SKU Lookup Types
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemBarcodeRecord {
    pub item_id: String,
    pub item_name: String,
    pub sku: String,
    pub barcode_value: String,
    pub barcode_format: String,
    pub sales_price_cents: i64,
    pub quantity_on_hand: f64,
    pub updated_at: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. Drop-Ship POs & Backorder Tracking Types
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateDropShipPoInput {
    pub sales_order_id: String,
    pub vendor_id: String,
    pub po_date: String,
    pub expected_date: String,
    pub ship_to_name: Option<String>,
    pub ship_to_address: Option<String>,
    pub memo: Option<String>,
    pub default_unit_cost_cents: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DropShipOrderRecord {
    pub id: String,
    pub sales_order_id: String,
    pub so_number: String,
    pub purchase_order_id: String,
    pub po_number: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub customer_id: String,
    pub customer_name: String,
    pub ship_to_name: String,
    pub ship_to_address: String,
    pub order_date: String,
    pub status: String,
    pub total_cost_cents: i64,
    pub memo: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackorderSalesLine {
    pub sales_order_id: String,
    pub so_number: String,
    pub customer_id: String,
    pub customer_name: String,
    pub ship_date: String,
    pub item_id: Option<String>,
    pub item_name: String,
    pub ordered_qty: f64,
    pub fulfilled_qty: f64,
    pub open_qty: f64,
    pub unit_price_cents: i64,
    pub open_amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackorderPoLine {
    pub po_id: String,
    pub po_number: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub expected_date: String,
    pub item_id: Option<String>,
    pub item_name: String,
    pub ordered_qty: f64,
    pub received_qty: f64,
    pub open_qty: f64,
    pub unit_cost_cents: i64,
    pub open_amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackorderReport {
    pub sales_backorder_line_count: usize,
    pub sales_backorder_total_qty: f64,
    pub sales_backorder_total_cents: i64,
    pub po_backorder_line_count: usize,
    pub po_backorder_total_qty: f64,
    pub po_backorder_total_cents: i64,
    pub sales_order_lines: Vec<BackorderSalesLine>,
    pub purchase_order_lines: Vec<BackorderPoLine>,
    pub generated_at: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// 4. Serial Number Tracking & Recall Traceability Types
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterSerialNumbersInput {
    pub item_id: String,
    pub serial_numbers: Vec<String>,
    pub lot_number: Option<String>,
    pub warehouse_id: Option<String>,
    pub received_date: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventorySerialRecord {
    pub id: String,
    pub item_id: String,
    pub item_name: String,
    pub sku: String,
    pub serial_number: String,
    pub lot_number: String,
    pub warehouse_id: Option<String>,
    pub warehouse_name: Option<String>,
    pub status: String,
    pub received_date: String,
    pub sold_date: Option<String>,
    pub customer_id: Option<String>,
    pub customer_name: Option<String>,
    pub invoice_id: Option<String>,
    pub invoice_number: Option<String>,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallAffectedCustomer {
    pub customer_id: String,
    pub customer_name: String,
    pub customer_email: String,
    pub customer_phone: String,
    pub serial_count: usize,
    pub serial_numbers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallAffectedInvoice {
    pub invoice_id: String,
    pub invoice_number: String,
    pub invoice_date: String,
    pub customer_name: String,
    pub serial_numbers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallWarehouseStock {
    pub item_id: String,
    pub item_name: String,
    pub warehouse_id: Option<String>,
    pub warehouse_name: String,
    pub serial_count: usize,
    pub warehouse_qty_on_hand: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallTraceReport {
    pub query: String,
    pub matched_serial_count: usize,
    pub in_stock_count: usize,
    pub sold_count: usize,
    pub quarantined_count: usize,
    pub serials: Vec<InventorySerialRecord>,
    pub affected_customers: Vec<RecallAffectedCustomer>,
    pub affected_invoices: Vec<RecallAffectedInvoice>,
    pub warehouse_stock: Vec<RecallWarehouseStock>,
    pub generated_at: String,
}

fn derive_sku(item_name: &str) -> String {
    if let Some((prefix, _)) = item_name.split_once(" — ") {
        let sku = prefix.trim();
        if !sku.is_empty() {
            return sku.to_string();
        }
    }
    String::new()
}

fn normalize_opt_str(val: Option<&str>) -> Option<String> {
    val.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

impl LedgerStorage {
    fn ensure_inv_fulfillment_tables(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(INV_FULFILLMENT_DDL)
            .map_err(db_err)?;
        Ok(())
    }

    fn load_item_qty_on_hand(&self, item_id: &str) -> LedgerResult<f64> {
        let site_qty: Option<f64> = self
            .sqlite
            .query_row(
                "SELECT SUM(qty_on_hand) FROM inventory_site_stock WHERE item_id = ?1",
                params![item_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .flatten();
        if let Some(q) = site_qty {
            return Ok(q);
        }
        let global_qty: Option<i64> = self
            .sqlite
            .query_row(
                "SELECT quantity_on_hand FROM inventory_item_stock WHERE item_id = ?1",
                params![item_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        Ok(global_qty.unwrap_or(0) as f64)
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 1. Physical Inventory Cycle Count Worksheet & Variance Adjustment
    // ─────────────────────────────────────────────────────────────────────────

    pub fn create_inventory_cycle_count(
        &mut self,
        warehouse_id: Option<&str>,
        count_date: &str,
        notes: &str,
    ) -> LedgerResult<InventoryCycleCountDetail> {
        self.ensure_inv_fulfillment_tables()?;
        validate_iso_date(count_date)?;

        let wh_id = normalize_opt_str(warehouse_id);
        if let Some(ref wid) = wh_id {
            let exists: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT id FROM inventory_warehouses WHERE id = ?1",
                    params![wid],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            if exists.is_none() {
                return Err(LedgerError::NotFound(format!(
                    "Warehouse '{}' not found",
                    wid
                )));
            }
        }

        // Snapshot (item_id, warehouse_id, system_qty, unit_cost_cents)
        let mut snapshot: Vec<(String, Option<String>, f64, i64)> = Vec::new();
        if let Some(ref wid) = wh_id {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT s.item_id, s.warehouse_id, s.qty_on_hand,
                            CASE WHEN s.unit_cost_cents > 0 THEN s.unit_cost_cents ELSE i.purchase_cost_cents END
                     FROM inventory_site_stock s
                     JOIN items i ON i.id = s.item_id
                     WHERE s.warehouse_id = ?1
                     ORDER BY i.name ASC",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![wid], |r| {
                    Ok((r.get(0)?, Some(r.get::<_, String>(1)?), r.get(2)?, r.get(3)?))
                })
                .map_err(db_err)?;
            for row in rows {
                snapshot.push(row.map_err(db_err)?);
            }
        } else {
            let mut site_stmt = self
                .sqlite
                .prepare(
                    "SELECT s.item_id, s.warehouse_id, s.qty_on_hand,
                            CASE WHEN s.unit_cost_cents > 0 THEN s.unit_cost_cents ELSE i.purchase_cost_cents END
                     FROM inventory_site_stock s
                     JOIN items i ON i.id = s.item_id
                     ORDER BY i.name ASC, s.warehouse_id ASC",
                )
                .map_err(db_err)?;
            let site_rows = site_stmt
                .query_map([], |r| {
                    Ok((r.get(0)?, Some(r.get::<_, String>(1)?), r.get(2)?, r.get(3)?))
                })
                .map_err(db_err)?;
            for row in site_rows {
                snapshot.push(row.map_err(db_err)?);
            }

            let mut global_stmt = self
                .sqlite
                .prepare(
                    "SELECT i.id,
                            CAST(COALESCE(st.quantity_on_hand, 0) AS REAL),
                            CASE WHEN COALESCE(st.average_cost_cents, 0) > 0 THEN st.average_cost_cents ELSE i.purchase_cost_cents END
                     FROM items i
                     LEFT JOIN inventory_item_stock st ON st.item_id = i.id
                     WHERE (st.item_id IS NOT NULL OR UPPER(i.item_type) LIKE '%INVENTORY%')
                       AND NOT EXISTS (SELECT 1 FROM inventory_site_stock s WHERE s.item_id = i.id)
                     ORDER BY i.name ASC",
                )
                .map_err(db_err)?;
            let global_rows = global_stmt
                .query_map([], |r| Ok((r.get(0)?, None, r.get(1)?, r.get(2)?)))
                .map_err(db_err)?;
            for row in global_rows {
                snapshot.push(row.map_err(db_err)?);
            }
        }

        let count_id = Uuid::new_v4().to_string();
        let count_number = self.next_doc_number("inventory_cycle_counts", "count_number", "CC")?;
        let now = Utc::now().to_rfc3339();
        let date_str = count_date.trim().to_string();
        let notes_str = notes.trim().to_string();

        {
            let tx = self.sqlite.transaction().map_err(db_err)?;
            tx.execute(
                "INSERT INTO inventory_cycle_counts (
                    id, count_number, warehouse_id, count_date, status, notes,
                    total_variance_value_cents, adjustment_journal_entry_id, created_at, posted_at
                ) VALUES (?1, ?2, ?3, ?4, 'DRAFT', ?5, 0, NULL, ?6, NULL)",
                params![count_id, count_number, wh_id, date_str, notes_str, now],
            )
            .map_err(db_err)?;

            for (item_id, line_wh_id, system_qty, unit_cost_cents) in &snapshot {
                tx.execute(
                    "INSERT INTO inventory_cycle_count_lines (
                        id, cycle_count_id, item_id, warehouse_id, system_qty, counted_qty,
                        unit_cost_cents, variance_qty, variance_value_cents, notes
                    ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, 0, 0, '')",
                    params![
                        Uuid::new_v4().to_string(),
                        count_id,
                        item_id,
                        line_wh_id,
                        system_qty,
                        unit_cost_cents
                    ],
                )
                .map_err(db_err)?;
            }

            Self::record_audit(
                &tx,
                "CYCLE_COUNT_CREATED",
                "CYCLE_COUNT",
                &count_id,
                &format!(
                    "Created cycle count {} ({} line(s))",
                    count_number,
                    snapshot.len()
                ),
            )?;

            tx.commit().map_err(db_err)?;
        }

        self.get_inventory_cycle_count(&count_id)
    }

    pub fn list_inventory_cycle_counts(&self) -> LedgerResult<Vec<InventoryCycleCountSummary>> {
        self.ensure_inv_fulfillment_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT c.id, c.count_number, c.warehouse_id, w.name, c.count_date, c.status,
                        c.notes,
                        (SELECT COUNT(*) FROM inventory_cycle_count_lines l WHERE l.cycle_count_id = c.id),
                        (SELECT COUNT(*) FROM inventory_cycle_count_lines l WHERE l.cycle_count_id = c.id AND l.counted_qty IS NOT NULL),
                        c.total_variance_value_cents, c.adjustment_journal_entry_id,
                        c.created_at, c.posted_at
                 FROM inventory_cycle_counts c
                 LEFT JOIN inventory_warehouses w ON w.id = c.warehouse_id
                 ORDER BY c.count_date DESC, c.created_at DESC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], |r| {
                Ok(InventoryCycleCountSummary {
                    id: r.get(0)?,
                    count_number: r.get(1)?,
                    warehouse_id: r.get(2)?,
                    warehouse_name: r.get(3)?,
                    count_date: r.get(4)?,
                    status: r.get(5)?,
                    notes: r.get(6)?,
                    line_count: r.get::<_, i64>(7)? as usize,
                    counted_line_count: r.get::<_, i64>(8)? as usize,
                    total_variance_value_cents: r.get(9)?,
                    adjustment_journal_entry_id: r.get(10)?,
                    created_at: r.get(11)?,
                    posted_at: r.get(12)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn get_inventory_cycle_count(
        &self,
        count_id: &str,
    ) -> LedgerResult<InventoryCycleCountDetail> {
        self.ensure_inv_fulfillment_tables()?;
        let cid = count_id.trim();

        let summary = self
            .sqlite
            .query_row(
                "SELECT c.id, c.count_number, c.warehouse_id, w.name, c.count_date, c.status,
                        c.notes,
                        (SELECT COUNT(*) FROM inventory_cycle_count_lines l WHERE l.cycle_count_id = c.id),
                        (SELECT COUNT(*) FROM inventory_cycle_count_lines l WHERE l.cycle_count_id = c.id AND l.counted_qty IS NOT NULL),
                        c.total_variance_value_cents, c.adjustment_journal_entry_id,
                        c.created_at, c.posted_at
                 FROM inventory_cycle_counts c
                 LEFT JOIN inventory_warehouses w ON w.id = c.warehouse_id
                 WHERE c.id = ?1",
                params![cid],
                |r| {
                    Ok(InventoryCycleCountSummary {
                        id: r.get(0)?,
                        count_number: r.get(1)?,
                        warehouse_id: r.get(2)?,
                        warehouse_name: r.get(3)?,
                        count_date: r.get(4)?,
                        status: r.get(5)?,
                        notes: r.get(6)?,
                        line_count: r.get::<_, i64>(7)? as usize,
                        counted_line_count: r.get::<_, i64>(8)? as usize,
                        total_variance_value_cents: r.get(9)?,
                        adjustment_journal_entry_id: r.get(10)?,
                        created_at: r.get(11)?,
                        posted_at: r.get(12)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Cycle count '{}' not found", cid)))?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT l.id, l.cycle_count_id, l.item_id, i.name, l.warehouse_id, w.name,
                        l.system_qty, l.counted_qty, l.unit_cost_cents,
                        l.variance_qty, l.variance_value_cents, l.notes
                 FROM inventory_cycle_count_lines l
                 JOIN items i ON i.id = l.item_id
                 LEFT JOIN inventory_warehouses w ON w.id = l.warehouse_id
                 WHERE l.cycle_count_id = ?1
                 ORDER BY i.name ASC, COALESCE(w.name, '') ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map(params![cid], |r| {
                let item_name: String = r.get(3)?;
                Ok(InventoryCycleCountLine {
                    id: r.get(0)?,
                    cycle_count_id: r.get(1)?,
                    item_id: r.get(2)?,
                    sku: derive_sku(&item_name),
                    item_name,
                    warehouse_id: r.get(4)?,
                    warehouse_name: r.get(5)?,
                    system_qty: r.get(6)?,
                    counted_qty: r.get(7)?,
                    unit_cost_cents: r.get(8)?,
                    variance_qty: r.get(9)?,
                    variance_value_cents: r.get(10)?,
                    notes: r.get(11)?,
                })
            })
            .map_err(db_err)?;

        let mut lines = Vec::new();
        for row in rows {
            lines.push(row.map_err(db_err)?);
        }

        Ok(InventoryCycleCountDetail { summary, lines })
    }

    pub fn update_cycle_count_lines(
        &mut self,
        count_id: &str,
        lines: Vec<UpdateCycleCountLineInput>,
    ) -> LedgerResult<InventoryCycleCountDetail> {
        self.ensure_inv_fulfillment_tables()?;
        let cid = count_id.trim();

        let status: String = self
            .sqlite
            .query_row(
                "SELECT status FROM inventory_cycle_counts WHERE id = ?1",
                params![cid],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Cycle count '{}' not found", cid)))?;

        if status == "POSTED" || status == "VOIDED" {
            return Err(LedgerError::Validation(format!(
                "Cannot modify cycle count in '{}' status",
                status
            )));
        }

        if lines.is_empty() {
            return self.get_inventory_cycle_count(cid);
        }

        {
            let tx = self.sqlite.transaction().map_err(db_err)?;

            for inp in &lines {
                if !inp.counted_qty.is_finite() || inp.counted_qty < 0.0 {
                    return Err(LedgerError::Validation(
                        "Counted quantity must be a non-negative finite number".to_string(),
                    ));
                }

                let matched: Option<(String, f64, i64, String)> =
                    if let Some(lid) = normalize_opt_str(inp.line_id.as_deref()) {
                        tx.query_row(
                            "SELECT id, system_qty, unit_cost_cents, notes
                             FROM inventory_cycle_count_lines
                             WHERE id = ?1 AND cycle_count_id = ?2",
                            params![lid, cid],
                            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                        )
                        .optional()
                        .map_err(db_err)?
                    } else if let Some(iid) = normalize_opt_str(inp.item_id.as_deref()) {
                        if let Some(wid) = normalize_opt_str(inp.warehouse_id.as_deref()) {
                            tx.query_row(
                                "SELECT id, system_qty, unit_cost_cents, notes
                                 FROM inventory_cycle_count_lines
                                 WHERE cycle_count_id = ?1 AND item_id = ?2 AND warehouse_id = ?3
                                 LIMIT 1",
                                params![cid, iid, wid],
                                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                            )
                            .optional()
                            .map_err(db_err)?
                        } else {
                            tx.query_row(
                                "SELECT id, system_qty, unit_cost_cents, notes
                                 FROM inventory_cycle_count_lines
                                 WHERE cycle_count_id = ?1 AND item_id = ?2
                                 LIMIT 1",
                                params![cid, iid],
                                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                            )
                            .optional()
                            .map_err(db_err)?
                        }
                    } else {
                        return Err(LedgerError::Validation(
                            "Each cycle count line update requires line_id or item_id".to_string(),
                        ));
                    };

                let (line_id, system_qty, unit_cost_cents, existing_notes) =
                    matched.ok_or_else(|| {
                        LedgerError::NotFound(format!(
                            "Matching cycle count line not found on count '{}'",
                            cid
                        ))
                    })?;

                let variance_qty = inp.counted_qty - system_qty;
                let variance_value_cents = (variance_qty * unit_cost_cents as f64).round() as i64;
                let updated_notes = inp
                    .notes
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or(&existing_notes);

                tx.execute(
                    "UPDATE inventory_cycle_count_lines
                     SET counted_qty = ?1, variance_qty = ?2, variance_value_cents = ?3, notes = ?4
                     WHERE id = ?5",
                    params![
                        inp.counted_qty,
                        variance_qty,
                        variance_value_cents,
                        updated_notes,
                        line_id
                    ],
                )
                .map_err(db_err)?;
            }

            let (total_var, counted_cnt): (i64, i64) = tx
                .query_row(
                    "SELECT COALESCE(SUM(variance_value_cents), 0),
                            COUNT(CASE WHEN counted_qty IS NOT NULL THEN 1 END)
                     FROM inventory_cycle_count_lines
                     WHERE cycle_count_id = ?1",
                    params![cid],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(db_err)?;

            let new_status = if counted_cnt > 0 { "COUNTED" } else { "DRAFT" };
            tx.execute(
                "UPDATE inventory_cycle_counts
                 SET total_variance_value_cents = ?1, status = ?2
                 WHERE id = ?3",
                params![total_var, new_status, cid],
            )
            .map_err(db_err)?;

            tx.commit().map_err(db_err)?;
        }

        self.get_inventory_cycle_count(cid)
    }

    pub fn post_inventory_cycle_count_adjustment(
        &mut self,
        count_id: &str,
        shrinkage_account_id: &str,
    ) -> LedgerResult<InventoryCycleCountDetail> {
        self.ensure_inv_fulfillment_tables()?;
        let cid = count_id.trim();
        let shrink_acc = shrinkage_account_id.trim();
        if shrink_acc.is_empty() {
            return Err(LedgerError::Validation(
                "Shrinkage/adjustment account ID is required".to_string(),
            ));
        }

        let (count_number, count_date, status): (String, String, String) = self
            .sqlite
            .query_row(
                "SELECT count_number, count_date, status
                 FROM inventory_cycle_counts WHERE id = ?1",
                params![cid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Cycle count '{}' not found", cid)))?;

        if status == "POSTED" {
            return Err(LedgerError::Validation(format!(
                "Cycle count {} has already been posted",
                count_number
            )));
        }
        if status == "VOIDED" {
            return Err(LedgerError::Validation(format!(
                "Cycle count {} is voided and cannot be posted",
                count_number
            )));
        }

        let shrink_active: Option<i64> = self
            .sqlite
            .query_row(
                "SELECT is_active FROM accounts WHERE id = ?1",
                params![shrink_acc],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match shrink_active {
            None => {
                return Err(LedgerError::NotFound(format!(
                    "Shrinkage account '{}' not found",
                    shrink_acc
                )));
            }
            Some(0) => {
                return Err(LedgerError::Validation(format!(
                    "Shrinkage account '{}' is inactive",
                    shrink_acc
                )));
            }
            _ => {}
        }

        let default_inv_acc = self.resolve_or_create_system_account(
            "1300",
            "Inventory Asset",
            AccountSubtype::OtherCurrentAsset,
        )?;

        struct LineRow {
            item_id: String,
            warehouse_id: Option<String>,
            counted_qty: f64,
            unit_cost_cents: i64,
            variance_qty: f64,
            variance_value_cents: i64,
            asset_account_id: String,
        }

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT l.item_id, l.warehouse_id, l.counted_qty, l.unit_cost_cents,
                        l.variance_qty, l.variance_value_cents, i.asset_account_id
                 FROM inventory_cycle_count_lines l
                 JOIN items i ON i.id = l.item_id
                 WHERE l.cycle_count_id = ?1 AND l.counted_qty IS NOT NULL",
            )
            .map_err(db_err)?;

        let counted_lines: Vec<LineRow> = stmt
            .query_map(params![cid], |r| {
                let asset_opt: Option<String> = r.get(6)?;
                let asset_account_id = asset_opt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| default_inv_acc.clone());
                Ok(LineRow {
                    item_id: r.get(0)?,
                    warehouse_id: r.get(1)?,
                    counted_qty: r.get(2)?,
                    unit_cost_cents: r.get(3)?,
                    variance_qty: r.get(4)?,
                    variance_value_cents: r.get(5)?,
                    asset_account_id,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        if counted_lines.is_empty() {
            return Err(LedgerError::Validation(
                "No cycle count lines have been counted yet".to_string(),
            ));
        }

        // Aggregate GL variance value per inventory asset account.
        let mut asset_deltas: BTreeMap<String, i64> = BTreeMap::new();
        for line in &counted_lines {
            if line.variance_value_cents != 0 {
                if line.asset_account_id == shrink_acc {
                    return Err(LedgerError::Validation(
                        "Shrinkage adjustment account must differ from inventory asset account"
                            .to_string(),
                    ));
                }
                *asset_deltas
                    .entry(line.asset_account_id.clone())
                    .or_insert(0) += line.variance_value_cents;
            }
        }

        let mut je_lines: Vec<NewJournalLineInput> = Vec::new();
        let mut net_total = 0i64;
        for (asset_acc, delta) in &asset_deltas {
            if *delta == 0 {
                continue;
            }
            net_total += *delta;
            if *delta > 0 {
                // Overage: Debit Inventory Asset
                je_lines.push(NewJournalLineInput {
                    account_id: asset_acc.clone(),
                    description: format!("Cycle count {} overage adjustment", count_number),
                    debit_cents: *delta,
                    credit_cents: 0,
                });
            } else {
                // Shrinkage: Credit Inventory Asset
                je_lines.push(NewJournalLineInput {
                    account_id: asset_acc.clone(),
                    description: format!("Cycle count {} shrinkage adjustment", count_number),
                    debit_cents: 0,
                    credit_cents: -*delta,
                });
            }
        }

        if net_total > 0 {
            je_lines.push(NewJournalLineInput {
                account_id: shrink_acc.to_string(),
                description: format!("Cycle count {} inventory overage", count_number),
                debit_cents: 0,
                credit_cents: net_total,
            });
        } else if net_total < 0 {
            je_lines.push(NewJournalLineInput {
                account_id: shrink_acc.to_string(),
                description: format!("Cycle count {} inventory shrinkage", count_number),
                debit_cents: -net_total,
                credit_cents: 0,
            });
        }

        let prepared_je = if !je_lines.is_empty() {
            let je_input = NewJournalEntryInput {
                entry_number: Some(self.next_entry_number()?),
                entry_date: count_date.clone(),
                memo: format!("Inventory cycle count variance adjustment ({})", count_number),
                post_immediately: true,
                source_type: Some("CYCLE_COUNT_ADJUSTMENT".to_string()),
                lines: je_lines,
            };
            let closing_date = self.get_company_metadata()?.and_then(|m| m.closing_date);
            validate_journal_entry_input(&je_input, closing_date.as_deref())?;
            Some(je_input)
        } else {
            None
        };

        let now = Utc::now().to_rfc3339();
        {
            let tx = self.sqlite.transaction().map_err(db_err)?;

            // Update stock balances atomically.
            for line in &counted_lines {
                if line.variance_qty.abs() <= 1e-9 {
                    continue;
                }
                if let Some(ref wid) = line.warehouse_id {
                    tx.execute(
                        "UPDATE inventory_site_stock
                         SET qty_on_hand = ?1, updated_at = ?2
                         WHERE warehouse_id = ?3 AND item_id = ?4",
                        params![line.counted_qty, now, wid, line.item_id],
                    )
                    .map_err(db_err)?;

                    let existing_global: Option<i64> = tx
                        .query_row(
                            "SELECT quantity_on_hand FROM inventory_item_stock WHERE item_id = ?1",
                            params![line.item_id],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(db_err)?;
                    if let Some(old_qty) = existing_global {
                        let new_global = (old_qty + line.variance_qty.round() as i64).max(0);
                        tx.execute(
                            "UPDATE inventory_item_stock
                             SET quantity_on_hand = ?1, updated_at = ?2
                             WHERE item_id = ?3",
                            params![new_global, now, line.item_id],
                        )
                        .map_err(db_err)?;
                    }
                } else {
                    let new_qty = line.counted_qty.round().max(0.0) as i64;
                    tx.execute(
                        "INSERT INTO inventory_item_stock (item_id, quantity_on_hand, reorder_point, average_cost_cents, updated_at)
                         VALUES (?1, ?2, 5, ?3, ?4)
                         ON CONFLICT(item_id) DO UPDATE SET
                             quantity_on_hand = excluded.quantity_on_hand,
                             updated_at = excluded.updated_at",
                        params![line.item_id, new_qty, line.unit_cost_cents, now],
                    )
                    .map_err(db_err)?;
                }
            }

            let je_id = if let Some(je_input) = prepared_je {
                let entry_id = Uuid::new_v4().to_string();
                let entry_number = je_input.entry_number.clone().unwrap_or_default();
                tx.execute(
                    "INSERT INTO journal_entries (
                        id, entry_number, entry_date, memo, status, source_type,
                        source_id, reversed_by_id, created_at, posted_at
                    ) VALUES (?1, ?2, ?3, ?4, 'POSTED', 'CYCLE_COUNT_ADJUSTMENT', ?5, NULL, ?6, ?6)",
                    params![
                        entry_id,
                        entry_number,
                        je_input.entry_date,
                        je_input.memo,
                        cid,
                        now
                    ],
                )
                .map_err(db_err)?;

                for (idx, jl) in je_input.lines.iter().enumerate() {
                    let acc_active: Option<i64> = tx
                        .query_row(
                            "SELECT is_active FROM accounts WHERE id = ?1",
                            params![jl.account_id],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(db_err)?;
                    match acc_active {
                        None => {
                            return Err(LedgerError::NotFound(format!(
                                "Account '{}' does not exist",
                                jl.account_id
                            )));
                        }
                        Some(0) => {
                            return Err(LedgerError::Validation(format!(
                                "Account '{}' is inactive",
                                jl.account_id
                            )));
                        }
                        _ => {}
                    }
                    tx.execute(
                        "INSERT INTO journal_lines (
                            id, journal_entry_id, line_number, account_id, description, debit_cents, credit_cents
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![
                            Uuid::new_v4().to_string(),
                            entry_id,
                            (idx + 1) as i64,
                            jl.account_id,
                            jl.description,
                            jl.debit_cents,
                            jl.credit_cents
                        ],
                    )
                    .map_err(db_err)?;
                }

                Self::record_audit(
                    &tx,
                    "JOURNAL_ENTRY_POSTED",
                    "JOURNAL_ENTRY",
                    &entry_id,
                    &format!("POSTED {} ({}) - {}", entry_number, count_date, je_input.memo),
                )?;

                Some(entry_id)
            } else {
                None
            };

            let total_variance_value_cents: i64 = counted_lines
                .iter()
                .map(|l| l.variance_value_cents)
                .sum();

            tx.execute(
                "UPDATE inventory_cycle_counts
                 SET status = 'POSTED',
                     total_variance_value_cents = ?1,
                     adjustment_journal_entry_id = ?2,
                     posted_at = ?3
                 WHERE id = ?4",
                params![total_variance_value_cents, je_id, now, cid],
            )
            .map_err(db_err)?;

            Self::record_audit(
                &tx,
                "CYCLE_COUNT_POSTED",
                "CYCLE_COUNT",
                cid,
                &format!(
                    "Posted cycle count {} (variance ${:.2})",
                    count_number,
                    total_variance_value_cents as f64 / 100.0
                ),
            )?;

            tx.commit().map_err(db_err)?;
        }

        self.get_inventory_cycle_count(cid)
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 2. Barcode & SKU Lookup
    // ─────────────────────────────────────────────────────────────────────────

    pub fn set_item_barcode(
        &mut self,
        item_id: &str,
        barcode_value: &str,
        barcode_format: &str,
    ) -> LedgerResult<ItemBarcodeRecord> {
        self.ensure_inv_fulfillment_tables()?;
        let iid = item_id.trim();
        let value = barcode_value.trim();
        let format = {
            let f = barcode_format.trim().to_uppercase();
            if f.is_empty() {
                "CODE128".to_string()
            } else {
                f
            }
        };

        if iid.is_empty() {
            return Err(LedgerError::Validation("Item ID is required".to_string()));
        }
        if value.is_empty() {
            return Err(LedgerError::Validation(
                "Barcode value cannot be empty".to_string(),
            ));
        }

        let item_meta: (String, i64) = self
            .sqlite
            .query_row(
                "SELECT name, sales_price_cents FROM items WHERE id = ?1",
                params![iid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Item '{}' not found", iid)))?;

        let dup_item: Option<String> = self
            .sqlite
            .query_row(
                "SELECT item_id FROM item_barcodes WHERE UPPER(barcode_value) = UPPER(?1) AND item_id != ?2",
                params![value, iid],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if dup_item.is_some() {
            return Err(LedgerError::Conflict(format!(
                "Barcode '{}' is already assigned to another item",
                value
            )));
        }

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO item_barcodes (item_id, barcode_value, barcode_format, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(item_id) DO UPDATE SET
                     barcode_value = excluded.barcode_value,
                     barcode_format = excluded.barcode_format,
                     updated_at = excluded.updated_at",
                params![iid, value, format, now],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "ITEM_BARCODE_SET",
            "ITEM",
            iid,
            &format!("Assigned {} barcode '{}' to {}", format, value, item_meta.0),
        )?;

        let quantity_on_hand = self.load_item_qty_on_hand(iid)?;
        Ok(ItemBarcodeRecord {
            item_id: iid.to_string(),
            sku: derive_sku(&item_meta.0),
            item_name: item_meta.0,
            barcode_value: value.to_string(),
            barcode_format: format,
            sales_price_cents: item_meta.1,
            quantity_on_hand,
            updated_at: now,
        })
    }

    pub fn lookup_item_by_barcode(
        &self,
        barcode_value: &str,
    ) -> LedgerResult<Option<ItemBarcodeRecord>> {
        self.ensure_inv_fulfillment_tables()?;
        let query = barcode_value.trim();
        if query.is_empty() {
            return Ok(None);
        }

        let row: Option<(String, String, String, String, i64, String)> = self
            .sqlite
            .query_row(
                "SELECT b.item_id, i.name, b.barcode_value, b.barcode_format, i.sales_price_cents, b.updated_at
                 FROM item_barcodes b
                 JOIN items i ON i.id = b.item_id
                 WHERE UPPER(b.barcode_value) = UPPER(?1)
                 LIMIT 1",
                params![query],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?;

        if let Some((item_id, item_name, bv, bf, sales_price_cents, updated_at)) = row {
            let quantity_on_hand = self.load_item_qty_on_hand(&item_id)?;
            return Ok(Some(ItemBarcodeRecord {
                item_id,
                sku: derive_sku(&item_name),
                item_name,
                barcode_value: bv,
                barcode_format: bf,
                sales_price_cents,
                quantity_on_hand,
                updated_at,
            }));
        }

        // Fallback: match item SKU prefix ("SKU — Name") if no explicit barcode matches.
        let sku_prefix = format!("{} — %", query);
        let sku_row: Option<(String, String, i64, String)> = self
            .sqlite
            .query_row(
                "SELECT id, name, sales_price_cents, created_at
                 FROM items
                 WHERE UPPER(name) LIKE UPPER(?1)
                 LIMIT 1",
                params![sku_prefix],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(db_err)?;

        if let Some((item_id, item_name, sales_price_cents, created_at)) = sku_row {
            let barcode_opt: Option<(String, String, String)> = self
                .sqlite
                .query_row(
                    "SELECT barcode_value, barcode_format, updated_at
                     FROM item_barcodes WHERE item_id = ?1",
                    params![item_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(db_err)?;
            let quantity_on_hand = self.load_item_qty_on_hand(&item_id)?;
            let (bv, bf, updated_at) =
                barcode_opt.unwrap_or_else(|| (String::new(), "SKU".to_string(), created_at));
            return Ok(Some(ItemBarcodeRecord {
                item_id,
                sku: derive_sku(&item_name),
                item_name,
                barcode_value: bv,
                barcode_format: bf,
                sales_price_cents,
                quantity_on_hand,
                updated_at,
            }));
        }

        Ok(None)
    }

    pub fn list_item_barcodes(&self) -> LedgerResult<Vec<ItemBarcodeRecord>> {
        self.ensure_inv_fulfillment_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT b.item_id, i.name, b.barcode_value, b.barcode_format, i.sales_price_cents, b.updated_at
                 FROM item_barcodes b
                 JOIN items i ON i.id = b.item_id
                 ORDER BY i.name ASC",
            )
            .map_err(db_err)?;

        let rows: Vec<(String, String, String, String, i64, String)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let mut out = Vec::with_capacity(rows.len());
        for (item_id, item_name, barcode_value, barcode_format, sales_price_cents, updated_at) in
            rows
        {
            let quantity_on_hand = self.load_item_qty_on_hand(&item_id)?;
            out.push(ItemBarcodeRecord {
                item_id,
                sku: derive_sku(&item_name),
                item_name,
                barcode_value,
                barcode_format,
                sales_price_cents,
                quantity_on_hand,
                updated_at,
            });
        }
        Ok(out)
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 3. Drop-Ship POs & Backorder Tracking
    // ─────────────────────────────────────────────────────────────────────────

    pub fn create_drop_ship_po_from_sales_order(
        &mut self,
        input: CreateDropShipPoInput,
    ) -> LedgerResult<DropShipOrderRecord> {
        self.ensure_inv_fulfillment_tables()?;
        validate_iso_date(&input.po_date)?;
        if !input.expected_date.trim().is_empty() {
            validate_iso_date(&input.expected_date)?;
        }

        let so_id = input.sales_order_id.trim();
        let vendor_id = input.vendor_id.trim();

        let (so_number, customer_id, customer_name, so_status): (String, String, String, String) =
            self.sqlite
                .query_row(
                    "SELECT so_number, customer_id, customer_name, status
                     FROM sales_orders WHERE id = ?1",
                    params![so_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()
                .map_err(db_err)?
                .ok_or_else(|| {
                    LedgerError::NotFound(format!("Sales Order '{}' not found", so_id))
                })?;

        if so_status == "CLOSED" || so_status == "FULFILLED" {
            return Err(LedgerError::Validation(format!(
                "Sales Order {} is already '{}' and cannot be drop-shipped",
                so_number, so_status
            )));
        }

        let (cust_company, cust_address): (String, String) = self
            .sqlite
            .query_row(
                "SELECT company_name, billing_address FROM customers WHERE id = ?1",
                params![customer_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?
            .unwrap_or_default();

        let vendor_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM vendors WHERE id = ?1",
                params![vendor_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Vendor '{}' not found", vendor_id)))?;

        struct SoOpenLine {
            item_id: Option<String>,
            item_name: String,
            description: String,
            open_qty_hundredths: i64,
            unit_price_cents: i64,
            class_name: Option<String>,
        }

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT item_id, item_name, description,
                        quantity_ordered_hundredths, quantity_fulfilled_hundredths,
                        unit_price_cents, class_name
                 FROM sales_order_lines
                 WHERE so_id = ?1
                 ORDER BY line_number ASC",
            )
            .map_err(db_err)?;

        let open_lines: Vec<SoOpenLine> = stmt
            .query_map(params![so_id], |r| {
                let ordered: i64 = r.get(3)?;
                let fulfilled: i64 = r.get(4)?;
                Ok(SoOpenLine {
                    item_id: r.get(0)?,
                    item_name: r.get(1)?,
                    description: r.get(2)?,
                    open_qty_hundredths: ordered - fulfilled,
                    unit_price_cents: r.get(5)?,
                    class_name: r.get(6)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?
            .into_iter()
            .filter(|l| l.open_qty_hundredths > 0)
            .collect();
        drop(stmt);

        if open_lines.is_empty() {
            return Err(LedgerError::Validation(format!(
                "Sales Order {} has no open unfulfilled lines to drop-ship",
                so_number
            )));
        }

        let default_cogs_acc = self.resolve_or_create_system_account(
            "5000",
            "Cost of Goods Sold",
            AccountSubtype::CostOfGoodsSold,
        )?;

        let mut po_lines = Vec::with_capacity(open_lines.len());
        for line in &open_lines {
            let po_qty = ((line.open_qty_hundredths as f64) / 100.0).ceil().max(1.0) as i64;
            let (exp_acc_id, item_cost_cents): (String, i64) = match line.item_id.as_deref() {
                Some(iid) if !iid.trim().is_empty() => {
                    let meta: Option<(Option<String>, Option<String>, i64)> = self
                        .sqlite
                        .query_row(
                            "SELECT expense_account_id, asset_account_id, purchase_cost_cents
                             FROM items WHERE id = ?1",
                            params![iid],
                            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                        )
                        .optional()
                        .map_err(db_err)?;
                    match meta {
                        Some((exp_opt, asset_opt, cost)) => {
                            let acc = exp_opt
                                .filter(|s| !s.trim().is_empty())
                                .or_else(|| asset_opt.filter(|s| !s.trim().is_empty()))
                                .unwrap_or_else(|| default_cogs_acc.clone());
                            (acc, cost)
                        }
                        None => (default_cogs_acc.clone(), 0),
                    }
                }
                _ => (default_cogs_acc.clone(), 0),
            };

            let unit_cost_cents = if item_cost_cents > 0 {
                item_cost_cents
            } else if let Some(override_cost) = input.default_unit_cost_cents.filter(|&c| c > 0) {
                override_cost
            } else {
                line.unit_price_cents.max(1)
            };
            let amount_cents = po_qty.checked_mul(unit_cost_cents).ok_or_else(|| {
                LedgerError::Validation("Drop-ship PO line amount overflow".to_string())
            })?;

            let desc = if line.description.trim().is_empty() {
                format!("Drop-ship for {}", so_number)
            } else {
                format!("{} (Drop-ship for {})", line.description.trim(), so_number)
            };

            po_lines.push(NewPurchaseOrderLineInput {
                expense_account_id: exp_acc_id,
                item_id: line.item_id.clone(),
                item_name: Some(line.item_name.clone()),
                description: desc,
                quantity: po_qty,
                unit_cost_cents,
                amount_cents,
                customer_job_id: Some(customer_id.clone()),
                class_name: line.class_name.clone(),
            });
        }

        let ship_to_name = normalize_opt_str(input.ship_to_name.as_deref()).unwrap_or_else(|| {
            if !cust_company.trim().is_empty() {
                cust_company
            } else {
                customer_name.clone()
            }
        });
        let ship_to_address = normalize_opt_str(input.ship_to_address.as_deref())
            .unwrap_or_else(|| cust_address.trim().to_string());
        let user_memo = normalize_opt_str(input.memo.as_deref()).unwrap_or_default();
        let po_memo = if user_memo.is_empty() {
            format!(
                "DROP SHIP for {} | Ship To: {} ({})",
                so_number, ship_to_name, ship_to_address
            )
        } else {
            format!(
                "DROP SHIP for {} | Ship To: {} ({}) — {}",
                so_number, ship_to_name, ship_to_address, user_memo
            )
        };

        let expected_date = if input.expected_date.trim().is_empty() {
            input.po_date.trim().to_string()
        } else {
            input.expected_date.trim().to_string()
        };

        let po = self.create_purchase_order(NewPurchaseOrderInput {
            po_number: None,
            vendor_id: vendor_id.to_string(),
            po_date: input.po_date.trim().to_string(),
            expected_date,
            memo: po_memo.clone(),
            lines: po_lines,
        })?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let order_date = input.po_date.trim().to_string();

        self.sqlite
            .execute(
                "INSERT INTO drop_ship_orders (
                    id, sales_order_id, so_number, purchase_order_id, po_number,
                    vendor_id, vendor_name, customer_id, customer_name,
                    ship_to_name, ship_to_address, order_date, status,
                    total_cost_cents, memo, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'ORDERED', ?13, ?14, ?15)",
                params![
                    id,
                    so_id,
                    so_number,
                    po.id,
                    po.po_number,
                    vendor_id,
                    vendor_name,
                    customer_id,
                    customer_name,
                    ship_to_name,
                    ship_to_address,
                    order_date,
                    po.total_cents,
                    user_memo,
                    now
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "DROP_SHIP_PO_CREATED",
            "DROP_SHIP_ORDER",
            &id,
            &format!(
                "Created drop-ship PO {} from SO {} for customer {} via {}",
                po.po_number, so_number, customer_name, vendor_name
            ),
        )?;

        Ok(DropShipOrderRecord {
            id,
            sales_order_id: so_id.to_string(),
            so_number,
            purchase_order_id: po.id,
            po_number: po.po_number,
            vendor_id: vendor_id.to_string(),
            vendor_name,
            customer_id,
            customer_name,
            ship_to_name,
            ship_to_address,
            order_date,
            status: "ORDERED".to_string(),
            total_cost_cents: po.total_cents,
            memo: user_memo,
            created_at: now,
        })
    }

    pub fn list_drop_ship_orders(&self) -> LedgerResult<Vec<DropShipOrderRecord>> {
        self.ensure_inv_fulfillment_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, sales_order_id, so_number, purchase_order_id, po_number,
                        vendor_id, vendor_name, customer_id, customer_name,
                        ship_to_name, ship_to_address, order_date, status,
                        total_cost_cents, memo, created_at
                 FROM drop_ship_orders
                 ORDER BY order_date DESC, created_at DESC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], |r| {
                Ok(DropShipOrderRecord {
                    id: r.get(0)?,
                    sales_order_id: r.get(1)?,
                    so_number: r.get(2)?,
                    purchase_order_id: r.get(3)?,
                    po_number: r.get(4)?,
                    vendor_id: r.get(5)?,
                    vendor_name: r.get(6)?,
                    customer_id: r.get(7)?,
                    customer_name: r.get(8)?,
                    ship_to_name: r.get(9)?,
                    ship_to_address: r.get(10)?,
                    order_date: r.get(11)?,
                    status: r.get(12)?,
                    total_cost_cents: r.get(13)?,
                    memo: r.get(14)?,
                    created_at: r.get(15)?,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn get_backorder_report(&self) -> LedgerResult<BackorderReport> {
        self.ensure_inv_fulfillment_tables()?;

        let mut so_stmt = self
            .sqlite
            .prepare(
                "SELECT so.id, so.so_number, so.customer_id, so.customer_name, so.ship_date,
                        l.item_id, l.item_name,
                        l.quantity_ordered_hundredths, l.quantity_fulfilled_hundredths,
                        l.unit_price_cents
                 FROM sales_order_lines l
                 JOIN sales_orders so ON so.id = l.so_id
                 WHERE so.status IN ('OPEN', 'PARTIAL')
                   AND l.quantity_ordered_hundredths > l.quantity_fulfilled_hundredths
                 ORDER BY so.ship_date ASC, so.so_number ASC, l.line_number ASC",
            )
            .map_err(db_err)?;

        let sales_order_lines: Vec<BackorderSalesLine> = so_stmt
            .query_map([], |r| {
                let ordered_h: i64 = r.get(7)?;
                let fulfilled_h: i64 = r.get(8)?;
                let open_h = ordered_h - fulfilled_h;
                let unit_price_cents: i64 = r.get(9)?;
                let open_amount_cents =
                    ((open_h as i128 * unit_price_cents as i128) / 100) as i64;
                Ok(BackorderSalesLine {
                    sales_order_id: r.get(0)?,
                    so_number: r.get(1)?,
                    customer_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    ship_date: r.get(4)?,
                    item_id: r.get(5)?,
                    item_name: r.get(6)?,
                    ordered_qty: ordered_h as f64 / 100.0,
                    fulfilled_qty: fulfilled_h as f64 / 100.0,
                    open_qty: open_h as f64 / 100.0,
                    unit_price_cents,
                    open_amount_cents,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let mut po_stmt = self
            .sqlite
            .prepare(
                "SELECT po.id, po.po_number, po.vendor_id, po.vendor_name, po.expected_date,
                        l.item_id, COALESCE(l.item_name, l.description),
                        l.quantity, COALESCE(l.quantity_received, 0),
                        l.unit_cost_cents
                 FROM purchase_order_lines l
                 JOIN purchase_orders po ON po.id = l.po_id
                 WHERE po.status IN ('OPEN', 'PARTIAL')
                   AND l.quantity > COALESCE(l.quantity_received, 0)
                 ORDER BY po.expected_date ASC, po.po_number ASC, l.line_number ASC",
            )
            .map_err(db_err)?;

        let purchase_order_lines: Vec<BackorderPoLine> = po_stmt
            .query_map([], |r| {
                let ordered: i64 = r.get(7)?;
                let received: i64 = r.get(8)?;
                let open = ordered - received;
                let unit_cost_cents: i64 = r.get(9)?;
                let open_amount_cents = open * unit_cost_cents;
                Ok(BackorderPoLine {
                    po_id: r.get(0)?,
                    po_number: r.get(1)?,
                    vendor_id: r.get(2)?,
                    vendor_name: r.get(3)?,
                    expected_date: r.get(4)?,
                    item_id: r.get(5)?,
                    item_name: r.get(6)?,
                    ordered_qty: ordered as f64,
                    received_qty: received as f64,
                    open_qty: open as f64,
                    unit_cost_cents,
                    open_amount_cents,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let sales_backorder_line_count = sales_order_lines.len();
        let sales_backorder_total_qty: f64 = sales_order_lines.iter().map(|l| l.open_qty).sum();
        let sales_backorder_total_cents: i64 =
            sales_order_lines.iter().map(|l| l.open_amount_cents).sum();

        let po_backorder_line_count = purchase_order_lines.len();
        let po_backorder_total_qty: f64 = purchase_order_lines.iter().map(|l| l.open_qty).sum();
        let po_backorder_total_cents: i64 = purchase_order_lines
            .iter()
            .map(|l| l.open_amount_cents)
            .sum();

        Ok(BackorderReport {
            sales_backorder_line_count,
            sales_backorder_total_qty,
            sales_backorder_total_cents,
            po_backorder_line_count,
            po_backorder_total_qty,
            po_backorder_total_cents,
            sales_order_lines,
            purchase_order_lines,
            generated_at: Utc::now().to_rfc3339(),
        })
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 4. Serial Number Tracking & Recall Traceability
    // ─────────────────────────────────────────────────────────────────────────

    fn get_serial_record(&self, serial_id: &str) -> LedgerResult<InventorySerialRecord> {
        self.sqlite
            .query_row(
                "SELECT s.id, s.item_id, i.name, s.serial_number, s.lot_number,
                        s.warehouse_id, w.name, s.status, s.received_date, s.sold_date,
                        s.customer_id, c.name, s.invoice_id, inv.invoice_number,
                        s.notes, s.created_at
                 FROM inventory_serial_numbers s
                 JOIN items i ON i.id = s.item_id
                 LEFT JOIN inventory_warehouses w ON w.id = s.warehouse_id
                 LEFT JOIN customers c ON c.id = s.customer_id
                 LEFT JOIN invoices inv ON inv.id = s.invoice_id
                 WHERE s.id = ?1",
                params![serial_id],
                |r| {
                    let item_name: String = r.get(2)?;
                    Ok(InventorySerialRecord {
                        id: r.get(0)?,
                        item_id: r.get(1)?,
                        sku: derive_sku(&item_name),
                        item_name,
                        serial_number: r.get(3)?,
                        lot_number: r.get(4)?,
                        warehouse_id: r.get(5)?,
                        warehouse_name: r.get(6)?,
                        status: r.get(7)?,
                        received_date: r.get(8)?,
                        sold_date: r.get(9)?,
                        customer_id: r.get(10)?,
                        customer_name: r.get(11)?,
                        invoice_id: r.get(12)?,
                        invoice_number: r.get(13)?,
                        notes: r.get(14)?,
                        created_at: r.get(15)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Serial number record '{}' not found", serial_id))
            })
    }

    pub fn register_serial_numbers(
        &mut self,
        input: RegisterSerialNumbersInput,
    ) -> LedgerResult<Vec<InventorySerialRecord>> {
        self.ensure_inv_fulfillment_tables()?;
        validate_iso_date(&input.received_date)?;

        let item_id = input.item_id.trim();
        let item_exists: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM items WHERE id = ?1",
                params![item_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if item_exists.is_none() {
            return Err(LedgerError::NotFound(format!("Item '{}' not found", item_id)));
        }

        let warehouse_id = normalize_opt_str(input.warehouse_id.as_deref());
        if let Some(ref wid) = warehouse_id {
            let wh_exists: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT id FROM inventory_warehouses WHERE id = ?1",
                    params![wid],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            if wh_exists.is_none() {
                return Err(LedgerError::NotFound(format!(
                    "Warehouse '{}' not found",
                    wid
                )));
            }
        }

        if input.serial_numbers.is_empty() {
            return Err(LedgerError::Validation(
                "At least one serial number is required".to_string(),
            ));
        }

        let mut seen: HashSet<String> = HashSet::new();
        let mut cleaned_serials: Vec<String> = Vec::with_capacity(input.serial_numbers.len());
        for raw in &input.serial_numbers {
            let sn = raw.trim().to_string();
            if sn.is_empty() {
                return Err(LedgerError::Validation(
                    "Serial number cannot be empty".to_string(),
                ));
            }
            let key = sn.to_uppercase();
            if !seen.insert(key) {
                return Err(LedgerError::Conflict(format!(
                    "Duplicate serial number '{}' in registration batch",
                    sn
                )));
            }
            let existing: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT id FROM inventory_serial_numbers WHERE UPPER(serial_number) = UPPER(?1)",
                    params![sn],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?;
            if existing.is_some() {
                return Err(LedgerError::Conflict(format!(
                    "Serial number '{}' is already registered",
                    sn
                )));
            }
            cleaned_serials.push(sn);
        }

        let lot_number = normalize_opt_str(input.lot_number.as_deref()).unwrap_or_default();
        let notes = normalize_opt_str(input.notes.as_deref()).unwrap_or_default();
        let received_date = input.received_date.trim().to_string();
        let now = Utc::now().to_rfc3339();
        let mut created_ids = Vec::with_capacity(cleaned_serials.len());

        {
            let tx = self.sqlite.transaction().map_err(db_err)?;
            for sn in &cleaned_serials {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO inventory_serial_numbers (
                        id, item_id, serial_number, lot_number, warehouse_id, status,
                        received_date, sold_date, customer_id, invoice_id, notes, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, 'IN_STOCK', ?6, NULL, NULL, NULL, ?7, ?8)",
                    params![
                        id,
                        item_id,
                        sn,
                        lot_number,
                        warehouse_id,
                        received_date,
                        notes,
                        now
                    ],
                )
                .map_err(db_err)?;
                created_ids.push(id);
            }

            Self::record_audit(
                &tx,
                "SERIAL_NUMBERS_REGISTERED",
                "ITEM",
                item_id,
                &format!(
                    "Registered {} serial number(s) (lot '{}')",
                    created_ids.len(),
                    lot_number
                ),
            )?;

            tx.commit().map_err(db_err)?;
        }

        let mut out = Vec::with_capacity(created_ids.len());
        for id in created_ids {
            out.push(self.get_serial_record(&id)?);
        }
        Ok(out)
    }

    pub fn assign_serial_to_sale(
        &mut self,
        serial_id: &str,
        customer_id: &str,
        invoice_id: Option<&str>,
        sold_date: &str,
    ) -> LedgerResult<InventorySerialRecord> {
        self.ensure_inv_fulfillment_tables()?;
        validate_iso_date(sold_date)?;

        let sid = serial_id.trim();
        let cid = customer_id.trim();
        let inv_id = normalize_opt_str(invoice_id);

        let (serial_number, status): (String, String) = self
            .sqlite
            .query_row(
                "SELECT serial_number, status FROM inventory_serial_numbers WHERE id = ?1",
                params![sid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Serial number record '{}' not found", sid))
            })?;

        if status == "SOLD" {
            return Err(LedgerError::Conflict(format!(
                "Serial number '{}' is already marked SOLD",
                serial_number
            )));
        }
        if status == "QUARANTINED" {
            return Err(LedgerError::Validation(format!(
                "Serial number '{}' is QUARANTINED and cannot be sold",
                serial_number
            )));
        }

        let customer_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM customers WHERE id = ?1",
                params![cid],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Customer '{}' not found", cid)))?;

        if let Some(ref iid) = inv_id {
            let inv_exists: Option<String> = self
                .sqlite
                .query_row("SELECT id FROM invoices WHERE id = ?1", params![iid], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(db_err)?;
            if inv_exists.is_none() {
                return Err(LedgerError::NotFound(format!("Invoice '{}' not found", iid)));
            }
        }

        self.sqlite
            .execute(
                "UPDATE inventory_serial_numbers
                 SET status = 'SOLD', customer_id = ?1, invoice_id = ?2, sold_date = ?3
                 WHERE id = ?4",
                params![cid, inv_id, sold_date.trim(), sid],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "SERIAL_ASSIGNED_TO_SALE",
            "SERIAL",
            sid,
            &format!("Assigned serial '{}' to customer {}", serial_number, customer_name),
        )?;

        self.get_serial_record(sid)
    }

    pub fn list_serial_numbers(
        &self,
        item_id: Option<&str>,
        status_filter: Option<&str>,
    ) -> LedgerResult<Vec<InventorySerialRecord>> {
        self.ensure_inv_fulfillment_tables()?;

        let item_opt = normalize_opt_str(item_id);
        let status_opt = status_filter
            .map(|s| s.trim().to_uppercase())
            .filter(|s| !s.is_empty() && s != "ALL");

        let base_sql = "SELECT s.id, s.item_id, i.name, s.serial_number, s.lot_number,
                               s.warehouse_id, w.name, s.status, s.received_date, s.sold_date,
                               s.customer_id, c.name, s.invoice_id, inv.invoice_number,
                               s.notes, s.created_at
                        FROM inventory_serial_numbers s
                        JOIN items i ON i.id = s.item_id
                        LEFT JOIN inventory_warehouses w ON w.id = s.warehouse_id
                        LEFT JOIN customers c ON c.id = s.customer_id
                        LEFT JOIN invoices inv ON inv.id = s.invoice_id";

        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<InventorySerialRecord> {
            let item_name: String = r.get(2)?;
            Ok(InventorySerialRecord {
                id: r.get(0)?,
                item_id: r.get(1)?,
                sku: derive_sku(&item_name),
                item_name,
                serial_number: r.get(3)?,
                lot_number: r.get(4)?,
                warehouse_id: r.get(5)?,
                warehouse_name: r.get(6)?,
                status: r.get(7)?,
                received_date: r.get(8)?,
                sold_date: r.get(9)?,
                customer_id: r.get(10)?,
                customer_name: r.get(11)?,
                invoice_id: r.get(12)?,
                invoice_number: r.get(13)?,
                notes: r.get(14)?,
                created_at: r.get(15)?,
            })
        };

        let mut out = Vec::new();
        match (item_opt.as_deref(), status_opt.as_deref()) {
            (Some(iid), Some(st)) => {
                let sql = format!(
                    "{} WHERE s.item_id = ?1 AND UPPER(s.status) = ?2 ORDER BY s.received_date DESC, s.serial_number ASC",
                    base_sql
                );
                let mut stmt = self.sqlite.prepare(&sql).map_err(db_err)?;
                let rows = stmt.query_map(params![iid, st], map_row).map_err(db_err)?;
                for r in rows {
                    out.push(r.map_err(db_err)?);
                }
            }
            (Some(iid), None) => {
                let sql = format!(
                    "{} WHERE s.item_id = ?1 ORDER BY s.received_date DESC, s.serial_number ASC",
                    base_sql
                );
                let mut stmt = self.sqlite.prepare(&sql).map_err(db_err)?;
                let rows = stmt.query_map(params![iid], map_row).map_err(db_err)?;
                for r in rows {
                    out.push(r.map_err(db_err)?);
                }
            }
            (None, Some(st)) => {
                let sql = format!(
                    "{} WHERE UPPER(s.status) = ?1 ORDER BY s.received_date DESC, s.serial_number ASC",
                    base_sql
                );
                let mut stmt = self.sqlite.prepare(&sql).map_err(db_err)?;
                let rows = stmt.query_map(params![st], map_row).map_err(db_err)?;
                for r in rows {
                    out.push(r.map_err(db_err)?);
                }
            }
            (None, None) => {
                let sql = format!(
                    "{} ORDER BY s.received_date DESC, s.serial_number ASC",
                    base_sql
                );
                let mut stmt = self.sqlite.prepare(&sql).map_err(db_err)?;
                let rows = stmt.query_map([], map_row).map_err(db_err)?;
                for r in rows {
                    out.push(r.map_err(db_err)?);
                }
            }
        }
        Ok(out)
    }

    pub fn run_lot_serial_recall_trace(&self, query: &str) -> LedgerResult<RecallTraceReport> {
        self.ensure_inv_fulfillment_tables()?;
        let q = query.trim();
        if q.is_empty() {
            return Err(LedgerError::Validation(
                "Recall trace query cannot be empty".to_string(),
            ));
        }

        let pattern = format!("%{}%", q);
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT s.id, s.item_id, i.name, s.serial_number, s.lot_number,
                        s.warehouse_id, w.name, s.status, s.received_date, s.sold_date,
                        s.customer_id, c.name, s.invoice_id, inv.invoice_number,
                        s.notes, s.created_at
                 FROM inventory_serial_numbers s
                 JOIN items i ON i.id = s.item_id
                 LEFT JOIN inventory_warehouses w ON w.id = s.warehouse_id
                 LEFT JOIN customers c ON c.id = s.customer_id
                 LEFT JOIN invoices inv ON inv.id = s.invoice_id
                 WHERE UPPER(s.serial_number) LIKE UPPER(?1)
                    OR UPPER(s.lot_number) LIKE UPPER(?1)
                 ORDER BY s.status ASC, s.serial_number ASC",
            )
            .map_err(db_err)?;

        let serials: Vec<InventorySerialRecord> = stmt
            .query_map(params![pattern], |r| {
                let item_name: String = r.get(2)?;
                Ok(InventorySerialRecord {
                    id: r.get(0)?,
                    item_id: r.get(1)?,
                    sku: derive_sku(&item_name),
                    item_name,
                    serial_number: r.get(3)?,
                    lot_number: r.get(4)?,
                    warehouse_id: r.get(5)?,
                    warehouse_name: r.get(6)?,
                    status: r.get(7)?,
                    received_date: r.get(8)?,
                    sold_date: r.get(9)?,
                    customer_id: r.get(10)?,
                    customer_name: r.get(11)?,
                    invoice_id: r.get(12)?,
                    invoice_number: r.get(13)?,
                    notes: r.get(14)?,
                    created_at: r.get(15)?,
                })
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let mut in_stock_count = 0usize;
        let mut sold_count = 0usize;
        let mut quarantined_count = 0usize;

        let mut cust_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut inv_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut wh_map: BTreeMap<(String, Option<String>), (String, String, usize)> =
            BTreeMap::new();

        for s in &serials {
            match s.status.as_str() {
                "IN_STOCK" | "RESERVED" | "RETURNED" => in_stock_count += 1,
                "SOLD" => sold_count += 1,
                "QUARANTINED" => quarantined_count += 1,
                _ => {}
            }

            if let Some(ref cid) = s.customer_id {
                cust_map
                    .entry(cid.clone())
                    .or_default()
                    .push(s.serial_number.clone());
            }
            if let Some(ref iid) = s.invoice_id {
                inv_map
                    .entry(iid.clone())
                    .or_default()
                    .push(s.serial_number.clone());
            }
            if s.status != "SOLD" {
                let key = (s.item_id.clone(), s.warehouse_id.clone());
                let entry = wh_map.entry(key).or_insert_with(|| {
                    (
                        s.item_name.clone(),
                        s.warehouse_name
                            .clone()
                            .unwrap_or_else(|| "Unassigned".to_string()),
                        0usize,
                    )
                });
                entry.2 += 1;
            }
        }

        let mut affected_customers = Vec::with_capacity(cust_map.len());
        for (cid, serial_numbers) in cust_map {
            let (name, email, phone): (String, String, String) = self
                .sqlite
                .query_row(
                    "SELECT name, email, phone FROM customers WHERE id = ?1",
                    params![cid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(db_err)?
                .unwrap_or_else(|| ("Unknown".to_string(), String::new(), String::new()));
            affected_customers.push(RecallAffectedCustomer {
                customer_id: cid,
                customer_name: name,
                customer_email: email,
                customer_phone: phone,
                serial_count: serial_numbers.len(),
                serial_numbers,
            });
        }

        let mut affected_invoices = Vec::with_capacity(inv_map.len());
        for (iid, serial_numbers) in inv_map {
            let (invoice_number, invoice_date, customer_name): (String, String, String) = self
                .sqlite
                .query_row(
                    "SELECT invoice_number, invoice_date, customer_name FROM invoices WHERE id = ?1",
                    params![iid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(db_err)?
                .unwrap_or_else(|| ("Unknown".to_string(), String::new(), String::new()));
            affected_invoices.push(RecallAffectedInvoice {
                invoice_id: iid,
                invoice_number,
                invoice_date,
                customer_name,
                serial_numbers,
            });
        }

        let mut stock_cache: HashMap<(String, Option<String>), f64> = HashMap::new();
        let mut warehouse_stock = Vec::with_capacity(wh_map.len());
        for ((item_id, warehouse_id), (item_name, warehouse_name, serial_count)) in wh_map {
            let key = (item_id.clone(), warehouse_id.clone());
            let qty = if let Some(&cached) = stock_cache.get(&key) {
                cached
            } else {
                let qoh = if let Some(ref wid) = warehouse_id {
                    self.sqlite
                        .query_row(
                            "SELECT qty_on_hand FROM inventory_site_stock WHERE warehouse_id = ?1 AND item_id = ?2",
                            params![wid, item_id],
                            |r| r.get::<_, f64>(0),
                        )
                        .optional()
                        .map_err(db_err)?
                        .unwrap_or(0.0)
                } else {
                    self.load_item_qty_on_hand(&item_id)?
                };
                stock_cache.insert(key, qoh);
                qoh
            };
            warehouse_stock.push(RecallWarehouseStock {
                item_id,
                item_name,
                warehouse_id,
                warehouse_name,
                serial_count,
                warehouse_qty_on_hand: qty,
            });
        }

        Ok(RecallTraceReport {
            query: q.to_string(),
            matched_serial_count: serials.len(),
            in_stock_count,
            sold_count,
            quarantined_count,
            serials,
            affected_customers,
            affected_invoices,
            warehouse_stock,
            generated_at: Utc::now().to_rfc3339(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qb_enterprise_inv_rbac::{SetWarehouseStockInput, UpsertWarehouseInput};
    use crate::InitCompanyInput;
    use ledger_core::{
        ChartTemplate, NewCatalogItemInput, NewCustomerInput, NewInvoiceInput,
        NewInvoiceLineInput, NewSalesOrderInput, NewVendorInput,
    };

    fn setup_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Fulfill Test Co".to_string(),
                legal_name: "Fulfill Test Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();
        storage
    }

    fn create_test_item(
        storage: &mut LedgerStorage,
        name: &str,
        cost_cents: i64,
        price_cents: i64,
    ) -> String {
        let inv_acc = storage
            .resolve_or_create_system_account(
                "1300",
                "Inventory Asset",
                AccountSubtype::OtherCurrentAsset,
            )
            .unwrap();
        let cogs_acc = storage
            .resolve_or_create_system_account(
                "5000",
                "Cost of Goods Sold",
                AccountSubtype::CostOfGoodsSold,
            )
            .unwrap();
        let inc_acc = storage
            .resolve_or_create_system_account("4000", "Sales Income", AccountSubtype::Income)
            .unwrap();

        storage
            .create_catalog_item(NewCatalogItemInput {
                id: None,
                name: name.to_string(),
                item_type: "Inventory Part".to_string(),
                description: "Fulfillment test item".to_string(),
                sales_price_cents: price_cents,
                purchase_cost_cents: cost_cents,
                income_account_id: Some(inc_acc),
                expense_account_id: Some(cogs_acc),
                asset_account_id: Some(inv_acc),
                quantity_on_hand: Some(0),
                reorder_point: Some(0),
                is_taxable: true,
            })
            .unwrap()
            .id
    }

    fn create_test_warehouse(storage: &mut LedgerStorage, code: &str, name: &str) -> String {
        storage
            .upsert_warehouse(UpsertWarehouseInput {
                id: None,
                code: code.to_string(),
                name: name.to_string(),
                address: "100 Depot Dr".to_string(),
                is_default: true,
                active: true,
            })
            .unwrap()
            .id
    }

    fn create_test_customer(storage: &mut LedgerStorage, name: &str) -> String {
        storage
            .create_customer(NewCustomerInput {
                name: name.to_string(),
                company_name: format!("{} Corp", name),
                parent_id: None,
                email: "buyer@customer.test".to_string(),
                phone: "555-0199".to_string(),
                billing_address: "500 Oak St, Austin, TX 78701".to_string(),
                terms: "Net 30".to_string(),
                credit_limit_cents: 500_000,
            })
            .unwrap()
            .id
    }

    fn create_test_vendor(storage: &mut LedgerStorage, name: &str) -> String {
        storage
            .create_vendor(NewVendorInput {
                name: name.to_string(),
                company_name: name.to_string(),
                email: "dropship@vendor.test".to_string(),
                phone: "555-0122".to_string(),
                address: "200 Industrial Rd".to_string(),
                terms: "Net 30".to_string(),
                tax_id: "99-1122334".to_string(),
                is_1099_eligible: false,
            })
            .unwrap()
            .id
    }

    #[test]
    fn test_cycle_count_variance_and_balanced_je() {
        let mut storage = setup_storage();
        let wh_id = create_test_warehouse(&mut storage, "MAIN", "Main Warehouse");
        let item_short = create_test_item(&mut storage, "SKU-A — Brass Valve", 1_000, 2_500);
        let item_over = create_test_item(&mut storage, "SKU-B — Steel Gasket", 500, 1_200);

        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh_id.clone(),
                item_id: item_short.clone(),
                bin_location: "A1".to_string(),
                qty_on_hand: 20.0,
                reorder_point: 5.0,
                unit_cost_cents: 1_000,
            })
            .unwrap();
        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh_id.clone(),
                item_id: item_over.clone(),
                bin_location: "B2".to_string(),
                qty_on_hand: 10.0,
                reorder_point: 3.0,
                unit_cost_cents: 500,
            })
            .unwrap();

        let cc = storage
            .create_inventory_cycle_count(Some(&wh_id), "2026-11-15", "Q4 physical count")
            .unwrap();
        assert_eq!(cc.summary.status, "DRAFT");
        assert_eq!(cc.lines.len(), 2);

        let list = storage.list_inventory_cycle_counts().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, cc.summary.id);

        // Short 3 units @ $10 = -$30 (-3000c); over 2 units @ $5 = +$10 (+1000c); net = -$20 (-2000c)
        let counted = storage
            .update_cycle_count_lines(
                &cc.summary.id,
                vec![
                    UpdateCycleCountLineInput {
                        line_id: None,
                        item_id: Some(item_short.clone()),
                        warehouse_id: Some(wh_id.clone()),
                        counted_qty: 17.0,
                        notes: Some("3 damaged/missing".to_string()),
                    },
                    UpdateCycleCountLineInput {
                        line_id: None,
                        item_id: Some(item_over.clone()),
                        warehouse_id: Some(wh_id.clone()),
                        counted_qty: 12.0,
                        notes: Some("Found 2 extra in bin B2".to_string()),
                    },
                ],
            )
            .unwrap();
        assert_eq!(counted.summary.status, "COUNTED");
        assert_eq!(counted.summary.counted_line_count, 2);
        assert_eq!(counted.summary.total_variance_value_cents, -2_000);

        let shrinkage_acc = storage
            .resolve_or_create_system_account(
                "5090",
                "Inventory Shrinkage",
                AccountSubtype::CostOfGoodsSold,
            )
            .unwrap();
        let posted = storage
            .post_inventory_cycle_count_adjustment(&cc.summary.id, &shrinkage_acc)
            .unwrap();
        assert_eq!(posted.summary.status, "POSTED");
        let je_id = posted
            .summary
            .adjustment_journal_entry_id
            .expect("JE id should be populated");

        // Verify balanced GL journal entry (2000c debit, 2000c credit)
        let (debits, credits): (i64, i64) = storage
            .sqlite
            .query_row(
                "SELECT SUM(debit_cents), SUM(credit_cents) FROM journal_lines WHERE journal_entry_id = ?1",
                params![je_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(debits, 2_000);
        assert_eq!(credits, 2_000);

        // Verify warehouse stock updated atomically
        let q_short: f64 = storage
            .sqlite
            .query_row(
                "SELECT qty_on_hand FROM inventory_site_stock WHERE warehouse_id = ?1 AND item_id = ?2",
                params![wh_id, item_short],
                |r| r.get(0),
            )
            .unwrap();
        let q_over: f64 = storage
            .sqlite
            .query_row(
                "SELECT qty_on_hand FROM inventory_site_stock WHERE warehouse_id = ?1 AND item_id = ?2",
                params![wh_id, item_over],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(q_short, 17.0);
        assert_eq!(q_over, 12.0);

        // Re-posting must fail
        assert!(storage
            .post_inventory_cycle_count_adjustment(&cc.summary.id, &shrinkage_acc)
            .is_err());
    }

    #[test]
    fn test_barcode_crud_lookup_and_conflict() {
        let mut storage = setup_storage();
        let wh_id = create_test_warehouse(&mut storage, "BC", "Barcode WH");
        let item1 = create_test_item(&mut storage, "BAR-01 — Thermal Scanner", 8_000, 15_000);
        let item2 = create_test_item(&mut storage, "BAR-02 — Label Roll", 400, 900);

        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh_id,
                item_id: item1.clone(),
                bin_location: "Z1".to_string(),
                qty_on_hand: 7.0,
                reorder_point: 2.0,
                unit_cost_cents: 8_000,
            })
            .unwrap();

        let rec = storage
            .set_item_barcode(&item1, "012345678905", "upca")
            .unwrap();
        assert_eq!(rec.barcode_format, "UPCA");
        assert_eq!(rec.sku, "BAR-01");
        assert_eq!(rec.quantity_on_hand, 7.0);

        // Duplicate barcode on another item rejected
        assert!(storage
            .set_item_barcode(&item2, "012345678905", "CODE128")
            .is_err());

        // Exact lookup works
        let found = storage.lookup_item_by_barcode("012345678905").unwrap().unwrap();
        assert_eq!(found.item_id, item1);
        assert_eq!(found.barcode_value, "012345678905");

        // SKU fallback lookup works
        let by_sku = storage.lookup_item_by_barcode("BAR-02").unwrap().unwrap();
        assert_eq!(by_sku.item_id, item2);

        // Missing lookup returns None
        assert!(storage.lookup_item_by_barcode("NO-SUCH-CODE").unwrap().is_none());

        // Update existing barcode
        let updated = storage
            .set_item_barcode(&item1, "987654321098", "CODE128")
            .unwrap();
        assert_eq!(updated.barcode_value, "987654321098");
        assert!(storage.lookup_item_by_barcode("012345678905").unwrap().is_none());

        let all = storage.list_item_barcodes().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].barcode_value, "987654321098");
    }

    #[test]
    fn test_drop_ship_po_and_backorder_report() {
        let mut storage = setup_storage();
        let customer_id = create_test_customer(&mut storage, "DropShip Buyer");
        let vendor_id = create_test_vendor(&mut storage, "Direct Mfg");
        let item_id = create_test_item(&mut storage, "DS-100 — Custom Server", 200_000, 350_000);

        let so = storage
            .create_sales_order(NewSalesOrderInput {
                so_number: Some("SO-DS-1".to_string()),
                customer_id: customer_id.clone(),
                so_date: "2026-11-10".to_string(),
                ship_date: "2026-11-20".to_string(),
                memo: "Direct ship to customer datacenter".to_string(),
                customer_message: String::new(),
                tax_rate_bps: 0,
                lines: vec![NewInvoiceLineInput {
                    item_id: Some(item_id.clone()),
                    item_name: "DS-100 — Custom Server".to_string(),
                    description: "Rackmount 2U server".to_string(),
                    quantity_hundredths: 300, // 3 units
                    unit_price_cents: 350_000,
                    amount_cents: 1_050_000,
                    income_account_id: None,
                    class_name: None,
                    is_taxable: false,
                }],
            })
            .unwrap();

        let ds = storage
            .create_drop_ship_po_from_sales_order(CreateDropShipPoInput {
                sales_order_id: so.id.clone(),
                vendor_id: vendor_id.clone(),
                po_date: "2026-11-11".to_string(),
                expected_date: "2026-11-18".to_string(),
                ship_to_name: Some("Buyer DC Receiving".to_string()),
                ship_to_address: Some("777 Server Pkwy, Dallas, TX".to_string()),
                memo: Some("Blind ship with packing slip".to_string()),
                default_unit_cost_cents: None,
            })
            .unwrap();
        assert_eq!(ds.sales_order_id, so.id);
        assert_eq!(ds.so_number, "SO-DS-1");
        assert_eq!(ds.total_cost_cents, 3 * 200_000);
        assert_eq!(ds.ship_to_name, "Buyer DC Receiving");

        let list = storage.list_drop_ship_orders().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].purchase_order_id, ds.purchase_order_id);

        let report = storage.get_backorder_report().unwrap();
        assert!(report
            .sales_order_lines
            .iter()
            .any(|l| l.sales_order_id == so.id && l.open_qty == 3.0 && l.open_amount_cents == 1_050_000));
        assert!(report
            .purchase_order_lines
            .iter()
            .any(|l| l.po_id == ds.purchase_order_id && l.open_qty == 3.0 && l.open_amount_cents == 600_000));
    }

    #[test]
    fn test_serial_registration_sale_and_recall_trace() {
        let mut storage = setup_storage();
        let wh_id = create_test_warehouse(&mut storage, "MED", "Medical Vault");
        let customer_id = create_test_customer(&mut storage, "Apex Clinic");
        let item_id = create_test_item(&mut storage, "DEV-9 — Infusion Pump", 40_000, 95_000);

        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh_id.clone(),
                item_id: item_id.clone(),
                bin_location: "M-04".to_string(),
                qty_on_hand: 3.0,
                reorder_point: 1.0,
                unit_cost_cents: 40_000,
            })
            .unwrap();

        let registered = storage
            .register_serial_numbers(RegisterSerialNumbersInput {
                item_id: item_id.clone(),
                serial_numbers: vec![
                    "SN-LOT42-001".to_string(),
                    "SN-LOT42-002".to_string(),
                    "SN-LOT42-003".to_string(),
                ],
                lot_number: Some("LOT-2026-42".to_string()),
                warehouse_id: Some(wh_id.clone()),
                received_date: "2026-11-01".to_string(),
                notes: Some("Batch QA passed".to_string()),
            })
            .unwrap();
        assert_eq!(registered.len(), 3);
        assert!(registered.iter().all(|s| s.status == "IN_STOCK"));

        // Duplicate serial rejected cleanly
        let dup_err = storage.register_serial_numbers(RegisterSerialNumbersInput {
            item_id: item_id.clone(),
            serial_numbers: vec!["sn-lot42-001".to_string()],
            lot_number: Some("LOT-2026-42".to_string()),
            warehouse_id: Some(wh_id.clone()),
            received_date: "2026-11-02".to_string(),
            notes: None,
        });
        assert!(dup_err.is_err());

        // Create invoice & sell first serial
        let inv = storage
            .create_invoice(NewInvoiceInput {
                invoice_number: Some("INV-SN-1".to_string()),
                customer_id: customer_id.clone(),
                invoice_date: "2026-11-05".to_string(),
                due_date: "2026-12-05".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                memo: "Device shipment".to_string(),
                customer_message: String::new(),
                tax_rate_bps: 0,
                post_immediately: true,
                lines: vec![NewInvoiceLineInput {
                    item_id: Some(item_id.clone()),
                    item_name: "DEV-9 — Infusion Pump".to_string(),
                    description: "Serial SN-LOT42-001".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 95_000,
                    amount_cents: 95_000,
                    income_account_id: None,
                    class_name: None,
                    is_taxable: false,
                }],
            })
            .unwrap();

        let sold = storage
            .assign_serial_to_sale(&registered[0].id, &customer_id, Some(&inv.id), "2026-11-05")
            .unwrap();
        assert_eq!(sold.status, "SOLD");
        assert_eq!(sold.invoice_number.as_deref(), Some("INV-SN-1"));

        // Double sale rejected
        assert!(storage
            .assign_serial_to_sale(&registered[0].id, &customer_id, Some(&inv.id), "2026-11-06")
            .is_err());

        // Filter listing
        let in_stock = storage
            .list_serial_numbers(Some(&item_id), Some("IN_STOCK"))
            .unwrap();
        assert_eq!(in_stock.len(), 2);

        // Lot recall trace finds all 3 serials, affected customer, affected invoice, and warehouse stock
        let trace = storage.run_lot_serial_recall_trace("LOT-2026-42").unwrap();
        assert_eq!(trace.matched_serial_count, 3);
        assert_eq!(trace.sold_count, 1);
        assert_eq!(trace.in_stock_count, 2);
        assert_eq!(trace.affected_customers.len(), 1);
        assert_eq!(trace.affected_customers[0].customer_id, customer_id);
        assert_eq!(trace.affected_invoices.len(), 1);
        assert_eq!(trace.affected_invoices[0].invoice_number, "INV-SN-1");
        assert_eq!(trace.warehouse_stock.len(), 1);
        assert_eq!(trace.warehouse_stock[0].serial_count, 2);
        assert_eq!(trace.warehouse_stock[0].warehouse_qty_on_hand, 3.0);
    }
}
