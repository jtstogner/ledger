use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{AccountingClass, CatalogItem, Customer, LedgerError, LedgerResult, Vendor};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

impl LedgerStorage {
    pub fn list_customers(&self) -> LedgerResult<Vec<Customer>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, company_name, parent_id, email, phone, billing_address,
                        terms, credit_limit_cents, is_active, created_at
                 FROM customers
                 ORDER BY name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(Customer {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    company_name: row.get(2)?,
                    parent_id: row.get(3)?,
                    email: row.get(4)?,
                    phone: row.get(5)?,
                    billing_address: row.get(6)?,
                    terms: row.get(7)?,
                    credit_limit_cents: row.get(8)?,
                    is_active: row.get::<_, i64>(9)? != 0,
                    created_at: row.get(10)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_customer(
        &mut self,
        name: &str,
        company_name: &str,
        email: &str,
        phone: &str,
        billing_address: &str,
        terms: &str,
        credit_limit_cents: i64,
    ) -> LedgerResult<Customer> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(LedgerError::Validation(
                "Customer name cannot be empty".to_string(),
            ));
        }

        let existing_id: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM customers WHERE name = ?1",
                params![trimmed],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();
        let norm_terms = if terms.trim().is_empty() {
            "Net 30"
        } else {
            terms.trim()
        };

        self.sqlite
            .execute(
                "INSERT INTO customers (
                    id, name, company_name, parent_id, email, phone, billing_address,
                    terms, credit_limit_cents, is_active, created_at
                ) VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6, ?7, ?8, 1, ?9)
                ON CONFLICT(name) DO UPDATE SET
                    company_name = excluded.company_name,
                    email = excluded.email,
                    phone = excluded.phone,
                    billing_address = excluded.billing_address,
                    terms = excluded.terms,
                    credit_limit_cents = excluded.credit_limit_cents",
                params![
                    id,
                    trimmed,
                    company_name.trim(),
                    email.trim(),
                    phone.trim(),
                    billing_address.trim(),
                    norm_terms,
                    credit_limit_cents,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_customers()?
            .into_iter()
            .find(|c| c.name == trimmed)
            .ok_or_else(|| LedgerError::NotFound("Customer missing after upsert".to_string()))
    }

    pub fn list_vendors(&self) -> LedgerResult<Vec<Vendor>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, company_name, email, phone, address, terms, tax_id,
                        is_1099_eligible, default_expense_account_id, is_active, created_at
                 FROM vendors
                 ORDER BY name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(Vendor {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    company_name: row.get(2)?,
                    email: row.get(3)?,
                    phone: row.get(4)?,
                    address: row.get(5)?,
                    terms: row.get(6)?,
                    tax_id: row.get(7)?,
                    is_1099_eligible: row.get::<_, i64>(8)? != 0,
                    default_expense_account_id: row.get(9)?,
                    is_active: row.get::<_, i64>(10)? != 0,
                    created_at: row.get(11)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_vendor(
        &mut self,
        name: &str,
        company_name: &str,
        email: &str,
        phone: &str,
        address: &str,
        terms: &str,
        tax_id: &str,
        is_1099_eligible: bool,
    ) -> LedgerResult<Vendor> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(LedgerError::Validation(
                "Vendor name cannot be empty".to_string(),
            ));
        }

        let existing_id: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM vendors WHERE name = ?1",
                params![trimmed],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();
        let norm_terms = if terms.trim().is_empty() {
            "Net 30"
        } else {
            terms.trim()
        };

        self.sqlite
            .execute(
                "INSERT INTO vendors (
                    id, name, company_name, email, phone, address, terms, tax_id,
                    is_1099_eligible, default_expense_account_id, is_active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, 1, ?10)
                ON CONFLICT(name) DO UPDATE SET
                    company_name = excluded.company_name,
                    email = excluded.email,
                    phone = excluded.phone,
                    address = excluded.address,
                    terms = excluded.terms,
                    tax_id = excluded.tax_id,
                    is_1099_eligible = excluded.is_1099_eligible",
                params![
                    id,
                    trimmed,
                    company_name.trim(),
                    email.trim(),
                    phone.trim(),
                    address.trim(),
                    norm_terms,
                    tax_id.trim(),
                    if is_1099_eligible { 1 } else { 0 },
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_vendors()?
            .into_iter()
            .find(|v| v.name == trimmed)
            .ok_or_else(|| LedgerError::NotFound("Vendor missing after upsert".to_string()))
    }

    pub fn list_items(&self) -> LedgerResult<Vec<CatalogItem>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT i.id, i.name, i.item_type, i.description, i.sales_price_cents, i.purchase_cost_cents,
                        i.income_account_id, i.expense_account_id, i.asset_account_id, i.is_taxable, i.is_active, i.created_at,
                        COALESCE(s.quantity_on_hand, 0), COALESCE(s.reorder_point, 5), COALESCE(s.average_cost_cents, i.purchase_cost_cents)
                 FROM items i
                 LEFT JOIN inventory_item_stock s ON s.item_id = i.id
                 ORDER BY i.name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(CatalogItem {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    item_type: row.get(2)?,
                    description: row.get(3)?,
                    sales_price_cents: row.get(4)?,
                    purchase_cost_cents: row.get(5)?,
                    income_account_id: row.get(6)?,
                    expense_account_id: row.get(7)?,
                    asset_account_id: row.get(8)?,
                    is_taxable: row.get::<_, i64>(9)? != 0,
                    is_active: row.get::<_, i64>(10)? != 0,
                    created_at: row.get(11)?,
                    quantity_on_hand: row.get(12)?,
                    reorder_point: row.get(13)?,
                    average_cost_cents: row.get(14)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_item(
        &mut self,
        name: &str,
        item_type: &str,
        description: &str,
        sales_price_cents: i64,
        purchase_cost_cents: i64,
    ) -> LedgerResult<CatalogItem> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(LedgerError::Validation(
                "Item name cannot be empty".to_string(),
            ));
        }

        let existing_id: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM items WHERE name = ?1",
                params![trimmed],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO items (
                    id, name, item_type, description, sales_price_cents, purchase_cost_cents,
                    income_account_id, expense_account_id, asset_account_id, is_taxable, is_active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL, NULL, 0, 1, ?7)
                ON CONFLICT(name) DO UPDATE SET
                    item_type = excluded.item_type,
                    description = excluded.description,
                    sales_price_cents = excluded.sales_price_cents,
                    purchase_cost_cents = excluded.purchase_cost_cents",
                params![
                    id,
                    trimmed,
                    item_type.trim(),
                    description.trim(),
                    sales_price_cents,
                    purchase_cost_cents,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_items()?
            .into_iter()
            .find(|i| i.name == trimmed)
            .ok_or_else(|| LedgerError::NotFound("Item missing after upsert".to_string()))
    }

    pub fn list_classes(&self) -> LedgerResult<Vec<AccountingClass>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, parent_id, is_active, created_at
                 FROM classes
                 ORDER BY name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(AccountingClass {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    parent_id: row.get(2)?,
                    is_active: row.get::<_, i64>(3)? != 0,
                    created_at: row.get(4)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_class(&mut self, name: &str) -> LedgerResult<AccountingClass> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(LedgerError::Validation(
                "Class name cannot be empty".to_string(),
            ));
        }

        let existing_id: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM classes WHERE name = ?1",
                params![trimmed],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO classes (id, name, parent_id, is_active, created_at)
                 VALUES (?1, ?2, NULL, 1, ?3)
                 ON CONFLICT(name) DO NOTHING",
                params![id, trimmed, now],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_classes()?
            .into_iter()
            .find(|c| c.name == trimmed)
            .ok_or_else(|| LedgerError::NotFound("Class missing after upsert".to_string()))
    }
}

