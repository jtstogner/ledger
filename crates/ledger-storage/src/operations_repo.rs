use chrono::{Datelike, NaiveDate, Utc};
use ledger_core::{
    AccountSubtype, AccountType, ConvertTimeToInvoiceInput, ExecuteYearEndCloseInput,
    InventoryAdjustmentRecord, InventoryValuationReport, InventoryValuationRow, Invoice,
    JournalEntry, LedgerError, LedgerResult, MemorizedLineSpec, MemorizedTransaction,
    NewAccountInput, NewCatalogItemInput, NewInventoryAdjustmentInput, NewInvoiceInput,
    NewInvoiceLineInput, NewJournalEntryInput, NewJournalLineInput, NewMemorizedTransactionInput,
    NewSalesTaxCodeInput, NewTimeActivityInput, PaySalesTaxInput, SalesTaxCode,
    SalesTaxLiabilityReport, SalesTaxLiabilityRow, SalesTaxRemittanceRecord, TimeActivityEntry,
    YearEndClosePreview, YearEndClosingAccountRow, YearEndClosingRecord,
};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::LedgerStorage;

impl LedgerStorage {
    /// Seeds realistic Inventory items & stock levels, Memorized Transactions,
    /// Sales Tax Codes, and Billable Time Entries for Phase 6.
    pub fn seed_sample_operations_data(&mut self) -> LedgerResult<()> {
        let existing_mem_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM memorized_transactions", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);
        if existing_mem_count > 0 {
            return Ok(());
        }

        let accounts = self.list_accounts_with_balances(true, None)?;
        let find_code = |code: &str| -> Option<String> {
            accounts
                .iter()
                .find(|a| a.account.code == code)
                .map(|a| a.account.id.clone())
        };

        // Ensure 1300 Inventory Asset and 5000 Cost of Goods Sold exist
        let inv_asset_id = match find_code("1300") {
            Some(id) => id,
            None => {
                self.create_account(NewAccountInput {
                    code: "1300".to_string(),
                    name: "Inventory Asset".to_string(),
                    account_subtype: AccountSubtype::OtherCurrentAsset,
                    parent_id: None,
                    description: "On-hand hardware, assemblies, and parts inventory".to_string(),
                    opening_balance_cents: 0,
                    opening_balance_date: None,
                })?
                .account
                .id
            }
        };

        let cogs_id = match find_code("5000") {
            Some(id) => id,
            None => {
                self.create_account(NewAccountInput {
                    code: "5000".to_string(),
                    name: "Cost of Goods Sold (COGS)".to_string(),
                    account_subtype: AccountSubtype::CostOfGoodsSold,
                    parent_id: None,
                    description: "Direct cost of inventory sold and inventory shrinkage".to_string(),
                    opening_balance_cents: 0,
                    opening_balance_date: None,
                })?
                .account
                .id
            }
        };

        let income_id = find_code("4000")
            .or_else(|| find_code("4100"))
            .unwrap_or_else(|| inv_asset_id.clone());

        // 1. Seed Inventory Part & Assembly Items + Stock Quantities
        let now = Utc::now().to_rfc3339();
        let inv_specs = vec![
            (
                "Edge Gateway Appliance v4",
                "Inventory Part",
                "Ruggedized industrial telemetry gateway with dual NIC",
                89_500i64, // $895.00 retail
                42_000i64, // $420.00 avg cost
                24i64,     // 24 on hand
                10i64,     // reorder point 10
            ),
            (
                "Rackmount Power Distribution Unit",
                "Inventory Part",
                "Zero-U metered 30A data center PDU",
                54_000i64, // $540.00 retail
                25_000i64, // $250.00 avg cost
                6i64,      // 6 on hand (below reorder point 8 -> triggers alert)
                8i64,      // reorder point 8
            ),
            (
                "Enterprise Telemetry Sensor Kit (Assembly)",
                "Inventory Assembly",
                "Bundled gateway + 4x industrial vibration/thermal sensors",
                165_000i64, // $1,650.00 retail
                78_000i64,  // $780.00 avg cost
                12i64,      // 12 on hand
                5i64,       // reorder point 5
            ),
        ];

        let existing_items = self.list_items()?;
        for (name, item_type, desc, sales_price, cost_cents, qty, reorder_pt) in inv_specs {
            let item_id = if let Some(found) = existing_items.iter().find(|i| i.name == name) {
                found.id.clone()
            } else {
                let created = self.create_catalog_item(NewCatalogItemInput {
                    id: None,
                    name: name.to_string(),
                    item_type: item_type.to_string(),
                    description: desc.to_string(),
                    sales_price_cents: sales_price,
                    purchase_cost_cents: cost_cents,
                    income_account_id: Some(income_id.clone()),
                    expense_account_id: Some(cogs_id.clone()),
                    asset_account_id: Some(inv_asset_id.clone()),
                    quantity_on_hand: Some(qty),
                    reorder_point: Some(reorder_pt),
                    is_taxable: true,
                })?;
                let _ = self.sqlite.execute(
                    "UPDATE items SET asset_account_id = ?1 WHERE id = ?2",
                    params![inv_asset_id, created.id],
                );
                created.id
            };

            self.sqlite
                .execute(
                    "INSERT OR REPLACE INTO inventory_item_stock (
                        item_id, quantity_on_hand, reorder_point, average_cost_cents, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![item_id, qty, reorder_pt, cost_cents, now],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        // 2. Seed Memorized (Recurring) Transactions
        let checking_id = find_code("1000").unwrap_or_else(|| inv_asset_id.clone());
        let rent_id = find_code("6600").unwrap_or_else(|| cogs_id.clone());
        let payroll_id = find_code("6500").unwrap_or_else(|| cogs_id.clone());
        let payroll_tax_id = find_code("2300")
            .or_else(|| find_code("2100"))
            .unwrap_or_else(|| checking_id.clone());
        let tax_payable_id = find_code("2100")
            .or_else(|| find_code("2300"))
            .unwrap_or_else(|| checking_id.clone());
        let software_id = find_code("6700").unwrap_or_else(|| cogs_id.clone());
        let cc_id = find_code("2050")
            .or_else(|| find_code("2000"))
            .unwrap_or_else(|| checking_id.clone());
        let depr_exp_id = find_code("6900").unwrap_or_else(|| cogs_id.clone());
        let accum_depr_id = find_code("1590")
            .or_else(|| find_code("1510"))
            .unwrap_or_else(|| inv_asset_id.clone());

        let mem_specs: Vec<NewMemorizedTransactionInput> = vec![
            NewMemorizedTransactionInput {
                name: "Monthly Office Suite Lease".to_string(),
                category: "CHECK".to_string(),
                frequency: "MONTHLY".to_string(),
                next_due_date: "2026-11-05".to_string(),
                auto_post: false,
                memo: "Recurring monthly office suite rent payment to Metro Commercial Properties"
                    .to_string(),
                lines: vec![
                    ledger_core::NewMemorizedLineInput {
                        account_id: rent_id,
                        description: "Monthly office suite lease".to_string(),
                        debit_cents: 320_000,
                        credit_cents: 0,
                    },
                    ledger_core::NewMemorizedLineInput {
                        account_id: checking_id.clone(),
                        description: "ACH payment from Operating Checking".to_string(),
                        debit_cents: 0,
                        credit_cents: 320_000,
                    },
                ],
            },
            NewMemorizedTransactionInput {
                name: "Semi-Monthly Payroll & Tax Withholding".to_string(),
                category: "PAYROLL".to_string(),
                frequency: "BIWEEKLY".to_string(),
                next_due_date: "2026-11-15".to_string(),
                auto_post: false,
                memo: "Semi-monthly salary payroll run & federal/state tax withholding".to_string(),
                lines: vec![
                    ledger_core::NewMemorizedLineInput {
                        account_id: payroll_id,
                        description: "Gross wages & employer payroll tax".to_string(),
                        debit_cents: 620_000,
                        credit_cents: 0,
                    },
                    ledger_core::NewMemorizedLineInput {
                        account_id: checking_id,
                        description: "Net employee direct deposit".to_string(),
                        debit_cents: 0,
                        credit_cents: 495_000,
                    },
                    ledger_core::NewMemorizedLineInput {
                        account_id: payroll_tax_id,
                        description: "Payroll tax withholding accrual".to_string(),
                        debit_cents: 0,
                        credit_cents: 125_000,
                    },
                ],
            },
            NewMemorizedTransactionInput {
                name: "Monthly Cloud Hosting & SaaS Stack".to_string(),
                category: "BILL".to_string(),
                frequency: "MONTHLY".to_string(),
                next_due_date: "2026-11-25".to_string(),
                auto_post: true,
                memo: "AWS, GitHub Enterprise & CI/CD monthly subscription charge".to_string(),
                lines: vec![
                    ledger_core::NewMemorizedLineInput {
                        account_id: software_id,
                        description: "Cloud infrastructure & developer tools".to_string(),
                        debit_cents: 68_000,
                        credit_cents: 0,
                    },
                    ledger_core::NewMemorizedLineInput {
                        account_id: cc_id,
                        description: "Charged to Corporate Credit Card".to_string(),
                        debit_cents: 0,
                        credit_cents: 68_000,
                    },
                ],
            },
            NewMemorizedTransactionInput {
                name: "Monthly Equipment Depreciation".to_string(),
                category: "DEPRECIATION".to_string(),
                frequency: "MONTHLY".to_string(),
                next_due_date: "2026-11-30".to_string(),
                auto_post: true,
                memo: "Straight-line monthly depreciation of office equipment".to_string(),
                lines: vec![
                    ledger_core::NewMemorizedLineInput {
                        account_id: depr_exp_id,
                        description: "Monthly depreciation expense".to_string(),
                        debit_cents: 14_000,
                        credit_cents: 0,
                    },
                    ledger_core::NewMemorizedLineInput {
                        account_id: accum_depr_id,
                        description: "Accumulated depreciation reserve".to_string(),
                        debit_cents: 0,
                        credit_cents: 14_000,
                    },
                ],
            },
        ];

        for spec in mem_specs {
            let _ = self.create_memorized_transaction(spec);
        }

        // 3. Seed Sales Tax Codes
        let vendors = self.list_vendors()?;
        let agency_vendor_id = vendors.first().map(|v| v.id.clone());
        let tax_codes = vec![
            NewSalesTaxCodeInput {
                code: "CA-STATE".to_string(),
                name: "California State & County Sales Tax".to_string(),
                description: "Standard California state and county retail sales tax (8.25%)"
                    .to_string(),
                rate_bps: 825,
                tax_agency_vendor_id: agency_vendor_id.clone(),
                tax_payable_account_id: tax_payable_id.clone(),
            },
            NewSalesTaxCodeInput {
                code: "SF-METRO".to_string(),
                name: "Bay Area Rapid Transit District Tax".to_string(),
                description: "Combined municipal and transit district rate (9.25%)".to_string(),
                rate_bps: 925,
                tax_agency_vendor_id: agency_vendor_id,
                tax_payable_account_id: tax_payable_id.clone(),
            },
            NewSalesTaxCodeInput {
                code: "EXEMPT".to_string(),
                name: "Non-Taxable Services / Out-of-State".to_string(),
                description: "Exempt professional services or wholesale resale certificate (0.00%)"
                    .to_string(),
                rate_bps: 0,
                tax_agency_vendor_id: None,
                tax_payable_account_id: tax_payable_id,
            },
        ];
        for tc in tax_codes {
            let _ = self.create_sales_tax_code(tc);
        }

        // 4. Seed Billable Time Activity Entries
        let customers = self.list_customers()?;
        let all_items = self.list_items()?;
        let service_item_id = all_items
            .iter()
            .find(|i| i.item_type == "Service")
            .or_else(|| all_items.first())
            .map(|i| i.id.clone());

        if let Some(cust1) = customers.first() {
            let _ = self.create_time_entry(NewTimeActivityInput {
                activity_date: "2026-10-22".to_string(),
                worker_name: "Elena Vance (Principal Architect)".to_string(),
                customer_id: cust1.id.clone(),
                service_item_id: service_item_id.clone(),
                description: "ERP database schema optimization & DuckDB OLAP query tuning"
                    .to_string(),
                duration_minutes: 360, // 6.0 hrs
                hourly_rate_cents: 22_500, // $225.00/hr -> $1,350.00
                is_billable: true,
            });
            let _ = self.create_time_entry(NewTimeActivityInput {
                activity_date: "2026-10-26".to_string(),
                worker_name: "Marcus Sterling (Systems Engineer)".to_string(),
                customer_id: cust1.id.clone(),
                service_item_id: service_item_id.clone(),
                description: "On-site edge telemetry gateway commissioning & failover audit"
                    .to_string(),
                duration_minutes: 240, // 4.0 hrs
                hourly_rate_cents: 18_500, // $185.00/hr -> $740.00
                is_billable: true,
            });
        }
        if let Some(cust2) = customers.get(1) {
            let _ = self.create_time_entry(NewTimeActivityInput {
                activity_date: "2026-10-28".to_string(),
                worker_name: "Elena Vance (Principal Architect)".to_string(),
                customer_id: cust2.id.clone(),
                service_item_id,
                description: "Zero-trust avionics network security review".to_string(),
                duration_minutes: 300, // 5.0 hrs
                hourly_rate_cents: 24_000, // $240.00/hr -> $1,200.00
                is_billable: true,
            });
        }

        Ok(())
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 1. Inventory Valuation & Quantity/Value Adjustments
    // ─────────────────────────────────────────────────────────────────────────

    pub fn get_inventory_valuation_report(
        &self,
        as_of_date: &str,
    ) -> LedgerResult<InventoryValuationReport> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT
                    i.id,
                    i.name,
                    i.item_type,
                    i.description,
                    COALESCE(s.quantity_on_hand, 0) AS qty,
                    COALESCE(s.reorder_point, 5) AS reorder_pt,
                    CASE WHEN COALESCE(s.average_cost_cents, 0) > 0 THEN s.average_cost_cents ELSE i.purchase_cost_cents END AS avg_cost,
                    i.sales_price_cents,
                    i.asset_account_id,
                    i.expense_account_id
                 FROM items i
                 LEFT JOIN inventory_item_stock s ON s.item_id = i.id
                 WHERE i.is_active = 1
                   AND (i.item_type LIKE '%Inventory%' OR s.item_id IS NOT NULL)
                 ORDER BY i.name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let raw_rows: Vec<(
            String,
            String,
            String,
            String,
            i64,
            i64,
            i64,
            i64,
            Option<String>,
            Option<String>,
        )> = stmt
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                ))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut total_quantity = 0i64;
        let mut total_asset_value_cents = 0i64;
        let mut total_retail_value_cents = 0i64;
        let mut reorder_alert_count = 0usize;

        for (_, _, _, _, qty, _, avg_cost, sales_price, _, _) in &raw_rows {
            total_quantity += *qty;
            total_asset_value_cents += (*qty) * (*avg_cost);
            total_retail_value_cents += (*qty) * (*sales_price);
        }

        let mut rows = Vec::with_capacity(raw_rows.len());
        for (
            item_id,
            item_name,
            item_type,
            description,
            quantity_on_hand,
            reorder_point,
            average_cost_cents,
            sales_price_cents,
            asset_account_id,
            expense_account_id,
        ) in raw_rows
        {
            let asset_value_cents = quantity_on_hand * average_cost_cents;
            let retail_value_cents = quantity_on_hand * sales_price_cents;
            let percent_of_total_bps = if total_asset_value_cents > 0 {
                (asset_value_cents * 10_000) / total_asset_value_cents
            } else {
                0
            };
            let needs_reorder = quantity_on_hand <= reorder_point;
            if needs_reorder {
                reorder_alert_count += 1;
            }

            rows.push(InventoryValuationRow {
                item_id,
                item_name,
                item_type,
                description,
                quantity_on_hand,
                reorder_point,
                average_cost_cents,
                sales_price_cents,
                asset_value_cents,
                retail_value_cents,
                percent_of_total_bps,
                needs_reorder,
                asset_account_id,
                expense_account_id,
            });
        }

        Ok(InventoryValuationReport {
            as_of_date: as_of_date.to_string(),
            rows,
            total_quantity,
            total_asset_value_cents,
            total_retail_value_cents,
            reorder_alert_count,
        })
    }

    pub fn list_inventory_adjustments(&self) -> LedgerResult<Vec<InventoryAdjustmentRecord>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT
                    ia.id,
                    ia.adjustment_date,
                    ia.reference_number,
                    ia.item_id,
                    i.name,
                    ia.old_qty,
                    ia.new_qty,
                    ia.qty_change,
                    ia.unit_cost_cents,
                    ia.value_change_cents,
                    ia.inventory_asset_account_id,
                    ia.adjustment_account_id,
                    a.code || ' · ' || a.name,
                    ia.memo,
                    ia.journal_entry_id,
                    ia.created_at
                 FROM inventory_adjustments ia
                 JOIN items i ON i.id = ia.item_id
                 JOIN accounts a ON a.id = ia.adjustment_account_id
                 ORDER BY ia.adjustment_date DESC, ia.created_at DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(InventoryAdjustmentRecord {
                    id: row.get(0)?,
                    adjustment_date: row.get(1)?,
                    reference_number: row.get(2)?,
                    item_id: row.get(3)?,
                    item_name: row.get(4)?,
                    old_qty: row.get(5)?,
                    new_qty: row.get(6)?,
                    qty_change: row.get(7)?,
                    unit_cost_cents: row.get(8)?,
                    value_change_cents: row.get(9)?,
                    inventory_asset_account_id: row.get(10)?,
                    adjustment_account_id: row.get(11)?,
                    adjustment_account_name: row.get(12)?,
                    memo: row.get(13)?,
                    journal_entry_id: row.get(14)?,
                    created_at: row.get(15)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(rows)
    }

    pub fn create_inventory_adjustment(
        &mut self,
        input: NewInventoryAdjustmentInput,
    ) -> LedgerResult<InventoryAdjustmentRecord> {
        let (item_name, default_cost): (String, i64) = self
            .sqlite
            .query_row(
                "SELECT name, purchase_cost_cents FROM items WHERE id = ?1",
                params![input.item_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|e| LedgerError::Storage(format!("Item not found: {}", e)))?;

        let (old_qty, old_cost, reorder_pt): (i64, i64, i64) = self
            .sqlite
            .query_row(
                "SELECT quantity_on_hand, average_cost_cents, reorder_point
                 FROM inventory_item_stock WHERE item_id = ?1",
                params![input.item_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .unwrap_or((0, default_cost, 5));

        let unit_cost_cents = input.unit_cost_cents.unwrap_or(old_cost);
        let new_qty = input.new_qty;
        let qty_change = new_qty - old_qty;
        let old_value = old_qty * old_cost;
        let new_value = new_qty * unit_cost_cents;
        let value_change_cents = new_value - old_value;

        if qty_change == 0 && value_change_cents == 0 {
            return Err(LedgerError::Validation(
                "New quantity and unit cost are identical to current inventory on hand."
                    .to_string(),
            ));
        }

        let memo = if input.memo.trim().is_empty() {
            format!(
                "Inventory adjustment ({}) for {}: {} -> {} units",
                input.reference_number, item_name, old_qty, new_qty
            )
        } else {
            input.memo.trim().to_string()
        };

        // Post balanced double-entry Journal Entry if value changed (or $0.01 nominal if only qty changed on $0 item)
        let abs_val = value_change_cents.abs().max(1);
        let lines = if value_change_cents >= 0 {
            vec![
                NewJournalLineInput {
                    account_id: input.inventory_asset_account_id.clone(),
                    description: format!("Inventory gain/addition: {}", item_name),
                    debit_cents: abs_val,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: input.adjustment_account_id.clone(),
                    description: format!("Inventory adjustment offset: {}", item_name),
                    debit_cents: 0,
                    credit_cents: abs_val,
                },
            ]
        } else {
            vec![
                NewJournalLineInput {
                    account_id: input.adjustment_account_id.clone(),
                    description: format!("Inventory shrinkage/write-down: {}", item_name),
                    debit_cents: abs_val,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: input.inventory_asset_account_id.clone(),
                    description: format!("Inventory reduction: {}", item_name),
                    debit_cents: 0,
                    credit_cents: abs_val,
                },
            ]
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.adjustment_date.clone(),
            memo: memo.clone(),
            post_immediately: true,
            source_type: Some("INV_ADJUST".to_string()),
            lines,
        })?;

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT OR REPLACE INTO inventory_item_stock (
                    item_id, quantity_on_hand, reorder_point, average_cost_cents, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![input.item_id, new_qty, reorder_pt, unit_cost_cents, now],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let adj_id = Uuid::new_v4().to_string();
        let ref_no = if input.reference_number.trim().is_empty() {
            format!("ADJ-{}", &adj_id[..6].to_uppercase())
        } else {
            input.reference_number.trim().to_string()
        };

        self.sqlite
            .execute(
                "INSERT INTO inventory_adjustments (
                    id, adjustment_date, reference_number, item_id, old_qty, new_qty, qty_change,
                    unit_cost_cents, value_change_cents, inventory_asset_account_id,
                    adjustment_account_id, memo, journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    adj_id,
                    input.adjustment_date,
                    ref_no,
                    input.item_id,
                    old_qty,
                    new_qty,
                    qty_change,
                    unit_cost_cents,
                    value_change_cents,
                    input.inventory_asset_account_id,
                    input.adjustment_account_id,
                    memo,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let adj_account_name: String = self
            .sqlite
            .query_row(
                "SELECT code || ' · ' || name FROM accounts WHERE id = ?1",
                params![input.adjustment_account_id],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| input.adjustment_account_id.clone());

        Ok(InventoryAdjustmentRecord {
            id: adj_id,
            adjustment_date: input.adjustment_date,
            reference_number: ref_no,
            item_id: input.item_id,
            item_name,
            old_qty,
            new_qty,
            qty_change,
            unit_cost_cents,
            value_change_cents,
            inventory_asset_account_id: input.inventory_asset_account_id,
            adjustment_account_id: input.adjustment_account_id,
            adjustment_account_name: adj_account_name,
            memo,
            journal_entry_id: je.id,
            created_at: now,
        })
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 2. Memorized (Recurring) Transactions
    // ─────────────────────────────────────────────────────────────────────────

    pub fn list_memorized_transactions(&self) -> LedgerResult<Vec<MemorizedTransaction>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT
                    id, name, category, frequency, next_due_date, last_posted_date,
                    auto_post, memo, source_type, lines_json, is_active, created_at
                 FROM memorized_transactions
                 ORDER BY next_due_date ASC, name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                let lines_json: String = row.get(9)?;
                let lines: Vec<MemorizedLineSpec> =
                    serde_json::from_str(&lines_json).unwrap_or_default();
                let total_amount_cents: i64 = lines.iter().map(|l| l.debit_cents).sum();
                Ok(MemorizedTransaction {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    category: row.get(2)?,
                    frequency: row.get(3)?,
                    next_due_date: row.get(4)?,
                    last_posted_date: row.get(5)?,
                    auto_post: row.get::<_, i64>(6)? != 0,
                    memo: row.get(7)?,
                    source_type: row.get(8)?,
                    total_amount_cents,
                    lines,
                    is_active: row.get::<_, i64>(10)? != 0,
                    created_at: row.get(11)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(rows)
    }

    pub fn create_memorized_transaction(
        &mut self,
        input: NewMemorizedTransactionInput,
    ) -> LedgerResult<MemorizedTransaction> {
        if input.name.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Memorized transaction name is required.".to_string(),
            ));
        }
        if input.lines.len() < 2 {
            return Err(LedgerError::Validation(
                "Memorized transaction must have at least 2 balanced split lines.".to_string(),
            ));
        }
        let total_dr: i64 = input.lines.iter().map(|l| l.debit_cents).sum();
        let total_cr: i64 = input.lines.iter().map(|l| l.credit_cents).sum();
        if total_dr <= 0 || total_dr != total_cr {
            return Err(LedgerError::Validation(format!(
                "Memorized transaction lines must balance (Debits = {}, Credits = {}).",
                total_dr, total_cr
            )));
        }

        let mut enriched_lines = Vec::with_capacity(input.lines.len());
        for line in input.lines {
            let (code, name): (String, String) = self
                .sqlite
                .query_row(
                    "SELECT code, name FROM accounts WHERE id = ?1",
                    params![line.account_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|e| LedgerError::Storage(format!("Account not found: {}", e)))?;

            enriched_lines.push(MemorizedLineSpec {
                account_id: line.account_id,
                account_code: code,
                account_name: name,
                description: line.description,
                debit_cents: line.debit_cents,
                credit_cents: line.credit_cents,
            });
        }

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let lines_json = serde_json::to_string(&enriched_lines)
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.sqlite
            .execute(
                "INSERT INTO memorized_transactions (
                    id, name, category, frequency, next_due_date, last_posted_date,
                    auto_post, memo, source_type, lines_json, is_active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, 'MEMORIZED', ?8, 1, ?9)",
                params![
                    id,
                    input.name.trim(),
                    input.category,
                    input.frequency,
                    input.next_due_date,
                    if input.auto_post { 1 } else { 0 },
                    input.memo.trim(),
                    lines_json,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(MemorizedTransaction {
            id,
            name: input.name.trim().to_string(),
            category: input.category,
            frequency: input.frequency,
            next_due_date: input.next_due_date,
            last_posted_date: None,
            auto_post: input.auto_post,
            memo: input.memo.trim().to_string(),
            source_type: "MEMORIZED".to_string(),
            total_amount_cents: total_dr,
            lines: enriched_lines,
            is_active: true,
            created_at: now,
        })
    }

    pub fn delete_memorized_transaction(&mut self, id: &str) -> LedgerResult<()> {
        self.sqlite
            .execute("DELETE FROM memorized_transactions WHERE id = ?1", params![id])
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn post_memorized_transaction(
        &mut self,
        id: &str,
        post_date: Option<String>,
    ) -> LedgerResult<JournalEntry> {
        let mem = self
            .list_memorized_transactions()?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| {
                LedgerError::Validation(format!("Memorized transaction '{}' not found", id))
            })?;

        let entry_date = post_date.unwrap_or_else(|| mem.next_due_date.clone());
        let lines: Vec<NewJournalLineInput> = mem
            .lines
            .iter()
            .map(|l| NewJournalLineInput {
                account_id: l.account_id.clone(),
                description: l.description.clone(),
                debit_cents: l.debit_cents,
                credit_cents: l.credit_cents,
            })
            .collect();

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: entry_date.clone(),
            memo: format!("[Memorized: {}] {}", mem.name, mem.memo),
            post_immediately: true,
            source_type: Some("MEMORIZED".to_string()),
            lines,
        })?;

        let next_due = advance_date_by_frequency(&entry_date, &mem.frequency);
        self.sqlite
            .execute(
                "UPDATE memorized_transactions
                 SET last_posted_date = ?1, next_due_date = ?2
                 WHERE id = ?3",
                params![entry_date, next_due, id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(je)
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 3. Sales Tax Center
    // ─────────────────────────────────────────────────────────────────────────

    pub fn list_sales_tax_codes(&self) -> LedgerResult<Vec<SalesTaxCode>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT
                    tc.id,
                    tc.code,
                    tc.name,
                    tc.description,
                    tc.rate_bps,
                    tc.tax_agency_vendor_id,
                    COALESCE(v.name, 'State Board of Equalization / Tax Agency'),
                    tc.tax_payable_account_id,
                    tc.is_active,
                    tc.created_at
                 FROM sales_tax_codes tc
                 LEFT JOIN vendors v ON v.id = tc.tax_agency_vendor_id
                 ORDER BY tc.rate_bps DESC, tc.code ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(SalesTaxCode {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    description: row.get(3)?,
                    rate_bps: row.get(4)?,
                    tax_agency_vendor_id: row.get(5)?,
                    tax_agency_vendor_name: row.get(6)?,
                    tax_payable_account_id: row.get(7)?,
                    is_active: row.get::<_, i64>(8)? != 0,
                    created_at: row.get(9)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(rows)
    }

    pub fn create_sales_tax_code(&mut self, input: NewSalesTaxCodeInput) -> LedgerResult<SalesTaxCode> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT OR REPLACE INTO sales_tax_codes (
                    id, code, name, description, rate_bps, tax_agency_vendor_id,
                    tax_payable_account_id, is_active, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)",
                params![
                    id,
                    input.code.trim().to_uppercase(),
                    input.name.trim(),
                    input.description.trim(),
                    input.rate_bps,
                    input.tax_agency_vendor_id,
                    input.tax_payable_account_id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let agency_name = if let Some(ref vid) = input.tax_agency_vendor_id {
            self.sqlite
                .query_row("SELECT name FROM vendors WHERE id = ?1", params![vid], |r| {
                    r.get(0)
                })
                .unwrap_or_else(|_| "State Tax Agency".to_string())
        } else {
            "State Tax Agency".to_string()
        };

        Ok(SalesTaxCode {
            id,
            code: input.code.trim().to_uppercase(),
            name: input.name.trim().to_string(),
            description: input.description.trim().to_string(),
            rate_bps: input.rate_bps,
            tax_agency_vendor_id: input.tax_agency_vendor_id,
            tax_agency_vendor_name: agency_name,
            tax_payable_account_id: input.tax_payable_account_id,
            is_active: true,
            created_at: now,
        })
    }

    pub fn get_sales_tax_liability_report(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<SalesTaxLiabilityReport> {
        let codes = self.list_sales_tax_codes()?;

        // Query all non-void invoices in [start_date, end_date]
        let mut inv_stmt = self
            .sqlite
            .prepare(
                "SELECT subtotal_cents, tax_rate_bps, tax_cents
                 FROM invoices
                 WHERE status != 'VOID'
                   AND invoice_date >= ?1
                   AND invoice_date <= ?2",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let inv_rows: Vec<(i64, i64, i64)> = inv_stmt
            .query_map(params![start_date, end_date], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut rows = Vec::new();
        let mut total_gross_sales_cents = 0i64;
        let mut total_non_taxable_sales_cents = 0i64;
        let mut total_taxable_sales_cents = 0i64;
        let mut total_tax_collected_cents = 0i64;

        let default_active_code = codes
            .iter()
            .find(|c| c.rate_bps > 0)
            .or_else(|| codes.first());

        for tc in &codes {
            let mut gross = 0i64;
            let mut non_taxable = 0i64;
            let mut taxable = 0i64;
            let mut collected = 0i64;

            for (sub, rate_bps, tax) in &inv_rows {
                if *rate_bps == tc.rate_bps
                    || (tc.rate_bps > 0
                        && *tax > 0
                        && default_active_code.map(|d| d.id == tc.id).unwrap_or(false)
                        && !codes.iter().any(|c| c.rate_bps == *rate_bps))
                {
                    gross += *sub;
                    if *tax > 0 && tc.rate_bps > 0 {
                        taxable += *sub;
                        collected += *tax;
                    } else {
                        non_taxable += *sub;
                    }
                }
            }

            total_gross_sales_cents += gross;
            total_non_taxable_sales_cents += non_taxable;
            total_taxable_sales_cents += taxable;
            total_tax_collected_cents += collected;

            rows.push(SalesTaxLiabilityRow {
                code_id: tc.id.clone(),
                code: tc.code.clone(),
                name: tc.name.clone(),
                tax_agency_name: tc.tax_agency_vendor_name.clone(),
                rate_bps: tc.rate_bps,
                gross_sales_cents: gross,
                non_taxable_sales_cents: non_taxable,
                taxable_sales_cents: taxable,
                tax_collected_cents: collected,
            });
        }

        // Current balance of 2100 Sales Tax Payable
        let accounts = self.list_accounts_with_balances(true, None)?;
        let current_tax_payable_balance_cents = accounts
            .iter()
            .find(|a| a.account.code == "2100")
            .map(|a| a.balance_cents)
            .unwrap_or(0);

        let mut rem_stmt = self
            .sqlite
            .prepare(
                "SELECT
                    r.id,
                    r.payment_date,
                    r.period_end_date,
                    r.reference_number,
                    r.tax_agency_vendor_id,
                    COALESCE(v.name, 'State Tax Agency'),
                    r.bank_account_id,
                    a.code || ' · ' || a.name,
                    r.tax_payable_account_id,
                    r.amount_cents,
                    r.memo,
                    r.journal_entry_id,
                    r.created_at
                 FROM sales_tax_remittances r
                 LEFT JOIN vendors v ON v.id = r.tax_agency_vendor_id
                 JOIN accounts a ON a.id = r.bank_account_id
                 ORDER BY r.payment_date DESC, r.created_at DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let remittances = rem_stmt
            .query_map([], |row| {
                Ok(SalesTaxRemittanceRecord {
                    id: row.get(0)?,
                    payment_date: row.get(1)?,
                    period_end_date: row.get(2)?,
                    reference_number: row.get(3)?,
                    tax_agency_vendor_id: row.get(4)?,
                    tax_agency_name: row.get(5)?,
                    bank_account_id: row.get(6)?,
                    bank_account_name: row.get(7)?,
                    tax_payable_account_id: row.get(8)?,
                    amount_cents: row.get(9)?,
                    memo: row.get(10)?,
                    journal_entry_id: row.get(11)?,
                    created_at: row.get(12)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(SalesTaxLiabilityReport {
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            rows,
            total_gross_sales_cents,
            total_non_taxable_sales_cents,
            total_taxable_sales_cents,
            total_tax_collected_cents,
            current_tax_payable_balance_cents,
            remittances,
        })
    }

    pub fn pay_sales_tax(&mut self, input: PaySalesTaxInput) -> LedgerResult<SalesTaxRemittanceRecord> {
        if input.amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Sales tax payment amount must be greater than $0.00.".to_string(),
            ));
        }

        let memo = if input.memo.trim().is_empty() {
            format!(
                "Sales Tax Remittance ({}) for period ending {}",
                input.reference_number, input.period_end_date
            )
        } else {
            input.memo.trim().to_string()
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.payment_date.clone(),
            memo: memo.clone(),
            post_immediately: true,
            source_type: Some("SALES_TAX_PAYMENT".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: input.tax_payable_account_id.clone(),
                    description: format!(
                        "Remit accrued sales tax through {}",
                        input.period_end_date
                    ),
                    debit_cents: input.amount_cents,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: input.bank_account_id.clone(),
                    description: format!("Sales tax payment ({})", input.reference_number),
                    debit_cents: 0,
                    credit_cents: input.amount_cents,
                },
            ],
        })?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let ref_no = if input.reference_number.trim().is_empty() {
            format!("STAX-{}", &id[..6].to_uppercase())
        } else {
            input.reference_number.trim().to_string()
        };

        self.sqlite
            .execute(
                "INSERT INTO sales_tax_remittances (
                    id, payment_date, period_end_date, reference_number, tax_agency_vendor_id,
                    bank_account_id, tax_payable_account_id, amount_cents, memo,
                    journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    input.payment_date,
                    input.period_end_date,
                    ref_no,
                    input.tax_agency_vendor_id,
                    input.bank_account_id,
                    input.tax_payable_account_id,
                    input.amount_cents,
                    memo,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let agency_name = if let Some(ref vid) = input.tax_agency_vendor_id {
            self.sqlite
                .query_row("SELECT name FROM vendors WHERE id = ?1", params![vid], |r| {
                    r.get(0)
                })
                .unwrap_or_else(|_| "State Tax Agency".to_string())
        } else {
            "State Tax Agency".to_string()
        };

        let bank_name: String = self
            .sqlite
            .query_row(
                "SELECT code || ' · ' || name FROM accounts WHERE id = ?1",
                params![input.bank_account_id],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| input.bank_account_id.clone());

        Ok(SalesTaxRemittanceRecord {
            id,
            payment_date: input.payment_date,
            period_end_date: input.period_end_date,
            reference_number: ref_no,
            tax_agency_vendor_id: input.tax_agency_vendor_id,
            tax_agency_name: agency_name,
            bank_account_id: input.bank_account_id,
            bank_account_name: bank_name,
            tax_payable_account_id: input.tax_payable_account_id,
            amount_cents: input.amount_cents,
            memo,
            journal_entry_id: je.id,
            created_at: now,
        })
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 4. Time Tracking & Billable Hours
    // ─────────────────────────────────────────────────────────────────────────

    pub fn list_time_entries(
        &self,
        customer_id: Option<&str>,
    ) -> LedgerResult<Vec<TimeActivityEntry>> {
        let sql = "
            SELECT
                t.id,
                t.activity_date,
                t.worker_name,
                t.customer_id,
                c.name,
                t.service_item_id,
                COALESCE(i.name, 'Professional Consulting'),
                t.description,
                t.duration_minutes,
                t.hourly_rate_cents,
                t.is_billable,
                t.billing_status,
                t.invoice_id,
                t.created_at
            FROM time_entries t
            JOIN customers c ON c.id = t.customer_id
            LEFT JOIN items i ON i.id = t.service_item_id
            WHERE (?1 IS NULL OR t.customer_id = ?1)
            ORDER BY t.activity_date DESC, t.created_at DESC
        ";
        let mut stmt = self
            .sqlite
            .prepare(sql)
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![customer_id], |row| {
                let duration_minutes: i64 = row.get(8)?;
                let hourly_rate_cents: i64 = row.get(9)?;
                let is_billable = row.get::<_, i64>(10)? != 0;
                let billable_amount_cents = if is_billable {
                    (duration_minutes * hourly_rate_cents) / 60
                } else {
                    0
                };
                Ok(TimeActivityEntry {
                    id: row.get(0)?,
                    activity_date: row.get(1)?,
                    worker_name: row.get(2)?,
                    customer_id: row.get(3)?,
                    customer_name: row.get(4)?,
                    service_item_id: row.get(5)?,
                    service_item_name: row.get(6)?,
                    description: row.get(7)?,
                    duration_minutes,
                    hourly_rate_cents,
                    billable_amount_cents,
                    is_billable,
                    billing_status: row.get(11)?,
                    invoice_id: row.get(12)?,
                    created_at: row.get(13)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(rows)
    }

    pub fn create_time_entry(&mut self, input: NewTimeActivityInput) -> LedgerResult<TimeActivityEntry> {
        if input.worker_name.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Employee or contractor name is required.".to_string(),
            ));
        }
        if input.duration_minutes <= 0 {
            return Err(LedgerError::Validation(
                "Time activity duration must be greater than 0 minutes.".to_string(),
            ));
        }

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let billing_status = if input.is_billable {
            "UNBILLED"
        } else {
            "NON_BILLABLE"
        };

        self.sqlite
            .execute(
                "INSERT INTO time_entries (
                    id, activity_date, worker_name, customer_id, service_item_id,
                    description, duration_minutes, hourly_rate_cents, is_billable,
                    billing_status, invoice_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, ?11)",
                params![
                    id,
                    input.activity_date,
                    input.worker_name.trim(),
                    input.customer_id,
                    input.service_item_id,
                    input.description.trim(),
                    input.duration_minutes,
                    input.hourly_rate_cents,
                    if input.is_billable { 1 } else { 0 },
                    billing_status,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_time_entries(Some(&input.customer_id))?
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| LedgerError::Storage("Failed to load created time entry".to_string()))
    }

    pub fn convert_time_entries_to_invoice(
        &mut self,
        input: ConvertTimeToInvoiceInput,
    ) -> LedgerResult<Invoice> {
        if input.time_entry_ids.is_empty() {
            return Err(LedgerError::Validation(
                "Select at least one unbilled time activity to convert to an invoice.".to_string(),
            ));
        }

        let all_for_customer = self.list_time_entries(Some(&input.customer_id))?;
        let selected: Vec<TimeActivityEntry> = all_for_customer
            .into_iter()
            .filter(|t| {
                input.time_entry_ids.contains(&t.id)
                    && t.is_billable
                    && t.billing_status == "UNBILLED"
            })
            .collect();

        if selected.is_empty() {
            return Err(LedgerError::Validation(
                "No eligible UNBILLED time entries matched the selection.".to_string(),
            ));
        }

        let items = self.list_items()?;
        let mut inv_lines = Vec::with_capacity(selected.len());

        for t in &selected {
            let income_acct = t
                .service_item_id
                .as_ref()
                .and_then(|sid| items.iter().find(|i| &i.id == sid))
                .and_then(|i| i.income_account_id.clone())
                .unwrap_or_else(|| input.default_income_account_id.clone());

            let hrs_hundredths = ((t.duration_minutes * 100) / 60).max(1);
            let hrs = (t.duration_minutes as f64) / 60.0;
            inv_lines.push(NewInvoiceLineInput {
                item_id: t.service_item_id.clone(),
                item_name: t.service_item_name.clone(),
                description: format!(
                    "[{} · {} · {:.2} hrs @ ${:.2}/hr] {}",
                    t.activity_date,
                    t.worker_name,
                    hrs,
                    (t.hourly_rate_cents as f64) / 100.0,
                    t.description
                ),
                quantity_hundredths: hrs_hundredths,
                unit_price_cents: t.hourly_rate_cents,
                amount_cents: t.billable_amount_cents,
                income_account_id: Some(income_acct),
                class_name: None,
                is_taxable: false,
            });
        }

        let inv_number = self.next_invoice_number()?;
        let invoice = self.create_invoice(NewInvoiceInput {
            invoice_number: Some(inv_number),
            customer_id: input.customer_id,
            invoice_date: input.invoice_date,
            due_date: input.due_date,
            terms: "Net 30".to_string(),
            ar_account_id: Some(input.ar_account_id),
            memo: if input.memo.trim().is_empty() {
                "Billable time & consulting activities".to_string()
            } else {
                input.memo.trim().to_string()
            },
            customer_message: "Thank you for your business — billable hours summary attached."
                .to_string(),
            tax_rate_bps: 0,
            post_immediately: true,
            lines: inv_lines,
        })?;

        for t in &selected {
            self.sqlite
                .execute(
                    "UPDATE time_entries
                     SET billing_status = 'BILLED', invoice_id = ?1
                     WHERE id = ?2",
                    params![invoice.id, t.id],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        Ok(invoice)
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 5. Year-End Closing & Retained Earnings Rollover
    // ─────────────────────────────────────────────────────────────────────────

    pub fn preview_year_end_close(
        &self,
        fiscal_year_end_date: &str,
    ) -> LedgerResult<YearEndClosePreview> {
        let accounts = self.list_accounts_with_balances(true, None)?;
        let re_acct = accounts
            .iter()
            .find(|a| a.account.account_subtype == AccountSubtype::RetainedEarnings)
            .or_else(|| accounts.iter().find(|a| a.account.code == "3100"))
            .or_else(|| {
                accounts
                    .iter()
                    .find(|a| a.account.account_type == AccountType::Equity)
            })
            .ok_or_else(|| {
                LedgerError::Validation("Retained Earnings equity account not found.".to_string())
            })?;

        // Calculate posted balances up through fiscal_year_end_date for Revenue & Expense accounts
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT
                    a.id,
                    a.code,
                    a.name,
                    a.account_type,
                    a.opening_balance_cents,
                    COALESCE(SUM(CASE WHEN je.status = 'POSTED' AND je.entry_date <= ?1 THEN jl.debit_cents ELSE 0 END), 0) AS dr,
                    COALESCE(SUM(CASE WHEN je.status = 'POSTED' AND je.entry_date <= ?1 THEN jl.credit_cents ELSE 0 END), 0) AS cr
                 FROM accounts a
                 LEFT JOIN journal_lines jl ON jl.account_id = a.id
                 LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
                 WHERE a.account_type IN ('REVENUE', 'EXPENSE')
                 GROUP BY a.id
                 ORDER BY a.code ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let raw_rows: Vec<(String, String, String, String, i64, i64, i64)> = stmt
            .query_map(params![fiscal_year_end_date], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut revenue_accounts = Vec::new();
        let mut expense_accounts = Vec::new();
        let mut total_revenue_cents = 0i64;
        let mut total_expense_cents = 0i64;

        for (id, code, name, acct_type, opening, dr, cr) in raw_rows {
            if acct_type == "REVENUE" {
                let bal = opening + (cr - dr);
                if bal != 0 {
                    total_revenue_cents += bal;
                    revenue_accounts.push(YearEndClosingAccountRow {
                        account_id: id,
                        account_code: code,
                        account_name: name,
                        account_type: acct_type,
                        balance_cents: bal,
                    });
                }
            } else if acct_type == "EXPENSE" {
                let bal = opening + (dr - cr);
                if bal != 0 {
                    total_expense_cents += bal;
                    expense_accounts.push(YearEndClosingAccountRow {
                        account_id: id,
                        account_code: code,
                        account_name: name,
                        account_type: acct_type,
                        balance_cents: bal,
                    });
                }
            }
        }

        let net_income_cents = total_revenue_cents - total_expense_cents;
        let current_retained_earnings_cents = re_acct.balance_cents;
        let post_close_retained_earnings_cents =
            current_retained_earnings_cents + net_income_cents;

        let mut past_stmt = self
            .sqlite
            .prepare(
                "SELECT
                    yc.id,
                    yc.fiscal_year_end_date,
                    yc.retained_earnings_account_id,
                    a.code || ' · ' || a.name,
                    yc.total_revenue_cents,
                    yc.total_expense_cents,
                    yc.net_income_cents,
                    yc.journal_entry_id,
                    yc.closed_at
                 FROM year_end_closings yc
                 JOIN accounts a ON a.id = yc.retained_earnings_account_id
                 ORDER BY yc.fiscal_year_end_date DESC, yc.closed_at DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let past_closings = past_stmt
            .query_map([], |row| {
                Ok(YearEndClosingRecord {
                    id: row.get(0)?,
                    fiscal_year_end_date: row.get(1)?,
                    retained_earnings_account_id: row.get(2)?,
                    retained_earnings_account_name: row.get(3)?,
                    total_revenue_cents: row.get(4)?,
                    total_expense_cents: row.get(5)?,
                    net_income_cents: row.get(6)?,
                    journal_entry_id: row.get(7)?,
                    closed_at: row.get(8)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(YearEndClosePreview {
            fiscal_year_end_date: fiscal_year_end_date.to_string(),
            retained_earnings_account_id: re_acct.account.id.clone(),
            retained_earnings_account_name: format!(
                "{} · {}",
                re_acct.account.code, re_acct.account.name
            ),
            current_retained_earnings_cents,
            post_close_retained_earnings_cents,
            revenue_accounts,
            expense_accounts,
            total_revenue_cents,
            total_expense_cents,
            net_income_cents,
            past_closings,
        })
    }

    pub fn execute_year_end_close(
        &mut self,
        input: ExecuteYearEndCloseInput,
    ) -> LedgerResult<YearEndClosingRecord> {
        let preview = self.preview_year_end_close(&input.fiscal_year_end_date)?;
        if preview.revenue_accounts.is_empty() && preview.expense_accounts.is_empty() {
            return Err(LedgerError::Validation(format!(
                "All income and expense accounts already have a $0.00 balance as of {}.",
                input.fiscal_year_end_date
            )));
        }

        let mut lines = Vec::new();
        // Zero out each Revenue account (normal credit -> debit positive balance)
        for rev in &preview.revenue_accounts {
            if rev.balance_cents > 0 {
                lines.push(NewJournalLineInput {
                    account_id: rev.account_id.clone(),
                    description: format!(
                        "Close FY {} revenue: {}",
                        input.fiscal_year_end_date, rev.account_name
                    ),
                    debit_cents: rev.balance_cents,
                    credit_cents: 0,
                });
            } else if rev.balance_cents < 0 {
                lines.push(NewJournalLineInput {
                    account_id: rev.account_id.clone(),
                    description: format!(
                        "Close FY {} contra-revenue: {}",
                        input.fiscal_year_end_date, rev.account_name
                    ),
                    debit_cents: 0,
                    credit_cents: rev.balance_cents.abs(),
                });
            }
        }

        // Zero out each Expense account (normal debit -> credit positive balance)
        for exp in &preview.expense_accounts {
            if exp.balance_cents > 0 {
                lines.push(NewJournalLineInput {
                    account_id: exp.account_id.clone(),
                    description: format!(
                        "Close FY {} expense: {}",
                        input.fiscal_year_end_date, exp.account_name
                    ),
                    debit_cents: 0,
                    credit_cents: exp.balance_cents,
                });
            } else if exp.balance_cents < 0 {
                lines.push(NewJournalLineInput {
                    account_id: exp.account_id.clone(),
                    description: format!(
                        "Close FY {} contra-expense: {}",
                        input.fiscal_year_end_date, exp.account_name
                    ),
                    debit_cents: exp.balance_cents.abs(),
                    credit_cents: 0,
                });
            }
        }

        // Roll Net Income (or Net Loss) into Retained Earnings
        let re_id = if input.retained_earnings_account_id.trim().is_empty() {
            preview.retained_earnings_account_id.clone()
        } else {
            input.retained_earnings_account_id.clone()
        };

        if preview.net_income_cents > 0 {
            lines.push(NewJournalLineInput {
                account_id: re_id.clone(),
                description: format!(
                    "Roll FY {} Net Income to Retained Earnings",
                    input.fiscal_year_end_date
                ),
                debit_cents: 0,
                credit_cents: preview.net_income_cents,
            });
        } else if preview.net_income_cents < 0 {
            lines.push(NewJournalLineInput {
                account_id: re_id.clone(),
                description: format!(
                    "Roll FY {} Net Loss to Retained Earnings",
                    input.fiscal_year_end_date
                ),
                debit_cents: preview.net_income_cents.abs(),
                credit_cents: 0,
            });
        }

        let memo = if input.memo.trim().is_empty() {
            format!(
                "Year-End Closing Entry — Roll Income & Expenses to Retained Earnings ({})",
                input.fiscal_year_end_date
            )
        } else {
            input.memo.trim().to_string()
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.fiscal_year_end_date.clone(),
            memo,
            post_immediately: true,
            source_type: Some("YEAR_END_CLOSE".to_string()),
            lines,
        })?;

        if input.set_period_lock_to_fiscal_end {
            self.update_closing_date(Some(input.fiscal_year_end_date.clone()))?;
        }

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO year_end_closings (
                    id, fiscal_year_end_date, retained_earnings_account_id,
                    total_revenue_cents, total_expense_cents, net_income_cents,
                    journal_entry_id, closed_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    input.fiscal_year_end_date,
                    re_id,
                    preview.total_revenue_cents,
                    preview.total_expense_cents,
                    preview.net_income_cents,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let re_name: String = self
            .sqlite
            .query_row(
                "SELECT code || ' · ' || name FROM accounts WHERE id = ?1",
                params![re_id],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| preview.retained_earnings_account_name);

        Ok(YearEndClosingRecord {
            id,
            fiscal_year_end_date: input.fiscal_year_end_date,
            retained_earnings_account_id: re_id,
            retained_earnings_account_name: re_name,
            total_revenue_cents: preview.total_revenue_cents,
            total_expense_cents: preview.total_expense_cents,
            net_income_cents: preview.net_income_cents,
            journal_entry_id: je.id,
            closed_at: now,
        })
    }
}

fn advance_date_by_frequency(iso_date: &str, frequency: &str) -> String {
    let Ok(d) = NaiveDate::parse_from_str(iso_date, "%Y-%m-%d") else {
        return iso_date.to_string();
    };
    let next = match frequency.to_uppercase().as_str() {
        "WEEKLY" => d + chrono::Duration::days(7),
        "BIWEEKLY" => d + chrono::Duration::days(14),
        "QUARTERLY" => d + chrono::Duration::days(90),
        "ANNUALLY" => {
            NaiveDate::from_ymd_opt(d.year() + 1, d.month(), d.day().min(28))
                .unwrap_or_else(|| d + chrono::Duration::days(365))
        }
        _ => {
            // MONTHLY
            let (ny, nm) = if d.month() == 12 {
                (d.year() + 1, 1)
            } else {
                (d.year(), d.month() + 1)
            };
            NaiveDate::from_ymd_opt(ny, nm, d.day().min(28))
                .unwrap_or_else(|| d + chrono::Duration::days(30))
        }
    };
    next.format("%Y-%m-%d").to_string()
}
