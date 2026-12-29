use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{
    validate_iso_date, AccountSubtype, LedgerError, LedgerResult, NewJournalEntryInput,
    NewJournalLineInput, NewPurchaseOrderInput, NewPurchaseOrderLineInput,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

fn db_err<E: std::fmt::Display>(err: E) -> LedgerError {
    LedgerError::Storage(err.to_string())
}

const INV_RBAC_DDL: &str = r#"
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

CREATE INDEX IF NOT EXISTS idx_inv_site_stock_item ON inventory_site_stock(item_id);

CREATE TABLE IF NOT EXISTS inventory_site_transfers (
    id TEXT PRIMARY KEY,
    transfer_date TEXT NOT NULL,
    from_warehouse_id TEXT NOT NULL REFERENCES inventory_warehouses(id) ON DELETE RESTRICT,
    to_warehouse_id TEXT NOT NULL REFERENCES inventory_warehouses(id) ON DELETE RESTRICT,
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE RESTRICT,
    qty REAL NOT NULL,
    unit_cost_cents INTEGER NOT NULL DEFAULT 0,
    memo TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_inv_site_transfers_item ON inventory_site_transfers(item_id);
CREATE INDEX IF NOT EXISTS idx_inv_site_transfers_to ON inventory_site_transfers(to_warehouse_id);

CREATE TABLE IF NOT EXISTS inventory_landed_costs (
    id TEXT PRIMARY KEY,
    applied_date TEXT NOT NULL,
    bill_ref TEXT NOT NULL DEFAULT '',
    cost_category TEXT NOT NULL DEFAULT '',
    total_cost_cents INTEGER NOT NULL,
    allocated_items_json TEXT NOT NULL DEFAULT '[]',
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS role_module_permissions (
    role TEXT NOT NULL,
    module TEXT NOT NULL,
    can_view INTEGER NOT NULL DEFAULT 0,
    can_create INTEGER NOT NULL DEFAULT 0,
    can_edit INTEGER NOT NULL DEFAULT 0,
    can_delete INTEGER NOT NULL DEFAULT 0,
    can_approve INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (role, module)
);
"#;

const DEFAULT_ROLES: &[&str] = &[
    "ADMIN",
    "BOOKKEEPER",
    "AR_CLERK",
    "AP_CLERK",
    "CPA_READONLY",
];

const DEFAULT_MODULES: &[&str] = &[
    "DASHBOARD",
    "CUSTOMERS_AR",
    "VENDORS_AP",
    "BANKING",
    "INVENTORY",
    "PAYROLL",
    "JOURNAL",
    "REPORTS",
    "AI_AGENTS",
    "SETTINGS",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarehouseRecord {
    pub id: String,
    pub code: String,
    pub name: String,
    pub address: String,
    pub is_default: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertWarehouseInput {
    pub id: Option<String>,
    pub code: String,
    pub name: String,
    pub address: String,
    pub is_default: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetWarehouseStockInput {
    pub warehouse_id: String,
    pub item_id: String,
    pub bin_location: String,
    pub qty_on_hand: f64,
    pub reorder_point: f64,
    pub unit_cost_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarehouseStockRow {
    pub warehouse_id: String,
    pub warehouse_name: String,
    pub item_id: String,
    pub item_name: String,
    pub sku: String,
    pub bin_location: String,
    pub qty_on_hand: f64,
    pub reorder_point: f64,
    pub unit_cost_cents: i64,
    pub valuation_cents: i64,
    pub below_reorder: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarehouseStockMatrix {
    pub costing_method: String,
    pub total_qty: f64,
    pub total_valuation_cents: i64,
    pub shortage_count: usize,
    pub rows: Vec<WarehouseStockRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarehouseTransferInput {
    pub transfer_date: String,
    pub from_warehouse_id: String,
    pub to_warehouse_id: String,
    pub item_id: String,
    pub qty: f64,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarehouseTransferRecord {
    pub id: String,
    pub transfer_date: String,
    pub from_warehouse_id: String,
    pub to_warehouse_id: String,
    pub item_id: String,
    pub qty: f64,
    pub unit_cost_cents: i64,
    pub memo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandedCostAllocationLine {
    pub item_id: String,
    pub warehouse_id: String,
    pub weight_or_value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandedCostInput {
    pub applied_date: String,
    pub bill_ref: String,
    pub cost_category: String,
    pub total_cost_cents: i64,
    pub inventory_asset_account_id: String,
    pub offset_account_id: String,
    pub allocations: Vec<LandedCostAllocationLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandedCostRecord {
    pub id: String,
    pub applied_date: String,
    pub bill_ref: String,
    pub cost_category: String,
    pub total_cost_cents: i64,
    pub journal_entry_id: String,
    pub allocated_items_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReorderPoLineSummary {
    pub item_id: String,
    pub item_name: String,
    pub warehouse_name: String,
    pub order_qty: f64,
    pub unit_cost_cents: i64,
    pub line_total_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReorderPoGenerationResult {
    pub po_id: String,
    pub po_number: String,
    pub vendor_id: String,
    pub total_cents: i64,
    pub lines: Vec<ReorderPoLineSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleModulePermission {
    pub role: String,
    pub module: String,
    pub can_view: bool,
    pub can_create: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub can_approve: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveRolePermissionInput {
    pub role: String,
    pub module: String,
    pub can_view: bool,
    pub can_create: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub can_approve: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LandedCostAllocatedItem {
    item_id: String,
    warehouse_id: String,
    weight_or_value: f64,
    allocated_cents: i64,
    qty_on_hand: f64,
    previous_unit_cost_cents: i64,
    new_unit_cost_cents: i64,
}

#[derive(Debug, Clone)]
struct CostLayer {
    date: String,
    created_at: String,
    qty: f64,
    unit_cost_cents: i64,
    from_transfer: bool,
}

fn derive_item_sku(item_name: &str) -> String {
    if let Some((prefix, _)) = item_name.split_once(" — ") {
        let sku = prefix.trim();
        if !sku.is_empty() {
            return sku.to_string();
        }
    }
    String::new()
}

fn is_below_reorder(qty_on_hand: f64, reorder_point: f64) -> bool {
    reorder_point > 0.0 && qty_on_hand <= reorder_point + 1e-9
}

fn normalize_costing_method(method: Option<&str>) -> LedgerResult<&'static str> {
    match method.unwrap_or("AVERAGE").trim().to_uppercase().as_str() {
        "" | "AVERAGE" | "AVG" => Ok("AVERAGE"),
        "FIFO" => Ok("FIFO"),
        "LIFO" => Ok("LIFO"),
        other => Err(LedgerError::Validation(format!(
            "Unsupported costing method '{}' (expected FIFO, LIFO, or AVERAGE)",
            other
        ))),
    }
}

fn compute_layer_valuation(
    costing_method: &str,
    qty_on_hand: f64,
    fallback_unit_cost_cents: i64,
    mut layers: Vec<CostLayer>,
    landed_allocated_cents: i64,
) -> (i64, i64) {
    if qty_on_hand <= 0.0 {
        return (fallback_unit_cost_cents, 0);
    }

    let has_external_layers = layers.iter().any(|l| !l.from_transfer);

    // When only perpetual site-stock updates, transfers, and landed costs exist,
    // `inventory_site_stock.unit_cost_cents` already stores the exact moving weighted average.
    if layers.is_empty() || (costing_method == "AVERAGE" && !has_external_layers) {
        let val = (qty_on_hand * fallback_unit_cost_cents as f64).round() as i64;
        return (fallback_unit_cost_cents, val);
    }

    layers.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.created_at.cmp(&b.created_at))
    });

    let total_layer_qty: f64 = layers.iter().map(|l| l.qty).sum();
    if total_layer_qty + 1e-9 < qty_on_hand {
        let base_qty = qty_on_hand - total_layer_qty;
        let base_cost = if !has_external_layers && base_qty > 0.0 {
            let incoming_value: f64 = layers
                .iter()
                .filter(|l| l.from_transfer)
                .map(|l| l.qty * l.unit_cost_cents as f64)
                .sum();
            let pre_landed_value =
                (qty_on_hand * fallback_unit_cost_cents as f64) - landed_allocated_cents as f64;
            let implied = (pre_landed_value - incoming_value) / base_qty;
            if implied.is_finite() && implied > 0.0 {
                implied.round() as i64
            } else {
                fallback_unit_cost_cents
            }
        } else {
            fallback_unit_cost_cents
        };

        // Prepend base stock layer so ending qty is fully covered.
        layers.insert(
            0,
            CostLayer {
                date: "0000-01-01".to_string(),
                created_at: String::new(),
                qty: base_qty,
                unit_cost_cents: base_cost,
                from_transfer: false,
            },
        );
    }

    let base_valuation_cents = match costing_method {
        "FIFO" => {
            // First-In, First-Out: oldest units sold first; ending inventory valued at newest layers.
            let mut remaining = qty_on_hand;
            let mut total = 0.0f64;
            for layer in layers.iter().rev() {
                if remaining <= 1e-9 {
                    break;
                }
                let take = remaining.min(layer.qty);
                total += take * layer.unit_cost_cents as f64;
                remaining -= take;
            }
            total.round() as i64
        }
        "LIFO" => {
            // Last-In, First-Out: newest units sold first; ending inventory valued at oldest layers.
            let mut remaining = qty_on_hand;
            let mut total = 0.0f64;
            for layer in &layers {
                if remaining <= 1e-9 {
                    break;
                }
                let take = remaining.min(layer.qty);
                total += take * layer.unit_cost_cents as f64;
                remaining -= take;
            }
            total.round() as i64
        }
        _ => {
            // Weighted average across all layers.
            let total_qty: f64 = layers.iter().map(|l| l.qty).sum();
            let total_cost: f64 = layers
                .iter()
                .map(|l| l.qty * l.unit_cost_cents as f64)
                .sum();
            if total_qty > 0.0 {
                let avg = total_cost / total_qty;
                (avg * qty_on_hand).round() as i64
            } else {
                (qty_on_hand * fallback_unit_cost_cents as f64).round() as i64
            }
        }
    };

    let valuation_cents = base_valuation_cents.saturating_add(landed_allocated_cents);
    let unit_cost_cents = (valuation_cents as f64 / qty_on_hand).round() as i64;
    (unit_cost_cents, valuation_cents)
}

fn default_permission_for(role: &str, module: &str) -> RoleModulePermission {
    let (can_view, can_create, can_edit, can_delete, can_approve) = match role {
        "ADMIN" => (true, true, true, true, true),
        "BOOKKEEPER" => match module {
            "REPORTS" => (true, true, false, false, false),
            "SETTINGS" => (true, false, false, false, false),
            _ => (true, true, true, false, false),
        },
        "AR_CLERK" => match module {
            "CUSTOMERS_AR" => (true, true, true, false, false),
            "DASHBOARD" | "INVENTORY" | "REPORTS" => (true, false, false, false, false),
            _ => (false, false, false, false, false),
        },
        "AP_CLERK" => match module {
            "VENDORS_AP" => (true, true, true, false, false),
            "DASHBOARD" | "BANKING" | "INVENTORY" | "REPORTS" => (true, false, false, false, false),
            _ => (false, false, false, false, false),
        },
        "CPA_READONLY" => (true, false, false, false, false),
        _ => (false, false, false, false, false),
    };

    RoleModulePermission {
        role: role.to_string(),
        module: module.to_string(),
        can_view,
        can_create,
        can_edit,
        can_delete,
        can_approve,
    }
}

fn allocate_proportionally(total_cents: i64, weights: &[f64]) -> Vec<i64> {
    let sum_weights: f64 = weights.iter().sum();
    let mut exact: Vec<(usize, i64, f64)> = Vec::with_capacity(weights.len());
    let mut allocated_sum = 0i64;

    for (idx, &w) in weights.iter().enumerate() {
        let raw = (total_cents as f64) * (w / sum_weights);
        let floored = raw.floor() as i64;
        let remainder = raw - floored as f64;
        allocated_sum += floored;
        exact.push((idx, floored, remainder));
    }

    let mut diff = total_cents - allocated_sum;
    // Distribute rounding cents via largest-remainder method for exact sum conservation.
    exact.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    for entry in &mut exact {
        if diff <= 0 {
            break;
        }
        entry.1 += 1;
        diff -= 1;
    }

    let mut result = vec![0i64; weights.len()];
    for (idx, amount, _) in exact {
        result[idx] = amount;
    }
    result
}

impl LedgerStorage {
    fn ensure_inv_rbac_tables(&self) -> LedgerResult<()> {
        self.sqlite.execute_batch(INV_RBAC_DDL).map_err(db_err)?;
        Ok(())
    }

    fn ensure_default_permissions_seeded(&self) -> LedgerResult<()> {
        self.ensure_inv_rbac_tables()?;
        let expected = (DEFAULT_ROLES.len() * DEFAULT_MODULES.len()) as i64;
        let existing: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM role_module_permissions", [], |r| {
                r.get(0)
            })
            .map_err(db_err)?;
        if existing >= expected {
            return Ok(());
        }

        let now = Utc::now().to_rfc3339();
        let tx = self.sqlite.unchecked_transaction().map_err(db_err)?;
        for role in DEFAULT_ROLES {
            for module in DEFAULT_MODULES {
                let p = default_permission_for(role, module);
                tx.execute(
                    "INSERT OR IGNORE INTO role_module_permissions (
                        role, module, can_view, can_create, can_edit, can_delete, can_approve, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        p.role,
                        p.module,
                        if p.can_view { 1 } else { 0 },
                        if p.can_create { 1 } else { 0 },
                        if p.can_edit { 1 } else { 0 },
                        if p.can_delete { 1 } else { 0 },
                        if p.can_approve { 1 } else { 0 },
                        now
                    ],
                )
                .map_err(db_err)?;
            }
        }
        tx.commit().map_err(db_err)?;
        Ok(())
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 1. Multi-Warehouse Advanced Inventory
    // ─────────────────────────────────────────────────────────────────────────

    pub fn list_warehouses(&self) -> LedgerResult<Vec<WarehouseRecord>> {
        self.ensure_inv_rbac_tables()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, code, name, address, is_default, active
                 FROM inventory_warehouses
                 ORDER BY is_default DESC, active DESC, code ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], |r| {
                Ok(WarehouseRecord {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    name: r.get(2)?,
                    address: r.get(3)?,
                    is_default: r.get::<_, i64>(4)? != 0,
                    active: r.get::<_, i64>(5)? != 0,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn upsert_warehouse(
        &mut self,
        input: UpsertWarehouseInput,
    ) -> LedgerResult<WarehouseRecord> {
        self.ensure_inv_rbac_tables()?;
        let code = input.code.trim().to_uppercase();
        let name = input.name.trim().to_string();
        let address = input.address.trim().to_string();

        if code.is_empty() {
            return Err(LedgerError::Validation(
                "Warehouse code is required".to_string(),
            ));
        }
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Warehouse name is required".to_string(),
            ));
        }

        let id = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();

        let tx = self.sqlite.transaction().map_err(db_err)?;

        if input.is_default {
            tx.execute(
                "UPDATE inventory_warehouses SET is_default = 0 WHERE id != ?1",
                params![id],
            )
            .map_err(db_err)?;
        }

        let exists: Option<String> = tx
            .query_row(
                "SELECT id FROM inventory_warehouses WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;

        let dup_code: Option<String> = tx
            .query_row(
                "SELECT id FROM inventory_warehouses WHERE code = ?1 AND id != ?2",
                params![code, id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if dup_code.is_some() {
            return Err(LedgerError::Conflict(format!(
                "Warehouse code '{}' already exists",
                code
            )));
        }

        let event_type = if exists.is_some() {
            tx.execute(
                "UPDATE inventory_warehouses
                 SET code = ?2, name = ?3, address = ?4, is_default = ?5, active = ?6
                 WHERE id = ?1",
                params![
                    id,
                    code,
                    name,
                    address,
                    if input.is_default { 1 } else { 0 },
                    if input.active { 1 } else { 0 }
                ],
            )
            .map_err(db_err)?;
            "WAREHOUSE_UPDATED"
        } else {
            tx.execute(
                "INSERT INTO inventory_warehouses (id, code, name, address, is_default, active, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    id,
                    code,
                    name,
                    address,
                    if input.is_default { 1 } else { 0 },
                    if input.active { 1 } else { 0 },
                    now
                ],
            )
            .map_err(db_err)?;
            "WAREHOUSE_CREATED"
        };

        Self::record_audit(
            &tx,
            event_type,
            "WAREHOUSE",
            &id,
            &format!("Saved warehouse {} ({})", name, code),
        )?;

        tx.commit().map_err(db_err)?;

        Ok(WarehouseRecord {
            id,
            code,
            name,
            address,
            is_default: input.is_default,
            active: input.active,
        })
    }

    pub fn set_warehouse_item_stock(
        &mut self,
        input: SetWarehouseStockInput,
    ) -> LedgerResult<WarehouseStockRow> {
        self.ensure_inv_rbac_tables()?;
        let warehouse_id = input.warehouse_id.trim().to_string();
        let item_id = input.item_id.trim().to_string();
        let bin_location = input.bin_location.trim().to_string();

        if !input.qty_on_hand.is_finite() || input.qty_on_hand < 0.0 {
            return Err(LedgerError::Validation(
                "Quantity on hand must be a non-negative finite number".to_string(),
            ));
        }
        if !input.reorder_point.is_finite() || input.reorder_point < 0.0 {
            return Err(LedgerError::Validation(
                "Reorder point must be a non-negative finite number".to_string(),
            ));
        }
        if input.unit_cost_cents < 0 {
            return Err(LedgerError::Validation(
                "Unit cost cannot be negative".to_string(),
            ));
        }

        let warehouse_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM inventory_warehouses WHERE id = ?1",
                params![warehouse_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Warehouse '{}' not found", warehouse_id)))?;

        let item_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM items WHERE id = ?1",
                params![item_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Item '{}' not found", item_id)))?;

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO inventory_site_stock (
                    warehouse_id, item_id, bin_location, qty_on_hand, reorder_point, unit_cost_cents, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(warehouse_id, item_id) DO UPDATE SET
                    bin_location = excluded.bin_location,
                    qty_on_hand = excluded.qty_on_hand,
                    reorder_point = excluded.reorder_point,
                    unit_cost_cents = excluded.unit_cost_cents,
                    updated_at = excluded.updated_at",
                params![
                    warehouse_id,
                    item_id,
                    bin_location,
                    input.qty_on_hand,
                    input.reorder_point,
                    input.unit_cost_cents,
                    now
                ],
            )
            .map_err(db_err)?;

        let sku = derive_item_sku(&item_name);
        let valuation_cents = (input.qty_on_hand * input.unit_cost_cents as f64).round() as i64;
        let below_reorder = is_below_reorder(input.qty_on_hand, input.reorder_point);

        Ok(WarehouseStockRow {
            warehouse_id,
            warehouse_name,
            item_id,
            item_name,
            sku,
            bin_location,
            qty_on_hand: input.qty_on_hand,
            reorder_point: input.reorder_point,
            unit_cost_cents: input.unit_cost_cents,
            valuation_cents,
            below_reorder,
        })
    }

    fn load_landed_cost_totals(&self) -> LedgerResult<HashMap<(String, String), i64>> {
        let mut totals: HashMap<(String, String), i64> = HashMap::new();
        let mut stmt = self
            .sqlite
            .prepare("SELECT allocated_items_json FROM inventory_landed_costs")
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(db_err)?;
        for row in rows {
            let json = row.map_err(db_err)?;
            if let Ok(items) = serde_json::from_str::<Vec<LandedCostAllocatedItem>>(&json) {
                for item in items {
                    *totals
                        .entry((item.warehouse_id, item.item_id))
                        .or_insert(0) += item.allocated_cents;
                }
            }
        }
        Ok(totals)
    }

    fn load_cost_layers_for_site_item(
        &self,
        warehouse_id: &str,
        item_id: &str,
        include_item_level_layers: bool,
    ) -> LedgerResult<Vec<CostLayer>> {
        let mut layers = Vec::new();

        // Incoming site transfers targeted at this specific warehouse.
        let mut transfer_stmt = self
            .sqlite
            .prepare(
                "SELECT transfer_date, created_at, qty, unit_cost_cents
                 FROM inventory_site_transfers
                 WHERE to_warehouse_id = ?1 AND item_id = ?2 AND qty > 0",
            )
            .map_err(db_err)?;
        let transfer_rows = transfer_stmt
            .query_map(params![warehouse_id, item_id], |r| {
                Ok(CostLayer {
                    date: r.get(0)?,
                    created_at: r.get(1)?,
                    qty: r.get(2)?,
                    unit_cost_cents: r.get(3)?,
                    from_transfer: true,
                })
            })
            .map_err(db_err)?;
        for row in transfer_rows {
            layers.push(row.map_err(db_err)?);
        }

        if include_item_level_layers {
            // Item receipt lines (purchase receipts) provide chronological acquisition layers.
            let mut rcpt_stmt = self
                .sqlite
                .prepare(
                    "SELECT ir.receipt_date, ir.created_at, CAST(irl.quantity AS REAL), irl.unit_cost_cents
                     FROM item_receipt_lines irl
                     JOIN item_receipts ir ON ir.id = irl.receipt_id
                     WHERE irl.item_id = ?1 AND irl.quantity > 0",
                )
                .map_err(db_err)?;
            let rcpt_rows = rcpt_stmt
                .query_map(params![item_id], |r| {
                    Ok(CostLayer {
                        date: r.get(0)?,
                        created_at: r.get(1)?,
                        qty: r.get(2)?,
                        unit_cost_cents: r.get(3)?,
                        from_transfer: false,
                    })
                })
                .map_err(db_err)?;
            for row in rcpt_rows {
                layers.push(row.map_err(db_err)?);
            }

            // Positive inventory adjustments also represent incoming cost layers.
            let mut adj_stmt = self
                .sqlite
                .prepare(
                    "SELECT adjustment_date, created_at, CAST(qty_change AS REAL), unit_cost_cents
                     FROM inventory_adjustments
                     WHERE item_id = ?1 AND qty_change > 0",
                )
                .map_err(db_err)?;
            let adj_rows = adj_stmt
                .query_map(params![item_id], |r| {
                    Ok(CostLayer {
                        date: r.get(0)?,
                        created_at: r.get(1)?,
                        qty: r.get(2)?,
                        unit_cost_cents: r.get(3)?,
                        from_transfer: false,
                    })
                })
                .map_err(db_err)?;
            for row in adj_rows {
                layers.push(row.map_err(db_err)?);
            }
        }

        Ok(layers)
    }

    pub fn get_warehouse_stock_matrix(
        &self,
        costing_method: Option<&str>,
    ) -> LedgerResult<WarehouseStockMatrix> {
        self.ensure_inv_rbac_tables()?;
        let method = normalize_costing_method(costing_method)?;
        let landed_totals = self.load_landed_cost_totals()?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT
                    s.warehouse_id,
                    w.name,
                    w.is_default,
                    s.item_id,
                    i.name,
                    s.bin_location,
                    s.qty_on_hand,
                    s.reorder_point,
                    s.unit_cost_cents
                 FROM inventory_site_stock s
                 JOIN inventory_warehouses w ON w.id = s.warehouse_id
                 JOIN items i ON i.id = s.item_id
                 ORDER BY w.is_default DESC, w.name ASC, i.name ASC",
            )
            .map_err(db_err)?;

        let raw_rows: Vec<(String, String, bool, String, String, String, f64, f64, i64)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get::<_, i64>(2)? != 0,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        // Avoid double-applying item-level receipt/adjustment layers across multiple warehouses.
        let mut item_warehouse_counts: HashMap<String, usize> = HashMap::new();
        let mut items_with_default_site: HashSet<String> = HashSet::new();
        for (_, _, is_default, item_id, _, _, _, _, _) in &raw_rows {
            *item_warehouse_counts.entry(item_id.clone()).or_insert(0) += 1;
            if *is_default {
                items_with_default_site.insert(item_id.clone());
            }
        }

        let mut total_qty = 0.0f64;
        let mut total_valuation_cents = 0i64;
        let mut shortage_count = 0usize;
        let mut rows = Vec::with_capacity(raw_rows.len());

        for (
            warehouse_id,
            warehouse_name,
            is_default,
            item_id,
            item_name,
            bin_location,
            qty_on_hand,
            reorder_point,
            stored_unit_cost_cents,
        ) in raw_rows
        {
            let count_for_item = item_warehouse_counts.get(&item_id).copied().unwrap_or(1);
            let include_item_layers = count_for_item == 1
                || is_default
                || !items_with_default_site.contains(&item_id);

            let layers =
                self.load_cost_layers_for_site_item(&warehouse_id, &item_id, include_item_layers)?;
            let landed_cents = landed_totals
                .get(&(warehouse_id.clone(), item_id.clone()))
                .copied()
                .unwrap_or(0);

            let (unit_cost_cents, valuation_cents) = compute_layer_valuation(
                method,
                qty_on_hand,
                stored_unit_cost_cents,
                layers,
                landed_cents,
            );

            let below_reorder = is_below_reorder(qty_on_hand, reorder_point);
            if below_reorder {
                shortage_count += 1;
            }
            total_qty += qty_on_hand;
            total_valuation_cents = total_valuation_cents.saturating_add(valuation_cents);

            rows.push(WarehouseStockRow {
                warehouse_id,
                warehouse_name,
                item_id,
                sku: derive_item_sku(&item_name),
                item_name,
                bin_location,
                qty_on_hand,
                reorder_point,
                unit_cost_cents,
                valuation_cents,
                below_reorder,
            });
        }

        Ok(WarehouseStockMatrix {
            costing_method: method.to_string(),
            total_qty,
            total_valuation_cents,
            shortage_count,
            rows,
        })
    }

    pub fn transfer_inventory_between_warehouses(
        &mut self,
        input: WarehouseTransferInput,
    ) -> LedgerResult<WarehouseTransferRecord> {
        self.ensure_inv_rbac_tables()?;
        validate_iso_date(&input.transfer_date)?;

        let from_id = input.from_warehouse_id.trim().to_string();
        let to_id = input.to_warehouse_id.trim().to_string();
        let item_id = input.item_id.trim().to_string();
        let transfer_date = input.transfer_date.trim().to_string();
        let memo = input.memo.trim().to_string();

        if from_id.is_empty() || to_id.is_empty() {
            return Err(LedgerError::Validation(
                "Source and destination warehouses are required".to_string(),
            ));
        }
        if from_id == to_id {
            return Err(LedgerError::Validation(
                "Source and destination warehouses must be different".to_string(),
            ));
        }
        if !input.qty.is_finite() || input.qty <= 0.0 {
            return Err(LedgerError::Validation(
                "Transfer quantity must be greater than zero".to_string(),
            ));
        }

        let transfer_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let transfer_unit_cost: i64;

        {
            let tx = self.sqlite.transaction().map_err(db_err)?;

            let from_name: String = tx
                .query_row(
                    "SELECT name FROM inventory_warehouses WHERE id = ?1",
                    params![from_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?
                .ok_or_else(|| {
                    LedgerError::NotFound(format!("Source warehouse '{}' not found", from_id))
                })?;

            let to_name: String = tx
                .query_row(
                    "SELECT name FROM inventory_warehouses WHERE id = ?1",
                    params![to_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?
                .ok_or_else(|| {
                    LedgerError::NotFound(format!("Destination warehouse '{}' not found", to_id))
                })?;

            let item_name: String = tx
                .query_row(
                    "SELECT name FROM items WHERE id = ?1",
                    params![item_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?
                .ok_or_else(|| LedgerError::NotFound(format!("Item '{}' not found", item_id)))?;

            let source_stock: Option<(f64, i64)> = tx
                .query_row(
                    "SELECT qty_on_hand, unit_cost_cents
                     FROM inventory_site_stock
                     WHERE warehouse_id = ?1 AND item_id = ?2",
                    params![from_id, item_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(db_err)?;

            let (src_qty, src_cost) = match source_stock {
                Some(row) => row,
                None => {
                    return Err(LedgerError::Validation(format!(
                        "Insufficient stock for '{}' in '{}': available 0, requested {}",
                        item_name, from_name, input.qty
                    )));
                }
            };

            if src_qty + 1e-9 < input.qty {
                return Err(LedgerError::Validation(format!(
                    "Insufficient stock for '{}' in '{}': available {}, requested {}",
                    item_name, from_name, src_qty, input.qty
                )));
            }

            transfer_unit_cost = src_cost;
            let new_src_qty = (src_qty - input.qty).max(0.0);

            tx.execute(
                "UPDATE inventory_site_stock
                 SET qty_on_hand = ?3, updated_at = ?4
                 WHERE warehouse_id = ?1 AND item_id = ?2",
                params![from_id, item_id, new_src_qty, now],
            )
            .map_err(db_err)?;

            let dst_stock: Option<(f64, i64)> = tx
                .query_row(
                    "SELECT qty_on_hand, unit_cost_cents
                     FROM inventory_site_stock
                     WHERE warehouse_id = ?1 AND item_id = ?2",
                    params![to_id, item_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(db_err)?;

            match dst_stock {
                Some((dst_qty, dst_cost)) => {
                    let new_dst_qty = dst_qty + input.qty;
                    let new_dst_cost = if new_dst_qty > 0.0 {
                        (((dst_qty * dst_cost as f64) + (input.qty * src_cost as f64))
                            / new_dst_qty)
                            .round() as i64
                    } else {
                        src_cost
                    };
                    tx.execute(
                        "UPDATE inventory_site_stock
                         SET qty_on_hand = ?3, unit_cost_cents = ?4, updated_at = ?5
                         WHERE warehouse_id = ?1 AND item_id = ?2",
                        params![to_id, item_id, new_dst_qty, new_dst_cost, now],
                    )
                    .map_err(db_err)?;
                }
                None => {
                    tx.execute(
                        "INSERT INTO inventory_site_stock (
                            warehouse_id, item_id, bin_location, qty_on_hand, reorder_point, unit_cost_cents, updated_at
                        ) VALUES (?1, ?2, '', ?3, 0, ?4, ?5)",
                        params![to_id, item_id, input.qty, src_cost, now],
                    )
                    .map_err(db_err)?;
                }
            }

            tx.execute(
                "INSERT INTO inventory_site_transfers (
                    id, transfer_date, from_warehouse_id, to_warehouse_id, item_id, qty, unit_cost_cents, memo, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    transfer_id,
                    transfer_date,
                    from_id,
                    to_id,
                    item_id,
                    input.qty,
                    transfer_unit_cost,
                    memo,
                    now
                ],
            )
            .map_err(db_err)?;

            Self::record_audit(
                &tx,
                "INVENTORY_SITE_TRANSFER",
                "ITEM",
                &item_id,
                &format!(
                    "Transferred {} of '{}' from '{}' to '{}' @ ${:.2}/unit",
                    input.qty,
                    item_name,
                    from_name,
                    to_name,
                    transfer_unit_cost as f64 / 100.0
                ),
            )?;

            tx.commit().map_err(db_err)?;
        }

        Ok(WarehouseTransferRecord {
            id: transfer_id,
            transfer_date,
            from_warehouse_id: from_id,
            to_warehouse_id: to_id,
            item_id,
            qty: input.qty,
            unit_cost_cents: transfer_unit_cost,
            memo,
        })
    }

    pub fn apply_landed_cost(&mut self, input: LandedCostInput) -> LedgerResult<LandedCostRecord> {
        self.ensure_inv_rbac_tables()?;
        validate_iso_date(&input.applied_date)?;

        if input.total_cost_cents <= 0 {
            return Err(LedgerError::Validation(
                "Total landed cost must be greater than zero".to_string(),
            ));
        }
        if input.allocations.is_empty() {
            return Err(LedgerError::Validation(
                "At least one landed cost allocation line is required".to_string(),
            ));
        }

        let inv_acc = input.inventory_asset_account_id.trim().to_string();
        let offset_acc = input.offset_account_id.trim().to_string();
        if inv_acc.is_empty() || offset_acc.is_empty() {
            return Err(LedgerError::Validation(
                "Inventory asset and offset accounts are required".to_string(),
            ));
        }
        if inv_acc == offset_acc {
            return Err(LedgerError::Validation(
                "Inventory asset account and offset account must be different".to_string(),
            ));
        }

        let mut weights = Vec::with_capacity(input.allocations.len());
        let mut stock_snapshots = Vec::with_capacity(input.allocations.len());

        for line in &input.allocations {
            if !line.weight_or_value.is_finite() || line.weight_or_value <= 0.0 {
                return Err(LedgerError::Validation(
                    "Each landed cost allocation weight_or_value must be positive".to_string(),
                ));
            }
            let wh_id = line.warehouse_id.trim();
            let it_id = line.item_id.trim();
            let row: (f64, i64) = self
                .sqlite
                .query_row(
                    "SELECT qty_on_hand, unit_cost_cents
                     FROM inventory_site_stock
                     WHERE warehouse_id = ?1 AND item_id = ?2",
                    params![wh_id, it_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(db_err)?
                .ok_or_else(|| {
                    LedgerError::NotFound(format!(
                        "Stock record not found for item '{}' in warehouse '{}'",
                        it_id, wh_id
                    ))
                })?;

            if row.0 <= 0.0 {
                return Err(LedgerError::Validation(format!(
                    "Cannot allocate landed cost to item '{}' in warehouse '{}' with zero quantity on hand",
                    it_id, wh_id
                )));
            }

            weights.push(line.weight_or_value);
            stock_snapshots.push((wh_id.to_string(), it_id.to_string(), row.0, row.1, line.weight_or_value));
        }

        let allocated_amounts = allocate_proportionally(input.total_cost_cents, &weights);
        let category = if input.cost_category.trim().is_empty() {
            "FREIGHT".to_string()
        } else {
            input.cost_category.trim().to_string()
        };
        let bill_ref = input.bill_ref.trim().to_string();
        let applied_date = input.applied_date.trim().to_string();

        let memo = if bill_ref.is_empty() {
            format!("Landed cost allocation ({})", category)
        } else {
            format!("Landed cost allocation ({}) — Ref {}", category, bill_ref)
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: applied_date.clone(),
            memo: memo.clone(),
            post_immediately: true,
            source_type: Some("LANDED_COST".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: inv_acc,
                    description: format!("Capitalize {} landed cost", category),
                    debit_cents: input.total_cost_cents,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: offset_acc,
                    description: format!("Offset {} landed cost allocation", category),
                    debit_cents: 0,
                    credit_cents: input.total_cost_cents,
                },
            ],
        })?;

        let record_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let mut allocated_items = Vec::with_capacity(stock_snapshots.len());

        // Accumulate updates in case the same (warehouse_id, item_id) appears more than once.
        let mut latest_stock: HashMap<(String, String), (f64, i64)> = HashMap::new();
        for (wh_id, it_id, qty, cost, _) in &stock_snapshots {
            latest_stock.insert((wh_id.clone(), it_id.clone()), (*qty, *cost));
        }

        let allocated_items_json: String;
        {
            let tx = self.sqlite.transaction().map_err(db_err)?;

            for ((wh_id, it_id, _, _, weight_or_value), alloc_cents) in
                stock_snapshots.into_iter().zip(allocated_amounts.into_iter())
            {
                let key = (wh_id.clone(), it_id.clone());
                let (qty, prev_cost) = latest_stock[&key];
                let new_cost = (((qty * prev_cost as f64) + alloc_cents as f64) / qty).round() as i64;
                latest_stock.insert(key, (qty, new_cost));

                tx.execute(
                    "UPDATE inventory_site_stock
                     SET unit_cost_cents = ?3, updated_at = ?4
                     WHERE warehouse_id = ?1 AND item_id = ?2",
                    params![wh_id, it_id, new_cost, now],
                )
                .map_err(db_err)?;

                allocated_items.push(LandedCostAllocatedItem {
                    item_id: it_id,
                    warehouse_id: wh_id,
                    weight_or_value,
                    allocated_cents: alloc_cents,
                    qty_on_hand: qty,
                    previous_unit_cost_cents: prev_cost,
                    new_unit_cost_cents: new_cost,
                });
            }

            allocated_items_json = serde_json::to_string(&allocated_items).map_err(db_err)?;

            tx.execute(
                "INSERT INTO inventory_landed_costs (
                    id, applied_date, bill_ref, cost_category, total_cost_cents,
                    allocated_items_json, journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    record_id,
                    applied_date,
                    bill_ref,
                    category,
                    input.total_cost_cents,
                    allocated_items_json,
                    je.id,
                    now
                ],
            )
            .map_err(db_err)?;

            Self::record_audit(
                &tx,
                "LANDED_COST_APPLIED",
                "LANDED_COST",
                &record_id,
                &format!(
                    "Applied ${:.2} landed cost ({}) across {} lines (JE {})",
                    input.total_cost_cents as f64 / 100.0,
                    category,
                    allocated_items.len(),
                    je.entry_number
                ),
            )?;

            tx.commit().map_err(db_err)?;
        }

        Ok(LandedCostRecord {
            id: record_id,
            applied_date,
            bill_ref,
            cost_category: category,
            total_cost_cents: input.total_cost_cents,
            journal_entry_id: je.id,
            allocated_items_json,
        })
    }

    pub fn generate_reorder_purchase_orders(
        &mut self,
        vendor_id: &str,
        po_date: &str,
    ) -> LedgerResult<ReorderPoGenerationResult> {
        self.ensure_inv_rbac_tables()?;
        validate_iso_date(po_date)?;
        let vid = vendor_id.trim();

        let _vendor_name: String = self
            .sqlite
            .query_row(
                "SELECT name FROM vendors WHERE id = ?1",
                params![vid],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| LedgerError::NotFound(format!("Vendor '{}' not found", vid)))?;

        let matrix = self.get_warehouse_stock_matrix(None)?;
        let shortages: Vec<WarehouseStockRow> = matrix
            .rows
            .into_iter()
            .filter(|r| r.below_reorder)
            .collect();

        if shortages.is_empty() {
            return Err(LedgerError::Validation(
                "No inventory items are currently below their reorder point".to_string(),
            ));
        }

        let default_inv_acc = self.resolve_or_create_system_account(
            "1300",
            "Inventory Asset",
            AccountSubtype::OtherCurrentAsset,
        )?;

        let mut po_lines = Vec::with_capacity(shortages.len());
        let mut summaries = Vec::with_capacity(shortages.len());

        for row in shortages {
            let item_meta: (i64, Option<String>, Option<String>) = self
                .sqlite
                .query_row(
                    "SELECT purchase_cost_cents, asset_account_id, expense_account_id
                     FROM items WHERE id = ?1",
                    params![row.item_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .map_err(db_err)?;

            let target_qty = (row.reorder_point * 2.0).ceil();
            let order_qty = (target_qty - row.qty_on_hand).ceil().max(1.0);
            let po_qty_int = order_qty.round() as i64;
            let unit_cost_cents = if row.unit_cost_cents > 0 {
                row.unit_cost_cents
            } else {
                item_meta.0
            };
            if unit_cost_cents <= 0 {
                return Err(LedgerError::Validation(format!(
                    "Item '{}' has no unit cost configured for auto-reorder PO",
                    row.item_name
                )));
            }
            let line_total_cents = po_qty_int.checked_mul(unit_cost_cents).ok_or_else(|| {
                LedgerError::Validation("Purchase order line total overflow".to_string())
            })?;

            let account_id = item_meta
                .1
                .filter(|s| !s.trim().is_empty())
                .or_else(|| item_meta.2.filter(|s| !s.trim().is_empty()))
                .unwrap_or_else(|| default_inv_acc.clone());

            let description = if row.bin_location.is_empty() {
                format!(
                    "Auto-reorder for {} (on hand: {}, reorder pt: {})",
                    row.warehouse_name, row.qty_on_hand, row.reorder_point
                )
            } else {
                format!(
                    "Auto-reorder for {} / Bin {} (on hand: {}, reorder pt: {})",
                    row.warehouse_name, row.bin_location, row.qty_on_hand, row.reorder_point
                )
            };

            po_lines.push(NewPurchaseOrderLineInput {
                expense_account_id: account_id,
                item_id: Some(row.item_id.clone()),
                item_name: Some(row.item_name.clone()),
                description,
                quantity: po_qty_int,
                unit_cost_cents,
                amount_cents: line_total_cents,
                customer_job_id: None,
                class_name: None,
            });

            summaries.push(ReorderPoLineSummary {
                item_id: row.item_id,
                item_name: row.item_name,
                warehouse_name: row.warehouse_name,
                order_qty,
                unit_cost_cents,
                line_total_cents,
            });
        }

        let po = self.create_purchase_order(NewPurchaseOrderInput {
            po_number: None,
            vendor_id: vid.to_string(),
            po_date: po_date.trim().to_string(),
            expected_date: po_date.trim().to_string(),
            memo: format!(
                "Auto-generated reorder PO for {} below-reorder warehouse line(s)",
                summaries.len()
            ),
            lines: po_lines,
        })?;

        Ok(ReorderPoGenerationResult {
            po_id: po.id,
            po_number: po.po_number,
            vendor_id: po.vendor_id,
            total_cents: po.total_cents,
            lines: summaries,
        })
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 2. Granular Module RBAC
    // ─────────────────────────────────────────────────────────────────────────

    pub fn list_role_permissions(&self) -> LedgerResult<Vec<RoleModulePermission>> {
        self.ensure_default_permissions_seeded()?;
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT role, module, can_view, can_create, can_edit, can_delete, can_approve
                 FROM role_module_permissions
                 ORDER BY role ASC, module ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], |r| {
                Ok(RoleModulePermission {
                    role: r.get(0)?,
                    module: r.get(1)?,
                    can_view: r.get::<_, i64>(2)? != 0,
                    can_create: r.get::<_, i64>(3)? != 0,
                    can_edit: r.get::<_, i64>(4)? != 0,
                    can_delete: r.get::<_, i64>(5)? != 0,
                    can_approve: r.get::<_, i64>(6)? != 0,
                })
            })
            .map_err(db_err)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn save_role_permission(
        &mut self,
        input: SaveRolePermissionInput,
    ) -> LedgerResult<RoleModulePermission> {
        self.ensure_default_permissions_seeded()?;
        let role = input.role.trim().to_uppercase();
        let module = input.module.trim().to_uppercase();

        if role.is_empty() {
            return Err(LedgerError::Validation("Role is required".to_string()));
        }
        if module.is_empty() {
            return Err(LedgerError::Validation("Module is required".to_string()));
        }

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO role_module_permissions (
                    role, module, can_view, can_create, can_edit, can_delete, can_approve, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(role, module) DO UPDATE SET
                    can_view = excluded.can_view,
                    can_create = excluded.can_create,
                    can_edit = excluded.can_edit,
                    can_delete = excluded.can_delete,
                    can_approve = excluded.can_approve,
                    updated_at = excluded.updated_at",
                params![
                    role,
                    module,
                    if input.can_view { 1 } else { 0 },
                    if input.can_create { 1 } else { 0 },
                    if input.can_edit { 1 } else { 0 },
                    if input.can_delete { 1 } else { 0 },
                    if input.can_approve { 1 } else { 0 },
                    now
                ],
            )
            .map_err(db_err)?;

        Self::record_audit(
            &self.sqlite,
            "ROLE_PERMISSION_SAVED",
            "RBAC",
            &format!("{}:{}", role, module),
            &format!(
                "Updated permissions for {} / {} (V:{} C:{} E:{} D:{} A:{})",
                role,
                module,
                input.can_view,
                input.can_create,
                input.can_edit,
                input.can_delete,
                input.can_approve
            ),
        )?;

        Ok(RoleModulePermission {
            role,
            module,
            can_view: input.can_view,
            can_create: input.can_create,
            can_edit: input.can_edit,
            can_delete: input.can_delete,
            can_approve: input.can_approve,
        })
    }

    pub fn check_role_permission(
        &self,
        role: &str,
        module: &str,
        action: &str,
    ) -> LedgerResult<bool> {
        self.ensure_default_permissions_seeded()?;
        let norm_role = role.trim().to_uppercase();
        let norm_module = module.trim().to_uppercase();
        let column = match action.trim().to_uppercase().as_str() {
            "VIEW" => "can_view",
            "CREATE" => "can_create",
            "EDIT" => "can_edit",
            "DELETE" => "can_delete",
            "APPROVE" => "can_approve",
            other => {
                return Err(LedgerError::Validation(format!(
                    "Invalid RBAC action '{}' (expected VIEW, CREATE, EDIT, DELETE, or APPROVE)",
                    other
                )));
            }
        };

        let sql = format!(
            "SELECT {} FROM role_module_permissions WHERE role = ?1 AND module = ?2",
            column
        );
        let allowed: Option<i64> = self
            .sqlite
            .query_row(&sql, params![norm_role, norm_module], |r| r.get(0))
            .optional()
            .map_err(db_err)?;

        Ok(allowed.unwrap_or(0) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{ChartTemplate, NewCatalogItemInput, NewVendorInput};

    fn setup_storage() -> LedgerStorage {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "InvRbac Test Co".to_string(),
                legal_name: "InvRbac Test Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();
        storage
    }

    fn create_test_item(storage: &mut LedgerStorage, name: &str, cost_cents: i64) -> String {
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
                description: "Test inventory item".to_string(),
                sales_price_cents: cost_cents * 2,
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

    fn create_test_vendor(storage: &mut LedgerStorage, name: &str) -> String {
        storage
            .create_vendor(NewVendorInput {
                name: name.to_string(),
                company_name: name.to_string(),
                email: "orders@vendor.test".to_string(),
                phone: "555-0100".to_string(),
                address: "100 Supply Way".to_string(),
                terms: "Net 30".to_string(),
                tax_id: "12-3456789".to_string(),
                is_1099_eligible: false,
            })
            .unwrap()
            .id
    }

    fn insert_item_receipt_layer(
        storage: &mut LedgerStorage,
        vendor_id: &str,
        item_id: &str,
        receipt_date: &str,
        qty: i64,
        unit_cost_cents: i64,
    ) {
        let inv_acc = storage
            .resolve_or_create_system_account(
                "1300",
                "Inventory Asset",
                AccountSubtype::OtherCurrentAsset,
            )
            .unwrap();
        let ap_acc = storage
            .resolve_or_create_system_account(
                "2000",
                "Accounts Payable",
                AccountSubtype::AccountsPayable,
            )
            .unwrap();
        let amt = qty * unit_cost_cents;
        let je = storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: receipt_date.to_string(),
                memo: "Test receipt layer".to_string(),
                post_immediately: true,
                source_type: Some("ITEM_RECEIPT".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: inv_acc.clone(),
                        description: "Inventory received".to_string(),
                        debit_cents: amt,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: ap_acc,
                        description: "AP accrual".to_string(),
                        debit_cents: 0,
                        credit_cents: amt,
                    },
                ],
            })
            .unwrap();

        let rcpt_id = Uuid::new_v4().to_string();
        let rcpt_num = format!("IR-{}", &rcpt_id[..8]);
        let now = format!("{}T12:00:00Z", receipt_date);
        storage
            .sqlite
            .execute(
                "INSERT INTO item_receipts (
                    id, receipt_number, vendor_id, vendor_name, po_id, receipt_date,
                    ref_no, memo, status, total_cents, converted_bill_id, journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, 'Supplier', NULL, ?4, '', '', 'OPEN', ?5, NULL, ?6, ?7)",
                params![rcpt_id, rcpt_num, vendor_id, receipt_date, amt, je.id, now],
            )
            .unwrap();
        storage
            .sqlite
            .execute(
                "INSERT INTO item_receipt_lines (
                    id, receipt_id, line_number, po_line_id, item_id, item_name,
                    expense_account_id, description, quantity, unit_cost_cents, amount_cents
                ) VALUES (?1, ?2, 1, NULL, ?3, 'Item', ?4, 'Layer', ?5, ?6, ?7)",
                params![
                    Uuid::new_v4().to_string(),
                    rcpt_id,
                    item_id,
                    inv_acc,
                    qty,
                    unit_cost_cents,
                    amt
                ],
            )
            .unwrap();
    }

    #[test]
    fn test_warehouses_and_stock_matrix_costing_methods() {
        let mut storage = setup_storage();
        let wh_main = storage
            .upsert_warehouse(UpsertWarehouseInput {
                id: None,
                code: "main".to_string(),
                name: "Main Distribution Center".to_string(),
                address: "100 Harbor Blvd".to_string(),
                is_default: true,
                active: true,
            })
            .unwrap();
        assert_eq!(wh_main.code, "MAIN");
        assert!(wh_main.is_default);

        let wh_west = storage
            .upsert_warehouse(UpsertWarehouseInput {
                id: None,
                code: "WEST".to_string(),
                name: "West Coast Hub".to_string(),
                address: "200 Pacific Ave".to_string(),
                is_default: true, // switches default away from MAIN
                active: true,
            })
            .unwrap();
        let warehouses = storage.list_warehouses().unwrap();
        assert_eq!(warehouses.len(), 2);
        assert_eq!(warehouses[0].id, wh_west.id);
        assert!(warehouses[0].is_default);
        assert!(!warehouses[1].is_default);

        let vendor_id = create_test_vendor(&mut storage, "Layer Supply Co");
        let item_id = create_test_item(&mut storage, "SKU-100 — Widget Pro", 1_500);

        // Create two chronological receipt layers: 10 @ $10, then 10 @ $20.
        insert_item_receipt_layer(&mut storage, &vendor_id, &item_id, "2026-10-01", 10, 1_000);
        insert_item_receipt_layer(&mut storage, &vendor_id, &item_id, "2026-10-15", 10, 2_000);

        let row = storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh_west.id.clone(),
                item_id: item_id.clone(),
                bin_location: "A-01-B".to_string(),
                qty_on_hand: 10.0,
                reorder_point: 12.0,
                unit_cost_cents: 1_500,
            })
            .unwrap();
        assert_eq!(row.sku, "SKU-100");
        assert!(row.below_reorder);

        // FIFO ending inventory = newest 10 units @ $20 = $200.
        let fifo = storage.get_warehouse_stock_matrix(Some("FIFO")).unwrap();
        assert_eq!(fifo.costing_method, "FIFO");
        assert_eq!(fifo.total_valuation_cents, 20_000);
        assert_eq!(fifo.rows[0].unit_cost_cents, 2_000);
        assert_eq!(fifo.shortage_count, 1);

        // LIFO ending inventory = oldest 10 units @ $10 = $100.
        let lifo = storage.get_warehouse_stock_matrix(Some("LIFO")).unwrap();
        assert_eq!(lifo.costing_method, "LIFO");
        assert_eq!(lifo.total_valuation_cents, 10_000);
        assert_eq!(lifo.rows[0].unit_cost_cents, 1_000);

        // AVERAGE ending inventory = weighted avg ($15) * 10 = $150.
        let avg = storage.get_warehouse_stock_matrix(Some("AVERAGE")).unwrap();
        assert_eq!(avg.costing_method, "AVERAGE");
        assert_eq!(avg.total_valuation_cents, 15_000);
        assert_eq!(avg.rows[0].unit_cost_cents, 1_500);

        // Invalid costing method rejected.
        assert!(storage.get_warehouse_stock_matrix(Some("BOGUS")).is_err());
    }

    #[test]
    fn test_inter_warehouse_transfer_and_insufficient_stock() {
        let mut storage = setup_storage();
        let wh_a = storage
            .upsert_warehouse(UpsertWarehouseInput {
                id: None,
                code: "WH-A".to_string(),
                name: "Alpha Site".to_string(),
                address: "1 Alpha Way".to_string(),
                is_default: true,
                active: true,
            })
            .unwrap();
        let wh_b = storage
            .upsert_warehouse(UpsertWarehouseInput {
                id: None,
                code: "WH-B".to_string(),
                name: "Beta Site".to_string(),
                address: "2 Beta Way".to_string(),
                is_default: false,
                active: true,
            })
            .unwrap();
        let item_id = create_test_item(&mut storage, "Sensor Module", 1_000);

        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh_a.id.clone(),
                item_id: item_id.clone(),
                bin_location: "A1".to_string(),
                qty_on_hand: 10.0,
                reorder_point: 3.0,
                unit_cost_cents: 1_000,
            })
            .unwrap();
        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh_b.id.clone(),
                item_id: item_id.clone(),
                bin_location: "B2".to_string(),
                qty_on_hand: 4.0,
                reorder_point: 2.0,
                unit_cost_cents: 2_000,
            })
            .unwrap();

        // Transfer exceeding available stock must fail without mutating balances.
        let err = storage
            .transfer_inventory_between_warehouses(WarehouseTransferInput {
                transfer_date: "2026-11-05".to_string(),
                from_warehouse_id: wh_a.id.clone(),
                to_warehouse_id: wh_b.id.clone(),
                item_id: item_id.clone(),
                qty: 25.0,
                memo: "Should fail".to_string(),
            })
            .unwrap_err();
        assert!(err.to_string().contains("Insufficient stock"));

        // Valid transfer of 4 units @ $10 from A to B (which has 4 @ $20 -> 8 @ $15 weighted avg).
        let xfer = storage
            .transfer_inventory_between_warehouses(WarehouseTransferInput {
                transfer_date: "2026-11-05".to_string(),
                from_warehouse_id: wh_a.id.clone(),
                to_warehouse_id: wh_b.id.clone(),
                item_id: item_id.clone(),
                qty: 4.0,
                memo: "Rebalance west".to_string(),
            })
            .unwrap();
        assert_eq!(xfer.unit_cost_cents, 1_000);
        assert_eq!(xfer.qty, 4.0);

        let matrix = storage.get_warehouse_stock_matrix(None).unwrap();
        let row_a = matrix
            .rows
            .iter()
            .find(|r| r.warehouse_id == wh_a.id)
            .unwrap();
        let row_b = matrix
            .rows
            .iter()
            .find(|r| r.warehouse_id == wh_b.id)
            .unwrap();
        assert_eq!(row_a.qty_on_hand, 6.0);
        assert_eq!(row_b.qty_on_hand, 8.0);
        assert_eq!(row_b.unit_cost_cents, 1_500);
    }

    #[test]
    fn test_landed_cost_allocation_and_balanced_je() {
        let mut storage = setup_storage();
        let wh = storage
            .upsert_warehouse(UpsertWarehouseInput {
                id: None,
                code: "PORT".to_string(),
                name: "Port Receiving".to_string(),
                address: "1 Dock Rd".to_string(),
                is_default: true,
                active: true,
            })
            .unwrap();
        let item1 = create_test_item(&mut storage, "Heavy Pump", 5_000);
        let item2 = create_test_item(&mut storage, "Light Valve", 2_000);

        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh.id.clone(),
                item_id: item1.clone(),
                bin_location: "D-1".to_string(),
                qty_on_hand: 10.0,
                reorder_point: 2.0,
                unit_cost_cents: 5_000,
            })
            .unwrap();
        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh.id.clone(),
                item_id: item2.clone(),
                bin_location: "D-2".to_string(),
                qty_on_hand: 10.0,
                reorder_point: 2.0,
                unit_cost_cents: 2_000,
            })
            .unwrap();

        let inv_acc = storage
            .resolve_or_create_system_account(
                "1300",
                "Inventory Asset",
                AccountSubtype::OtherCurrentAsset,
            )
            .unwrap();
        let ap_acc = storage
            .resolve_or_create_system_account(
                "2000",
                "Accounts Payable",
                AccountSubtype::AccountsPayable,
            )
            .unwrap();

        // Allocate $10.00 (1000 cents) freight with 3:1 weights -> 750 and 250 cents.
        let lc = storage
            .apply_landed_cost(LandedCostInput {
                applied_date: "2026-11-10".to_string(),
                bill_ref: "FRT-8801".to_string(),
                cost_category: "FREIGHT".to_string(),
                total_cost_cents: 1_000,
                inventory_asset_account_id: inv_acc,
                offset_account_id: ap_acc,
                allocations: vec![
                    LandedCostAllocationLine {
                        item_id: item1.clone(),
                        warehouse_id: wh.id.clone(),
                        weight_or_value: 3.0,
                    },
                    LandedCostAllocationLine {
                        item_id: item2.clone(),
                        warehouse_id: wh.id.clone(),
                        weight_or_value: 1.0,
                    },
                ],
            })
            .unwrap();

        assert_eq!(lc.total_cost_cents, 1_000);
        let parsed: Vec<LandedCostAllocatedItem> =
            serde_json::from_str(&lc.allocated_items_json).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed.iter().map(|i| i.allocated_cents).sum::<i64>(),
            1_000
        );

        // Verify balanced JE exists in ledger.
        let (debits, credits): (i64, i64) = storage
            .sqlite
            .query_row(
                "SELECT SUM(debit_cents), SUM(credit_cents)
                 FROM journal_lines WHERE journal_entry_id = ?1",
                params![lc.journal_entry_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(debits, 1_000);
        assert_eq!(credits, 1_000);

        // Verify site unit costs increased proportionally (+75c/unit and +25c/unit).
        let matrix = storage.get_warehouse_stock_matrix(None).unwrap();
        let r1 = matrix.rows.iter().find(|r| r.item_id == item1).unwrap();
        let r2 = matrix.rows.iter().find(|r| r.item_id == item2).unwrap();
        assert_eq!(r1.unit_cost_cents, 5_075);
        assert_eq!(r2.unit_cost_cents, 2_025);
    }

    #[test]
    fn test_generate_reorder_purchase_orders() {
        let mut storage = setup_storage();
        let vendor_id = create_test_vendor(&mut storage, "Acme Parts Corp");
        let wh = storage
            .upsert_warehouse(UpsertWarehouseInput {
                id: None,
                code: "HUB".to_string(),
                name: "Central Hub".to_string(),
                address: "10 Hub St".to_string(),
                is_default: true,
                active: true,
            })
            .unwrap();

        let item_low = create_test_item(&mut storage, "Low Stock Relay", 1_200);
        let item_ok = create_test_item(&mut storage, "Healthy Cable", 500);

        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh.id.clone(),
                item_id: item_low.clone(),
                bin_location: "R-1".to_string(),
                qty_on_hand: 3.0,
                reorder_point: 10.0, // target 20 -> order 17
                unit_cost_cents: 1_200,
            })
            .unwrap();
        storage
            .set_warehouse_item_stock(SetWarehouseStockInput {
                warehouse_id: wh.id.clone(),
                item_id: item_ok,
                bin_location: "C-1".to_string(),
                qty_on_hand: 50.0,
                reorder_point: 10.0,
                unit_cost_cents: 500,
            })
            .unwrap();

        let res = storage
            .generate_reorder_purchase_orders(&vendor_id, "2026-11-12")
            .unwrap();
        assert_eq!(res.vendor_id, vendor_id);
        assert_eq!(res.lines.len(), 1);
        assert_eq!(res.lines[0].item_id, item_low);
        assert_eq!(res.lines[0].order_qty, 17.0);
        assert_eq!(res.total_cents, 17 * 1_200);

        // Verify real Purchase Order was written to purchase_orders and purchase_order_lines.
        let po_count: i64 = storage
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM purchase_orders WHERE id = ?1",
                params![res.po_id],
                |r| r.get(0),
            )
            .unwrap();
        let line_count: i64 = storage
            .sqlite
            .query_row(
                "SELECT COUNT(*) FROM purchase_order_lines WHERE po_id = ?1",
                params![res.po_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(po_count, 1);
        assert_eq!(line_count, 1);
    }

    #[test]
    fn test_rbac_seeded_defaults_override_and_checks() {
        let mut storage = setup_storage();

        let perms = storage.list_role_permissions().unwrap();
        assert_eq!(perms.len(), DEFAULT_ROLES.len() * DEFAULT_MODULES.len());

        // Seeded defaults
        assert!(storage
            .check_role_permission("ADMIN", "SETTINGS", "APPROVE")
            .unwrap());
        assert!(storage
            .check_role_permission("BOOKKEEPER", "JOURNAL", "CREATE")
            .unwrap());
        assert!(!storage
            .check_role_permission("BOOKKEEPER", "JOURNAL", "DELETE")
            .unwrap());
        assert!(storage
            .check_role_permission("AR_CLERK", "CUSTOMERS_AR", "CREATE")
            .unwrap());
        assert!(!storage
            .check_role_permission("AR_CLERK", "VENDORS_AP", "VIEW")
            .unwrap());
        assert!(storage
            .check_role_permission("AP_CLERK", "VENDORS_AP", "EDIT")
            .unwrap());
        assert!(!storage
            .check_role_permission("AP_CLERK", "PAYROLL", "VIEW")
            .unwrap());
        assert!(storage
            .check_role_permission("CPA_READONLY", "REPORTS", "VIEW")
            .unwrap());
        assert!(!storage
            .check_role_permission("CPA_READONLY", "REPORTS", "EDIT")
            .unwrap());

        // Custom override persists across list_role_permissions calls.
        let saved = storage
            .save_role_permission(SaveRolePermissionInput {
                role: "ar_clerk".to_string(),
                module: "vendors_ap".to_string(),
                can_view: true,
                can_create: false,
                can_edit: false,
                can_delete: false,
                can_approve: false,
            })
            .unwrap();
        assert_eq!(saved.role, "AR_CLERK");
        assert_eq!(saved.module, "VENDORS_AP");
        assert!(storage
            .check_role_permission("AR_CLERK", "VENDORS_AP", "VIEW")
            .unwrap());
        assert!(!storage
            .check_role_permission("AR_CLERK", "VENDORS_AP", "CREATE")
            .unwrap());

        // Invalid action rejected; unknown role denied.
        assert!(storage
            .check_role_permission("ADMIN", "REPORTS", "NUKE")
            .is_err());
        assert!(!storage
            .check_role_permission("UNKNOWN_ROLE", "REPORTS", "VIEW")
            .unwrap());
    }
}
