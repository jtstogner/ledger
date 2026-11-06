use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Customer {
    pub id: String,
    pub name: String,
    pub company_name: String,
    pub parent_id: Option<String>,
    pub email: String,
    pub phone: String,
    pub billing_address: String,
    pub terms: String,
    pub credit_limit_cents: i64,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Vendor {
    pub id: String,
    pub name: String,
    pub company_name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub terms: String,
    pub tax_id: String,
    pub is_1099_eligible: bool,
    pub default_expense_account_id: Option<String>,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogItem {
    pub id: String,
    pub name: String,
    pub item_type: String,
    pub description: String,
    pub sales_price_cents: i64,
    pub purchase_cost_cents: i64,
    pub income_account_id: Option<String>,
    pub expense_account_id: Option<String>,
    pub asset_account_id: Option<String>,
    #[serde(default)]
    pub quantity_on_hand: i64,
    #[serde(default)]
    pub reorder_point: i64,
    #[serde(default)]
    pub average_cost_cents: i64,
    pub is_taxable: bool,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountingClass {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub is_active: bool,
    pub created_at: String,
}

