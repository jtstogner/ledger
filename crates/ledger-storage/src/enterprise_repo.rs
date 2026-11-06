use crate::LedgerStorage;
use chrono::Utc;
use ledger_core::{
    validate_iso_date, AccountSubtype, AccountType, AccountingBasis, AssemblyBuildRecord,
    AssessFinanceChargeInput, BomComponent, BudgetAccountTarget, BudgetVsActualReport,
    BudgetVsActualRow, BuildAssemblyInput, CurrencyExchangeRate, CustomerStatementLine,
    CustomerStatementReport, Employee, FixedAsset, FulfillSalesOrderInput, Invoice, JournalEntry,
    LedgerError, LedgerResult, NewEmployeeInput, NewFixedAssetInput, NewInvoiceInput,
    NewInvoiceLineInput, NewJournalEntryInput, NewJournalLineInput, NewSalesOrderInput,
    NewVendorBillInput, NewVendorBillLineInput, PayPayrollLiabilitiesInput, PaycheckRecord,
    PayrollSummaryReport, PriceLevel, ProgressInvoiceEstimateInput,
    ReceivePurchaseOrderPartialInput, RecordDepreciationInput, ReportEngine, RunPayrollInput,
    SalesOrder, SalesOrderLine, SaveItemBomInput, UpsertBudgetTargetInput, UpsertCurrencyRateInput,
    UpsertPriceLevelInput, VendorBill,
};
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use std::time::Instant;
use uuid::Uuid;

impl LedgerStorage {
    pub fn ensure_enterprise_sample_data_seeded(&mut self) -> LedgerResult<()> {
        let now = Utc::now().to_rfc3339();

        // 1. Seed Default Price Levels
        let pl_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM price_levels", [], |r| r.get(0))
            .unwrap_or(0);
        if pl_count == 0 {
            let defaults = [
                ("Retail Standard (List Price)", 0i64),
                ("Preferred / VIP Client (-10%)", -1000i64),
                ("Wholesale / Distributor (-15%)", -1500i64),
                ("Government / Educational (-20%)", -2000i64),
            ];
            for (name, bps) in defaults {
                let _ = self.sqlite.execute(
                    "INSERT OR IGNORE INTO price_levels (id, name, level_type, adjustment_bps, is_active, created_at)
                     VALUES (?1, ?2, 'FIXED_PCT', ?3, 1, ?4)",
                    params![Uuid::new_v4().to_string(), name, bps, now],
                );
            }
        }

        // 2. Seed Default Multi-Currency Exchange Rates
        let fx_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM currency_rates", [], |r| r.get(0))
            .unwrap_or(0);
        if fx_count == 0 {
            let rates = [
                ("USD", "US Dollar (Base Currency)", "$", 1_000_000i64),
                ("CAD", "Canadian Dollar", "CA$", 732_500i64),
                ("EUR", "Euro", "€", 1_084_200i64),
                ("GBP", "British Pound Sterling", "£", 1_269_000i64),
                ("JPY", "Japanese Yen", "¥", 6_620i64),
                ("AUD", "Australian Dollar", "A$", 658_000i64),
            ];
            for (code, cname, sym, micros) in rates {
                let _ = self.sqlite.execute(
                    "INSERT OR IGNORE INTO currency_rates (currency_code, currency_name, symbol, rate_to_usd_micros, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![code, cname, sym, micros, now],
                );
            }
        }

        // 3. Seed Sample Employees if company has accounts
        let acct_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))
            .unwrap_or(0);
        if acct_count == 0 {
            return Ok(());
        }

        let emp_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM employees", [], |r| r.get(0))
            .unwrap_or(0);
        if emp_count == 0 {
            let sample_emps = [
                (
                    "Elena Vance",
                    "elena.vance@company.local",
                    "(555) 234-8910",
                    "Principal Systems Architect",
                    "SALARY",
                    8_500i64,
                    168_000_00i64,
                    "MARRIED",
                    2i64,
                    "ACH ****4821",
                ),
                (
                    "Marcus Sterling",
                    "marcus.sterling@company.local",
                    "(555) 391-4402",
                    "Lead Field & Integration Engineer",
                    "HOURLY",
                    7_500i64,
                    156_000_00i64,
                    "SINGLE",
                    1i64,
                    "ACH ****9014",
                ),
                (
                    "Claire Donovan",
                    "claire.donovan@company.local",
                    "(555) 812-3309",
                    "Inventory & Purchasing Coordinator",
                    "HOURLY",
                    4_200i64,
                    87_360_00i64,
                    "HEAD_OF_HOUSEHOLD",
                    2i64,
                    "ACH ****7732",
                ),
            ];
            for (name, email, phone, role, ctype, hr_c, sal_c, status, allow, bank) in sample_emps {
                let _ = self.sqlite.execute(
                    "INSERT OR IGNORE INTO employees (
                        id, name, email, phone, role_title, compensation_type,
                        hourly_rate_cents, annual_salary_cents, filing_status,
                        allowances, bank_routing_masked, is_active, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1, ?12)",
                    params![
                        Uuid::new_v4().to_string(),
                        name,
                        email,
                        phone,
                        role,
                        ctype,
                        hr_c,
                        sal_c,
                        status,
                        allow,
                        bank,
                        now
                    ],
                );
            }
        }

        // 4. Seed Sample Fixed Assets if none exist
        let fa_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM fixed_assets", [], |r| r.get(0))
            .unwrap_or(0);
        if fa_count == 0 {
            let asset_acc_id = self.resolve_or_create_system_account(
                "1510",
                "Machinery, Equipment & Lab Systems",
                AccountSubtype::FixedAsset,
            )?;
            let accum_acc_id = self.resolve_or_create_system_account(
                "1590",
                "Accumulated Depreciation",
                AccountSubtype::FixedAsset,
            )?;
            let depr_exp_id = self.resolve_or_create_system_account(
                "6850",
                "Depreciation Expense",
                AccountSubtype::Expense,
            )?;

            let sample_assets = [
                (
                    "FA-1001",
                    "3D Digital Imaging & CAD/CAM Milling Workstation",
                    "Clinical / Lab Equipment",
                    "2026-01-15",
                    42_000_00i64,
                    3_000_00i64,
                    60i64,
                    "STRAIGHT_LINE",
                ),
                (
                    "FA-1002",
                    "Enterprise Server Rack & UPS Backup Array",
                    "IT Infrastructure",
                    "2026-03-01",
                    18_500_00i64,
                    500_00i64,
                    36i64,
                    "STRAIGHT_LINE",
                ),
            ];
            for (num, name, cat, pdate, cost, salv, life, method) in sample_assets {
                let _ = self.sqlite.execute(
                    "INSERT OR IGNORE INTO fixed_assets (
                        id, asset_number, name, category, purchase_date,
                        purchase_cost_cents, salvage_value_cents, useful_life_months,
                        depreciation_method, accumulated_depreciation_cents,
                        asset_account_id, accum_depr_account_id, depr_expense_account_id,
                        last_depreciation_date, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10, ?11, ?12, NULL, ?13)",
                    params![
                        Uuid::new_v4().to_string(),
                        num,
                        name,
                        cat,
                        pdate,
                        cost,
                        salv,
                        life,
                        method,
                        asset_acc_id,
                        accum_acc_id,
                        depr_exp_id,
                        now
                    ],
                );
            }
        }

        // 5. Seed Sample Sales Order if customers exist and sales_orders is empty
        let so_count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM sales_orders", [], |r| r.get(0))
            .unwrap_or(0);
        if so_count == 0 {
            let customers = self.list_customers()?;
            let items = self.list_items()?;
            if let Some(cust) = customers.first() {
                let item_name = items
                    .first()
                    .map(|i| i.name.clone())
                    .unwrap_or_else(|| "Standard Product Kit".to_string());
                let item_id = items.first().map(|i| i.id.clone());
                let unit_price = items
                    .first()
                    .map(|i| i.sales_price_cents.max(12_500))
                    .unwrap_or(45_000);
                let _ = self.create_sales_order(NewSalesOrderInput {
                    so_number: Some("SO-1001".to_string()),
                    customer_id: cust.id.clone(),
                    so_date: "2026-11-02".to_string(),
                    ship_date: "2026-11-18".to_string(),
                    memo: "Q4 Scheduled Fulfillment Order".to_string(),
                    customer_message: "Ships via priority freight upon warehouse release.".to_string(),
                    tax_rate_bps: 0,
                    lines: vec![NewInvoiceLineInput {
                        item_id,
                        item_name,
                        description: "Scheduled order fulfillment lot".to_string(),
                        quantity_hundredths: 400, // 4 units
                        unit_price_cents: unit_price,
                        amount_cents: unit_price * 4,
                        income_account_id: None,
                        class_name: None,
                        is_taxable: false,
                    }],
                });
            }
        }

        Ok(())
    }

    // =========================================================================
    // PHASE 12: Employees & Payroll Center
    // =========================================================================

    pub fn list_employees(&mut self) -> LedgerResult<Vec<Employee>> {
        let _ = self.ensure_enterprise_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, email, phone, role_title, compensation_type,
                        hourly_rate_cents, annual_salary_cents, filing_status,
                        allowances, bank_routing_masked, is_active, created_at
                 FROM employees
                 ORDER BY name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(Employee {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    email: r.get(2)?,
                    phone: r.get(3)?,
                    role_title: r.get(4)?,
                    compensation_type: r.get(5)?,
                    hourly_rate_cents: r.get(6)?,
                    annual_salary_cents: r.get(7)?,
                    filing_status: r.get(8)?,
                    allowances: r.get(9)?,
                    bank_routing_masked: r.get(10)?,
                    is_active: r.get::<_, i64>(11)? != 0,
                    created_at: r.get(12)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_employee(&mut self, input: NewEmployeeInput) -> LedgerResult<Employee> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Employee name cannot be empty".to_string(),
            ));
        }
        let now = Utc::now().to_rfc3339();
        let emp_id = input
            .id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        let exists: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM employees WHERE id = ?1",
                params![emp_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        if exists.is_some() {
            self.sqlite
                .execute(
                    "UPDATE employees
                     SET name = ?1, email = ?2, phone = ?3, role_title = ?4,
                         compensation_type = ?5, hourly_rate_cents = ?6,
                         annual_salary_cents = ?7, filing_status = ?8,
                         allowances = ?9, bank_routing_masked = ?10
                     WHERE id = ?11",
                    params![
                        name,
                        input.email.trim(),
                        input.phone.trim(),
                        input.role_title.trim(),
                        input.compensation_type.trim(),
                        input.hourly_rate_cents.max(0),
                        input.annual_salary_cents.max(0),
                        input.filing_status.trim(),
                        input.allowances.max(0),
                        input.bank_routing_masked.trim(),
                        emp_id
                    ],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        } else {
            self.sqlite
                .execute(
                    "INSERT INTO employees (
                        id, name, email, phone, role_title, compensation_type,
                        hourly_rate_cents, annual_salary_cents, filing_status,
                        allowances, bank_routing_masked, is_active, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1, ?12)",
                    params![
                        emp_id,
                        name,
                        input.email.trim(),
                        input.phone.trim(),
                        input.role_title.trim(),
                        input.compensation_type.trim(),
                        input.hourly_rate_cents.max(0),
                        input.annual_salary_cents.max(0),
                        input.filing_status.trim(),
                        input.allowances.max(0),
                        input.bank_routing_masked.trim(),
                        now
                    ],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        self.list_employees()?
            .into_iter()
            .find(|e| e.id == emp_id)
            .ok_or_else(|| LedgerError::NotFound("Employee missing after upsert".to_string()))
    }

    pub fn run_employee_payroll(&mut self, input: RunPayrollInput) -> LedgerResult<PaycheckRecord> {
        validate_iso_date(&input.pay_date)?;
        validate_iso_date(&input.pay_period_start)?;
        validate_iso_date(&input.pay_period_end)?;

        let emp = self
            .list_employees()?
            .into_iter()
            .find(|e| e.id == input.employee_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Employee '{}' not found", input.employee_id))
            })?;

        let hours_h = input.hours_worked_hundredths.max(100);
        let gross_pay_cents = if emp.compensation_type.eq_ignore_ascii_case("HOURLY") {
            ((emp.hourly_rate_cents as i128 * hours_h as i128) / 100) as i64
        } else {
            // Bi-weekly salary (annual / 26), scaled if hours differ from 80.00
            let biweekly = (emp.annual_salary_cents / 26).max(100);
            ((biweekly as i128 * hours_h as i128) / 8000) as i64
        }
        .max(100);

        let base_fed_bps = match emp.filing_status.as_str() {
            "MARRIED" => 1100i64,
            "HEAD_OF_HOUSEHOLD" => 1200i64,
            _ => 1400i64,
        };
        let eff_fed_bps = (base_fed_bps - (emp.allowances.clamp(0, 6) * 75)).max(500);
        let federal_withholding_cents = (gross_pay_cents * eff_fed_bps) / 10_000;
        let state_withholding_cents = (gross_pay_cents * 425) / 10_000; // 4.25% state income tax
        let employee_ss_cents = (gross_pay_cents * 620) / 10_000; // 6.20% OASDI
        let employee_medicare_cents = (gross_pay_cents * 145) / 10_000; // 1.45% Medicare
        let employer_taxes_cents =
            employee_ss_cents + employee_medicare_cents + ((gross_pay_cents * 80) / 10_000); // Employer FICA + FUTA/SUTA

        let total_withholdings = federal_withholding_cents
            + state_withholding_cents
            + employee_ss_cents
            + employee_medicare_cents;
        let net_pay_cents = (gross_pay_cents - total_withholdings).max(1);

        let expense_account_id = match input
            .expense_account_id
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            Some(id) => id.to_string(),
            None => self.resolve_or_create_system_account(
                "6000",
                "Wages & Payroll Expenses",
                AccountSubtype::Expense,
            )?,
        };

        let liability_account_id = match input
            .liability_account_id
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            Some(id) => id.to_string(),
            None => self.resolve_or_create_system_account(
                "2200",
                "Payroll Tax & Withholding Liabilities",
                AccountSubtype::OtherCurrentLiability,
            )?,
        };

        let check_number = self.next_doc_number("paychecks", "check_number", "PAY")?;
        let total_payroll_expense = gross_pay_cents + employer_taxes_cents;
        let total_liability_credit = total_withholdings + employer_taxes_cents;

        let je_memo = if input.memo.trim().is_empty() {
            format!(
                "Payroll Check {} — {} ({} to {})",
                check_number, emp.name, input.pay_period_start, input.pay_period_end
            )
        } else {
            format!(
                "Payroll Check {} — {} ({})",
                check_number,
                emp.name,
                input.memo.trim()
            )
        };

        let je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.pay_date.trim().to_string(),
            memo: je_memo,
            post_immediately: true,
            source_type: Some("PAYCHECK".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: expense_account_id.clone(),
                    description: format!(
                        "Gross Wages (${:.2}) + Employer Payroll Taxes (${:.2}) — {}",
                        gross_pay_cents as f64 / 100.0,
                        employer_taxes_cents as f64 / 100.0,
                        emp.name
                    ),
                    debit_cents: total_payroll_expense,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: input.bank_account_id.trim().to_string(),
                    description: format!("Net Paycheck {} — {}", check_number, emp.name),
                    debit_cents: 0,
                    credit_cents: net_pay_cents,
                },
                NewJournalLineInput {
                    account_id: liability_account_id.clone(),
                    description: format!(
                        "FIT/SIT/FICA/Medicare Withholdings + Employer Match — {}",
                        emp.name
                    ),
                    debit_cents: 0,
                    credit_cents: total_liability_credit,
                },
            ],
        })?;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO paychecks (
                    id, check_number, employee_id, employee_name,
                    pay_period_start, pay_period_end, pay_date,
                    hours_worked_hundredths, gross_pay_cents,
                    federal_withholding_cents, state_withholding_cents,
                    employee_ss_cents, employee_medicare_cents,
                    employer_taxes_cents, net_pay_cents,
                    bank_account_id, expense_account_id, liability_account_id,
                    journal_entry_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                params![
                    id,
                    check_number,
                    emp.id,
                    emp.name,
                    input.pay_period_start.trim(),
                    input.pay_period_end.trim(),
                    input.pay_date.trim(),
                    hours_h,
                    gross_pay_cents,
                    federal_withholding_cents,
                    state_withholding_cents,
                    employee_ss_cents,
                    employee_medicare_cents,
                    employer_taxes_cents,
                    net_pay_cents,
                    input.bank_account_id.trim(),
                    expense_account_id,
                    liability_account_id,
                    je.id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Self::record_audit(
            &self.sqlite,
            "PAYCHECK_CREATED",
            "PAYCHECK",
            &id,
            &format!(
                "Issued Paycheck {} to {} (Gross ${:.2}, Net ${:.2})",
                check_number,
                emp.name,
                gross_pay_cents as f64 / 100.0,
                net_pay_cents as f64 / 100.0
            ),
        )?;

        Ok(PaycheckRecord {
            id,
            check_number,
            employee_id: emp.id,
            employee_name: emp.name,
            pay_period_start: input.pay_period_start,
            pay_period_end: input.pay_period_end,
            pay_date: input.pay_date,
            hours_worked_hundredths: hours_h,
            gross_pay_cents,
            federal_withholding_cents,
            state_withholding_cents,
            employee_ss_cents,
            employee_medicare_cents,
            employer_taxes_cents,
            net_pay_cents,
            bank_account_id: input.bank_account_id,
            expense_account_id,
            liability_account_id,
            journal_entry_id: je.id,
            created_at: now,
        })
    }

    pub fn pay_payroll_liabilities(
        &mut self,
        input: PayPayrollLiabilitiesInput,
    ) -> LedgerResult<JournalEntry> {
        validate_iso_date(&input.payment_date)?;
        if input.amount_cents <= 0 {
            return Err(LedgerError::Validation(
                "Payroll liability payment amount must be greater than $0.00".to_string(),
            ));
        }

        let memo = if input.memo.trim().is_empty() {
            format!("Payroll Tax Deposit ({})", input.reference_number.trim())
        } else {
            format!(
                "Payroll Tax Deposit ({}) — {}",
                input.reference_number.trim(),
                input.memo.trim()
            )
        };

        self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.payment_date.trim().to_string(),
            memo,
            post_immediately: true,
            source_type: Some("PAYROLL_TAX_PAYMENT".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: input.liability_account_id.trim().to_string(),
                    description: "EFTPS / State Payroll Tax Remittance".to_string(),
                    debit_cents: input.amount_cents,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: input.bank_account_id.trim().to_string(),
                    description: format!("Ref {}", input.reference_number.trim()),
                    debit_cents: 0,
                    credit_cents: input.amount_cents,
                },
            ],
        })
    }

    pub fn get_payroll_summary_report(
        &mut self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<PayrollSummaryReport> {
        let _ = self.ensure_enterprise_sample_data_seeded();
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, check_number, employee_id, employee_name,
                        pay_period_start, pay_period_end, pay_date,
                        hours_worked_hundredths, gross_pay_cents,
                        federal_withholding_cents, state_withholding_cents,
                        employee_ss_cents, employee_medicare_cents,
                        employer_taxes_cents, net_pay_cents,
                        bank_account_id, expense_account_id, liability_account_id,
                        journal_entry_id, created_at
                 FROM paychecks
                 WHERE pay_date >= ?1 AND pay_date <= ?2
                 ORDER BY pay_date DESC, check_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![start_date, end_date], |r| {
                Ok(PaycheckRecord {
                    id: r.get(0)?,
                    check_number: r.get(1)?,
                    employee_id: r.get(2)?,
                    employee_name: r.get(3)?,
                    pay_period_start: r.get(4)?,
                    pay_period_end: r.get(5)?,
                    pay_date: r.get(6)?,
                    hours_worked_hundredths: r.get(7)?,
                    gross_pay_cents: r.get(8)?,
                    federal_withholding_cents: r.get(9)?,
                    state_withholding_cents: r.get(10)?,
                    employee_ss_cents: r.get(11)?,
                    employee_medicare_cents: r.get(12)?,
                    employer_taxes_cents: r.get(13)?,
                    net_pay_cents: r.get(14)?,
                    bank_account_id: r.get(15)?,
                    expense_account_id: r.get(16)?,
                    liability_account_id: r.get(17)?,
                    journal_entry_id: r.get(18)?,
                    created_at: r.get(19)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut paychecks = Vec::new();
        let mut total_gross_pay_cents = 0i64;
        let mut total_employee_withholdings_cents = 0i64;
        let mut total_employer_taxes_cents = 0i64;
        let mut total_net_pay_cents = 0i64;

        for row in rows {
            let p = row.map_err(|e| LedgerError::Storage(e.to_string()))?;
            total_gross_pay_cents += p.gross_pay_cents;
            total_employee_withholdings_cents += p.federal_withholding_cents
                + p.state_withholding_cents
                + p.employee_ss_cents
                + p.employee_medicare_cents;
            total_employer_taxes_cents += p.employer_taxes_cents;
            total_net_pay_cents += p.net_pay_cents;
            paychecks.push(p);
        }

        let current_payroll_liability_balance_cents = self
            .list_accounts_with_balances(true, Some(end_date))?
            .into_iter()
            .filter(|a| {
                a.account.code == "2200"
                    || a.account
                        .name
                        .to_lowercase()
                        .contains("payroll")
                        && a.account.account_type == AccountType::Liability
            })
            .map(|a| a.balance_cents)
            .sum();

        Ok(PayrollSummaryReport {
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            paychecks,
            total_gross_pay_cents,
            total_employee_withholdings_cents,
            total_employer_taxes_cents,
            total_net_pay_cents,
            current_payroll_liability_balance_cents,
        })
    }

    // =========================================================================
    // PHASE 13: Budgets & Budget vs. Actual Reporting
    // =========================================================================

    pub fn list_budget_targets(
        &mut self,
        fiscal_year: i32,
    ) -> LedgerResult<Vec<BudgetAccountTarget>> {
        let accounts = self.list_accounts_with_balances(true, None)?;
        let mut budget_map: HashMap<String, [i64; 12]> = HashMap::new();

        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT account_id, m01_cents, m02_cents, m03_cents, m04_cents,
                            m05_cents, m06_cents, m07_cents, m08_cents,
                            m09_cents, m10_cents, m11_cents, m12_cents
                     FROM account_budgets
                     WHERE fiscal_year = ?1",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            let rows = stmt
                .query_map(params![fiscal_year], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        [
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                            r.get(7)?,
                            r.get(8)?,
                            r.get(9)?,
                            r.get(10)?,
                            r.get(11)?,
                            r.get(12)?,
                        ],
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for r in rows {
                let (acc_id, months) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                budget_map.insert(acc_id, months);
            }
        }

        let mut targets = Vec::new();
        for awb in accounts {
            let acc = awb.account;
            if acc.account_type != AccountType::Revenue && acc.account_type != AccountType::Expense {
                continue;
            }
            let monthly_cents = budget_map.get(&acc.id).copied().unwrap_or([0i64; 12]);
            let annual_cents: i64 = monthly_cents.iter().sum();
            targets.push(BudgetAccountTarget {
                fiscal_year,
                account_id: acc.id,
                account_code: acc.code,
                account_name: acc.name,
                account_type: acc.account_type,
                account_subtype: acc.account_subtype,
                monthly_cents,
                annual_cents,
            });
        }
        Ok(targets)
    }

    pub fn upsert_budget_target(
        &mut self,
        input: UpsertBudgetTargetInput,
    ) -> LedgerResult<BudgetAccountTarget> {
        let annual_cents: i64 = input.monthly_cents.iter().sum();
        let m = input.monthly_cents;
        self.sqlite
            .execute(
                "INSERT INTO account_budgets (
                    fiscal_year, account_id,
                    m01_cents, m02_cents, m03_cents, m04_cents,
                    m05_cents, m06_cents, m07_cents, m08_cents,
                    m09_cents, m10_cents, m11_cents, m12_cents,
                    annual_cents
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                ON CONFLICT(fiscal_year, account_id) DO UPDATE SET
                    m01_cents = excluded.m01_cents,
                    m02_cents = excluded.m02_cents,
                    m03_cents = excluded.m03_cents,
                    m04_cents = excluded.m04_cents,
                    m05_cents = excluded.m05_cents,
                    m06_cents = excluded.m06_cents,
                    m07_cents = excluded.m07_cents,
                    m08_cents = excluded.m08_cents,
                    m09_cents = excluded.m09_cents,
                    m10_cents = excluded.m10_cents,
                    m11_cents = excluded.m11_cents,
                    m12_cents = excluded.m12_cents,
                    annual_cents = excluded.annual_cents",
                params![
                    input.fiscal_year,
                    input.account_id,
                    m[0],
                    m[1],
                    m[2],
                    m[3],
                    m[4],
                    m[5],
                    m[6],
                    m[7],
                    m[8],
                    m[9],
                    m[10],
                    m[11],
                    annual_cents
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_budget_targets(input.fiscal_year)?
            .into_iter()
            .find(|t| t.account_id == input.account_id)
            .ok_or_else(|| LedgerError::NotFound("Account not found for budget target".to_string()))
    }

    pub fn autofill_budget_from_actuals(
        &mut self,
        fiscal_year: i32,
        growth_bps: i64,
    ) -> LedgerResult<Vec<BudgetAccountTarget>> {
        let start_date = format!("{:04}-01-01", fiscal_year);
        let end_date = format!("{:04}-12-31", fiscal_year);
        let pnl = self.get_profit_and_loss(
            &start_date,
            &end_date,
            AccountingBasis::Accrual,
            ReportEngine::Sqlite,
        )?;

        let factor_num = 10_000 + growth_bps;
        let all_rows = pnl
            .income_rows
            .into_iter()
            .chain(pnl.cogs_rows)
            .chain(pnl.expense_rows)
            .chain(pnl.other_income_rows)
            .chain(pnl.other_expense_rows);

        for row in all_rows {
            let base_annual = if row.amount_cents.abs() > 0 {
                ((row.amount_cents.abs() as i128 * factor_num as i128) / 10_000) as i64
            } else {
                120_000 // $1,200/yr ($100/mo) baseline when account has no current-year activity
            };
            let per_month = (base_annual / 12).max(1_000);
            let _ = self.upsert_budget_target(UpsertBudgetTargetInput {
                fiscal_year,
                account_id: row.account_id,
                monthly_cents: [per_month; 12],
            })?;
        }

        self.list_budget_targets(fiscal_year)
    }

    pub fn get_budget_vs_actual_report(
        &mut self,
        fiscal_year: i32,
        start_date: &str,
        end_date: &str,
        engine: ReportEngine,
    ) -> LedgerResult<BudgetVsActualReport> {
        let t0 = Instant::now();
        let mut targets = self.list_budget_targets(fiscal_year)?;
        if targets.iter().all(|t| t.annual_cents == 0) {
            targets = self.autofill_budget_from_actuals(fiscal_year, 500)?; // default +5% target
        }

        let pnl =
            self.get_profit_and_loss(start_date, end_date, AccountingBasis::Accrual, engine)?;
        let mut actual_map: HashMap<String, i64> = HashMap::new();
        for r in pnl
            .income_rows
            .iter()
            .chain(pnl.cogs_rows.iter())
            .chain(pnl.expense_rows.iter())
            .chain(pnl.other_income_rows.iter())
            .chain(pnl.other_expense_rows.iter())
        {
            actual_map.insert(r.account_id.clone(), r.amount_cents);
        }

        // Determine month range spanned by start_date..=end_date (1..=12)
        let m_start = start_date
            .get(5..7)
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, 12);
        let m_end = end_date
            .get(5..7)
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(12)
            .clamp(m_start, 12);

        let mut income_rows = Vec::new();
        let mut expense_rows = Vec::new();
        let mut total_actual_income_cents = 0i64;
        let mut total_budget_income_cents = 0i64;
        let mut total_actual_expense_cents = 0i64;
        let mut total_budget_expense_cents = 0i64;

        for t in targets {
            let actual_cents = actual_map.get(&t.account_id).copied().unwrap_or(0);
            let budget_cents: i64 = t.monthly_cents[(m_start - 1)..m_end].iter().sum();
            if actual_cents == 0 && budget_cents == 0 {
                continue;
            }
            let variance_cents = actual_cents - budget_cents;
            let pct_of_budget_bps = if budget_cents != 0 {
                ((actual_cents as i128 * 10_000) / budget_cents as i128) as i64
            } else {
                10_000
            };
            let row = BudgetVsActualRow {
                account_id: t.account_id,
                account_code: t.account_code,
                account_name: t.account_name,
                account_type: t.account_type,
                actual_cents,
                budget_cents,
                variance_cents,
                pct_of_budget_bps,
            };
            if t.account_type == AccountType::Revenue {
                total_actual_income_cents += actual_cents;
                total_budget_income_cents += budget_cents;
                income_rows.push(row);
            } else {
                total_actual_expense_cents += actual_cents;
                total_budget_expense_cents += budget_cents;
                expense_rows.push(row);
            }
        }

        let actual_net_income_cents = total_actual_income_cents - total_actual_expense_cents;
        let budget_net_income_cents = total_budget_income_cents - total_budget_expense_cents;
        let variance_net_income_cents = actual_net_income_cents - budget_net_income_cents;
        let pct_of_budget_net_bps = if budget_net_income_cents != 0 {
            ((actual_net_income_cents as i128 * 10_000) / budget_net_income_cents.abs() as i128)
                as i64
        } else {
            10_000
        };

        Ok(BudgetVsActualReport {
            engine,
            fiscal_year,
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            execution_time_us: t0.elapsed().as_micros() as u64,
            income_rows,
            expense_rows,
            total_actual_income_cents,
            total_budget_income_cents,
            total_actual_expense_cents,
            total_budget_expense_cents,
            actual_net_income_cents,
            budget_net_income_cents,
            variance_net_income_cents,
            pct_of_budget_net_bps,
        })
    }

    // =========================================================================
    // PHASE 14: Sales Orders, BOM Assemblies & Partial PO Receiving
    // =========================================================================

    pub fn list_sales_orders(&mut self) -> LedgerResult<Vec<SalesOrder>> {
        let _ = self.ensure_enterprise_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT so.id, so.so_number, so.customer_id, so.customer_name,
                        so.so_date, so.ship_date, so.status, so.memo, so.customer_message,
                        so.subtotal_cents, so.tax_rate_bps, so.tax_cents, so.total_cents,
                        so.converted_invoice_id, inv.invoice_number, so.created_at
                 FROM sales_orders so
                 LEFT JOIN invoices inv ON inv.id = so.converted_invoice_id
                 ORDER BY so.so_date DESC, so.so_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(SalesOrder {
                    id: r.get(0)?,
                    so_number: r.get(1)?,
                    customer_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    so_date: r.get(4)?,
                    ship_date: r.get(5)?,
                    status: r.get(6)?,
                    memo: r.get(7)?,
                    customer_message: r.get(8)?,
                    subtotal_cents: r.get(9)?,
                    tax_rate_bps: r.get(10)?,
                    tax_cents: r.get(11)?,
                    total_cents: r.get(12)?,
                    converted_invoice_id: r.get(13)?,
                    converted_invoice_number: r.get(14)?,
                    created_at: r.get(15)?,
                    lines: Vec::new(),
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut orders = Vec::new();
        for r in rows {
            orders.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        let mut line_stmt = self
            .sqlite
            .prepare(
                "SELECT id, so_id, line_number, item_id, item_name, description,
                        quantity_ordered_hundredths, quantity_fulfilled_hundredths,
                        unit_price_cents, amount_cents, income_account_id, class_name, is_taxable
                 FROM sales_order_lines
                 WHERE so_id = ?1
                 ORDER BY line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        for so in &mut orders {
            let lrows = line_stmt
                .query_map(params![so.id], |r| {
                    Ok(SalesOrderLine {
                        id: r.get(0)?,
                        so_id: r.get(1)?,
                        line_number: r.get::<_, i64>(2)? as usize,
                        item_id: r.get(3)?,
                        item_name: r.get(4)?,
                        description: r.get(5)?,
                        quantity_ordered_hundredths: r.get(6)?,
                        quantity_fulfilled_hundredths: r.get(7)?,
                        unit_price_cents: r.get(8)?,
                        amount_cents: r.get(9)?,
                        income_account_id: r.get(10)?,
                        class_name: r.get(11)?,
                        is_taxable: r.get::<_, i64>(12)? != 0,
                    })
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            for lr in lrows {
                so.lines
                    .push(lr.map_err(|e| LedgerError::Storage(e.to_string()))?);
            }
        }

        Ok(orders)
    }

    pub fn create_sales_order(&mut self, input: NewSalesOrderInput) -> LedgerResult<SalesOrder> {
        validate_iso_date(&input.so_date)?;
        if input.lines.is_empty() {
            return Err(LedgerError::Validation(
                "Sales Order must contain at least one line item".to_string(),
            ));
        }

        let customer: (String, String) = self
            .sqlite
            .query_row(
                "SELECT id, name FROM customers WHERE id = ?1",
                params![input.customer_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Customer '{}' not found", input.customer_id))
            })?;

        let so_number = match input.so_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_doc_number("sales_orders", "so_number", "SO")?,
        };

        let default_income_id = self.resolve_or_create_system_account(
            "4000",
            "Service & Consulting Revenue",
            AccountSubtype::Income,
        )?;

        let mut subtotal_cents = 0i64;
        let mut taxable_subtotal_cents = 0i64;
        let mut resolved_lines = Vec::with_capacity(input.lines.len());

        for line in &input.lines {
            let amt = if line.amount_cents != 0 {
                line.amount_cents
            } else {
                ((line.quantity_hundredths.max(1) as i128 * line.unit_price_cents as i128) / 100)
                    as i64
            };
            subtotal_cents += amt;
            if line.is_taxable {
                taxable_subtotal_cents += amt;
            }
            let inc_id = line
                .income_account_id
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| default_income_id.clone());
            resolved_lines.push((line.clone(), amt, inc_id));
        }

        let tax_rate_bps = input.tax_rate_bps.max(0);
        let tax_cents = ((taxable_subtotal_cents as i128 * tax_rate_bps as i128) / 10_000) as i64;
        let total_cents = subtotal_cents + tax_cents;
        let so_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let ship_date = if input.ship_date.trim().is_empty() {
            input.so_date.trim().to_string()
        } else {
            input.ship_date.trim().to_string()
        };

        self.sqlite
            .execute(
                "INSERT INTO sales_orders (
                    id, so_number, customer_id, customer_name, so_date, ship_date,
                    status, memo, customer_message, subtotal_cents, tax_rate_bps,
                    tax_cents, total_cents, converted_invoice_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'OPEN', ?7, ?8, ?9, ?10, ?11, ?12, NULL, ?13)",
                params![
                    so_id,
                    so_number,
                    customer.0,
                    customer.1,
                    input.so_date.trim(),
                    ship_date,
                    input.memo.trim(),
                    input.customer_message.trim(),
                    subtotal_cents,
                    tax_rate_bps,
                    tax_cents,
                    total_cents,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        for (idx, (line, amt, inc_id)) in resolved_lines.iter().enumerate() {
            self.sqlite
                .execute(
                    "INSERT INTO sales_order_lines (
                        id, so_id, line_number, item_id, item_name, description,
                        quantity_ordered_hundredths, quantity_fulfilled_hundredths,
                        unit_price_cents, amount_cents, income_account_id, class_name, is_taxable
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        Uuid::new_v4().to_string(),
                        so_id,
                        (idx + 1) as i64,
                        line.item_id,
                        line.item_name.trim(),
                        line.description.trim(),
                        line.quantity_hundredths.max(100),
                        line.unit_price_cents,
                        amt,
                        inc_id,
                        line.class_name,
                        if line.is_taxable { 1 } else { 0 }
                    ],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        self.list_sales_orders()?
            .into_iter()
            .find(|s| s.id == so_id)
            .ok_or_else(|| LedgerError::NotFound("Sales Order missing after creation".to_string()))
    }

    pub fn fulfill_sales_order_to_invoice(
        &mut self,
        input: FulfillSalesOrderInput,
    ) -> LedgerResult<Invoice> {
        let so = self
            .list_sales_orders()?
            .into_iter()
            .find(|s| s.id == input.sales_order_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Sales Order '{}' not found", input.sales_order_id))
            })?;

        let spec_map: HashMap<usize, i64> = input
            .line_specs
            .unwrap_or_default()
            .into_iter()
            .map(|s| (s.line_number, s.quantity_to_fulfill_hundredths))
            .collect();

        let mut invoice_lines = Vec::new();
        let mut all_fulfilled = true;

        for l in &so.lines {
            let remaining =
                (l.quantity_ordered_hundredths - l.quantity_fulfilled_hundredths).max(0);
            let fulfill_qty = spec_map
                .get(&l.line_number)
                .copied()
                .unwrap_or(remaining)
                .clamp(0, remaining);

            let new_fulfilled = l.quantity_fulfilled_hundredths + fulfill_qty;
            if new_fulfilled < l.quantity_ordered_hundredths {
                all_fulfilled = false;
            }
            if fulfill_qty > 0 {
                let line_amt =
                    ((fulfill_qty as i128 * l.unit_price_cents as i128) / 100) as i64;
                invoice_lines.push(NewInvoiceLineInput {
                    item_id: l.item_id.clone(),
                    item_name: l.item_name.clone(),
                    description: l.description.clone(),
                    quantity_hundredths: fulfill_qty,
                    unit_price_cents: l.unit_price_cents,
                    amount_cents: line_amt.max(1),
                    income_account_id: Some(l.income_account_id.clone()),
                    class_name: l.class_name.clone(),
                    is_taxable: l.is_taxable,
                });
                let _ = self.sqlite.execute(
                    "UPDATE sales_order_lines
                     SET quantity_fulfilled_hundredths = ?1
                     WHERE id = ?2",
                    params![new_fulfilled, l.id],
                );
            }
        }

        if invoice_lines.is_empty() {
            return Err(LedgerError::Validation(
                "No remaining unfulfilled quantities selected on this Sales Order".to_string(),
            ));
        }

        let inv = self.create_invoice(NewInvoiceInput {
            invoice_number: None,
            customer_id: so.customer_id.clone(),
            invoice_date: input.invoice_date,
            due_date: input.due_date,
            terms: "Net 30".to_string(),
            ar_account_id: input.ar_account_id,
            memo: format!("Fulfilled from Sales Order {} — {}", so.so_number, so.memo),
            customer_message: so.customer_message,
            tax_rate_bps: so.tax_rate_bps,
            post_immediately: true,
            lines: invoice_lines,
        })?;

        let new_status = if all_fulfilled {
            "FULFILLED"
        } else {
            "PARTIAL"
        };
        self.sqlite
            .execute(
                "UPDATE sales_orders SET status = ?1, converted_invoice_id = ?2 WHERE id = ?3",
                params![new_status, inv.id, so.id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(inv)
    }

    pub fn get_item_bom(&mut self, assembly_item_id: &str) -> LedgerResult<Vec<BomComponent>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT b.id, b.assembly_item_id, b.component_item_id, i.name,
                        b.quantity_per_assembly, i.purchase_cost_cents,
                        COALESCE(s.quantity_on_hand, 0)
                 FROM item_bom_components b
                 JOIN items i ON i.id = b.component_item_id
                 LEFT JOIN inventory_item_stock s ON s.item_id = b.component_item_id
                 WHERE b.assembly_item_id = ?1
                 ORDER BY i.name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![assembly_item_id.trim()], |r| {
                let qty: i64 = r.get(4)?;
                let cost: i64 = r.get::<_, i64>(5)?.max(0);
                Ok(BomComponent {
                    id: r.get(0)?,
                    assembly_item_id: r.get(1)?,
                    component_item_id: r.get(2)?,
                    component_item_name: r.get(3)?,
                    quantity_per_assembly: qty,
                    unit_cost_cents: cost,
                    extended_cost_cents: qty * cost,
                    available_on_hand: r.get(6)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn save_item_bom(&mut self, input: SaveItemBomInput) -> LedgerResult<Vec<BomComponent>> {
        let asm_id = input.assembly_item_id.trim().to_string();
        self.sqlite
            .execute(
                "DELETE FROM item_bom_components WHERE assembly_item_id = ?1",
                params![asm_id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        for comp in &input.components {
            if comp.component_item_id.trim().is_empty() || comp.component_item_id.trim() == asm_id {
                continue;
            }
            self.sqlite
                .execute(
                    "INSERT INTO item_bom_components (id, assembly_item_id, component_item_id, quantity_per_assembly)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        Uuid::new_v4().to_string(),
                        asm_id,
                        comp.component_item_id.trim(),
                        comp.quantity_per_assembly.max(1)
                    ],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        let bom = self.get_item_bom(&asm_id)?;
        let rolled_up_cost: i64 = bom.iter().map(|c| c.extended_cost_cents).sum();
        if rolled_up_cost > 0 {
            let _ = self.sqlite.execute(
                "UPDATE items SET item_type = 'INVENTORY_ASSEMBLY', purchase_cost_cents = ?1 WHERE id = ?2",
                params![rolled_up_cost, asm_id],
            );
            let _ = self.sqlite.execute(
                "UPDATE inventory_item_stock SET average_cost_cents = ?1 WHERE item_id = ?2",
                params![rolled_up_cost, asm_id],
            );
        }

        Ok(bom)
    }

    pub fn list_assembly_builds(&mut self) -> LedgerResult<Vec<AssemblyBuildRecord>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, build_number, build_date, assembly_item_id, assembly_item_name,
                        quantity_built, unit_build_cost_cents, total_build_cost_cents, memo, created_at
                 FROM assembly_builds
                 ORDER BY build_date DESC, build_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(AssemblyBuildRecord {
                    id: r.get(0)?,
                    build_number: r.get(1)?,
                    build_date: r.get(2)?,
                    assembly_item_id: r.get(3)?,
                    assembly_item_name: r.get(4)?,
                    quantity_built: r.get(5)?,
                    unit_build_cost_cents: r.get(6)?,
                    total_build_cost_cents: r.get(7)?,
                    memo: r.get(8)?,
                    created_at: r.get(9)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn build_inventory_assembly(
        &mut self,
        input: BuildAssemblyInput,
    ) -> LedgerResult<AssemblyBuildRecord> {
        validate_iso_date(&input.build_date)?;
        let qty_to_build = input.quantity_to_build.max(1);
        let asm_id = input.assembly_item_id.trim();

        let (asm_name, fallback_cost): (String, i64) = self
            .sqlite
            .query_row(
                "SELECT name, purchase_cost_cents FROM items WHERE id = ?1",
                params![asm_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let bom = self.get_item_bom(asm_id)?;
        let unit_build_cost_cents = if bom.is_empty() {
            fallback_cost.max(100)
        } else {
            bom.iter().map(|c| c.extended_cost_cents).sum::<i64>().max(100)
        };
        let total_build_cost_cents = unit_build_cost_cents * qty_to_build;
        let now = Utc::now().to_rfc3339();

        // Deduct raw BOM components from stock
        for comp in &bom {
            let needed = comp.quantity_per_assembly * qty_to_build;
            let _ = self.sqlite.execute(
                "UPDATE inventory_item_stock
                 SET quantity_on_hand = MAX(0, quantity_on_hand - ?1), updated_at = ?2
                 WHERE item_id = ?3",
                params![needed, now, comp.component_item_id],
            );
        }

        // Increment finished assembly stock
        self.sqlite
            .execute(
                "INSERT INTO inventory_item_stock (item_id, quantity_on_hand, average_cost_cents, reorder_point, updated_at)
                 VALUES (?1, ?2, ?3, 5, ?4)
                 ON CONFLICT(item_id) DO UPDATE SET
                    quantity_on_hand = inventory_item_stock.quantity_on_hand + excluded.quantity_on_hand,
                    average_cost_cents = excluded.average_cost_cents,
                    updated_at = excluded.updated_at",
                params![asm_id, qty_to_build, unit_build_cost_cents, now],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let build_number = self.next_doc_number("assembly_builds", "build_number", "BLD")?;
        let id = Uuid::new_v4().to_string();

        self.sqlite
            .execute(
                "INSERT INTO assembly_builds (
                    id, build_number, build_date, assembly_item_id, assembly_item_name,
                    quantity_built, unit_build_cost_cents, total_build_cost_cents, memo, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    id,
                    build_number,
                    input.build_date.trim(),
                    asm_id,
                    asm_name,
                    qty_to_build,
                    unit_build_cost_cents,
                    total_build_cost_cents,
                    input.memo.trim(),
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(AssemblyBuildRecord {
            id,
            build_number,
            build_date: input.build_date,
            assembly_item_id: asm_id.to_string(),
            assembly_item_name: asm_name,
            quantity_built: qty_to_build,
            unit_build_cost_cents,
            total_build_cost_cents,
            memo: input.memo,
            created_at: now,
        })
    }

    pub fn receive_purchase_order_partial(
        &mut self,
        input: ReceivePurchaseOrderPartialInput,
    ) -> LedgerResult<VendorBill> {
        validate_iso_date(&input.bill_date)?;
        let po = self
            .list_purchase_orders()?
            .into_iter()
            .find(|p| p.id == input.po_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Purchase Order '{}' not found", input.po_id))
            })?;

        let spec_map: HashMap<usize, i64> = input
            .line_specs
            .into_iter()
            .map(|s| (s.line_number, s.quantity_to_receive))
            .collect();

        let mut bill_lines = Vec::new();
        let mut all_received = true;
        let now = Utc::now().to_rfc3339();

        for l in &po.lines {
            let rem = (l.quantity - l.quantity_received).max(0);
            let recv_qty = spec_map
                .get(&l.line_number)
                .copied()
                .unwrap_or(rem)
                .clamp(0, rem);
            let new_recv = l.quantity_received + recv_qty;
            if new_recv < l.quantity {
                all_received = false;
            }
            if recv_qty > 0 {
                let amt_c = (recv_qty * l.unit_cost_cents).max(1);
                bill_lines.push(NewVendorBillLineInput {
                    expense_account_id: l.expense_account_id.clone(),
                    item_id: l.item_id.clone(),
                    item_name: l.item_name.clone(),
                    description: format!(
                        "{} (Received {} of {} ordered on {})",
                        l.description, recv_qty, l.quantity, po.po_number
                    ),
                    amount_cents: amt_c,
                    customer_job_id: l.customer_job_id.clone(),
                    is_billable: l.customer_job_id.is_some(),
                    class_name: l.class_name.clone(),
                });
                let _ = self.sqlite.execute(
                    "UPDATE purchase_order_lines SET quantity_received = ?1 WHERE id = ?2",
                    params![new_recv, l.id],
                );
                if let Some(ref item_id) = l.item_id {
                    let _ = self.sqlite.execute(
                        "UPDATE inventory_item_stock
                         SET quantity_on_hand = quantity_on_hand + ?1, updated_at = ?2
                         WHERE item_id = ?3",
                        params![recv_qty, now, item_id],
                    );
                }
            }
        }

        if bill_lines.is_empty() {
            return Err(LedgerError::Validation(
                "No remaining unreceived quantities selected on this Purchase Order".to_string(),
            ));
        }

        let bill = self.create_vendor_bill(NewVendorBillInput {
            bill_number: None,
            vendor_id: po.vendor_id.clone(),
            ref_no: po.po_number.clone(),
            bill_date: input.bill_date,
            due_date: input.due_date,
            terms: "Net 30".to_string(),
            ap_account_id: input.ap_account_id,
            memo: format!("Shipment received against Purchase Order {}", po.po_number),
            lines: bill_lines,
        })?;

        let new_status = if all_received { "RECEIVED" } else { "PARTIAL" };
        self.sqlite
            .execute(
                "UPDATE purchase_orders SET status = ?1, converted_bill_id = ?2 WHERE id = ?3",
                params![new_status, bill.id, po.id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(bill)
    }

    // =========================================================================
    // PHASE 15: Customer Billing Statements, Finance Charges, Progress Invoicing & Price Levels
    // =========================================================================

    pub fn get_customer_statement(
        &mut self,
        customer_id: &str,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<CustomerStatementReport> {
        validate_iso_date(start_date)?;
        validate_iso_date(end_date)?;

        let cust = self
            .list_customers()?
            .into_iter()
            .find(|c| c.id == customer_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Customer '{}' not found", customer_id))
            })?;

        let invoices = self.list_invoices(Some(&cust.id), None)?;
        let payments = self.list_customer_payments(false)?;
        let credits = self.list_credit_memos()?;

        let mut opening_balance_cents = 0i64;
        let mut raw_events: Vec<(String, String, String, String, i64, i64)> = Vec::new();

        for inv in invoices
            .iter()
            .filter(|i| i.status != ledger_core::InvoiceStatus::Voided)
        {
            if inv.invoice_date.as_str() < start_date {
                opening_balance_cents += inv.total_cents;
            } else if inv.invoice_date.as_str() <= end_date {
                raw_events.push((
                    inv.invoice_date.clone(),
                    "INVOICE".to_string(),
                    inv.invoice_number.clone(),
                    if inv.memo.is_empty() {
                        format!("Invoice {} (Due {})", inv.invoice_number, inv.due_date)
                    } else {
                        inv.memo.clone()
                    },
                    inv.total_cents,
                    0,
                ));
            }
        }

        for pmt in payments.iter().filter(|p| p.customer_id == cust.id) {
            if pmt.payment_date.as_str() < start_date {
                opening_balance_cents -= pmt.total_amount_cents;
            } else if pmt.payment_date.as_str() <= end_date {
                raw_events.push((
                    pmt.payment_date.clone(),
                    "PAYMENT".to_string(),
                    pmt.payment_number.clone(),
                    format!("Payment ({}) — {}", pmt.payment_method, pmt.reference_number),
                    0,
                    pmt.total_amount_cents,
                ));
            }
        }

        for cm in credits.iter().filter(|c| c.customer_id == cust.id) {
            if cm.credit_date.as_str() < start_date {
                opening_balance_cents -= cm.total_cents;
            } else if cm.credit_date.as_str() <= end_date {
                raw_events.push((
                    cm.credit_date.clone(),
                    "CREDIT MEMO".to_string(),
                    cm.credit_memo_number.clone(),
                    cm.memo.clone(),
                    0,
                    cm.total_cents,
                ));
            }
        }

        raw_events.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.2.cmp(&b.2)));

        let mut running_balance_cents = opening_balance_cents;
        let mut total_charges_cents = 0i64;
        let mut total_credits_cents = 0i64;
        let mut lines = Vec::with_capacity(raw_events.len());

        for (date, doc_type, doc_number, description, charge_cents, credit_cents) in raw_events {
            running_balance_cents += charge_cents - credit_cents;
            total_charges_cents += charge_cents;
            total_credits_cents += credit_cents;
            lines.push(CustomerStatementLine {
                date,
                doc_type,
                doc_number,
                description,
                charge_cents,
                credit_cents,
                running_balance_cents,
            });
        }

        let aging = self.get_ar_aging_report(end_date, ReportEngine::Sqlite)?;
        let cust_aging = aging
            .customer_rows
            .into_iter()
            .find(|r| r.customer_id == cust.id);

        Ok(CustomerStatementReport {
            customer_id: cust.id,
            customer_name: cust.name,
            company_name: cust.company_name,
            billing_address: cust.billing_address,
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            opening_balance_cents,
            lines,
            total_charges_cents,
            total_credits_cents,
            ending_balance_cents: running_balance_cents,
            current_cents: cust_aging.as_ref().map(|a| a.current_cents).unwrap_or(0),
            days_1_30_cents: cust_aging.as_ref().map(|a| a.days_1_30_cents).unwrap_or(0),
            days_31_60_cents: cust_aging.as_ref().map(|a| a.days_31_60_cents).unwrap_or(0),
            days_61_90_cents: cust_aging.as_ref().map(|a| a.days_61_90_cents).unwrap_or(0),
            over_90_cents: cust_aging.as_ref().map(|a| a.over_90_cents).unwrap_or(0),
        })
    }

    pub fn assess_finance_charges(
        &mut self,
        input: AssessFinanceChargeInput,
    ) -> LedgerResult<Vec<Invoice>> {
        validate_iso_date(&input.as_of_date)?;
        let aging = self.get_ar_aging_report(&input.as_of_date, ReportEngine::Sqlite)?;
        let annual_bps = input.annual_rate_bps.max(100);
        let min_charge = input.min_charge_cents.max(100);

        let income_acc_id = match input
            .income_account_id
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            Some(id) => id.to_string(),
            None => self.resolve_or_create_system_account(
                "4900",
                "Finance Charge & Late Fee Income",
                AccountSubtype::OtherIncome,
            )?,
        };

        let mut created = Vec::new();
        for crow in &aging.customer_rows {
            let overdue_cents = crow.days_1_30_cents
                + crow.days_31_60_cents
                + crow.days_61_90_cents
                + crow.over_90_cents;
            if overdue_cents <= 0 {
                continue;
            }
            // 30-day monthly periodic rate = annual_bps / 12
            let calc_charge = ((overdue_cents as i128 * annual_bps as i128) / (10_000 * 12)) as i64;
            let charge_cents = calc_charge.max(min_charge);
            let inv = self.create_invoice(NewInvoiceInput {
                invoice_number: None,
                customer_id: crow.customer_id.clone(),
                invoice_date: input.as_of_date.clone(),
                due_date: input.as_of_date.clone(),
                terms: "Due on Receipt".to_string(),
                ar_account_id: input.ar_account_id.clone(),
                memo: format!(
                    "Overdue Finance Charge ({:.2}% APR on ${:.2} past due)",
                    annual_bps as f64 / 100.0,
                    overdue_cents as f64 / 100.0
                ),
                customer_message: "Finance charge assessed on past-due balance.".to_string(),
                tax_rate_bps: 0,
                post_immediately: true,
                lines: vec![NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Finance Charge".to_string(),
                    description: format!(
                        "Monthly late payment finance charge on overdue balance of ${:.2}",
                        overdue_cents as f64 / 100.0
                    ),
                    quantity_hundredths: 100,
                    unit_price_cents: charge_cents,
                    amount_cents: charge_cents,
                    income_account_id: Some(income_acc_id.clone()),
                    class_name: None,
                    is_taxable: false,
                }],
            })?;
            created.push(inv);
        }

        Ok(created)
    }

    pub fn convert_estimate_progress_to_invoice(
        &mut self,
        input: ProgressInvoiceEstimateInput,
    ) -> LedgerResult<Invoice> {
        validate_iso_date(&input.invoice_date)?;
        let pct_bps = input.percentage_bps.clamp(100, 10_000);

        let est = self
            .list_estimates()?
            .into_iter()
            .find(|e| e.id == input.estimate_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Estimate '{}' not found", input.estimate_id))
            })?;

        let mut inv_lines = Vec::with_capacity(est.lines.len());
        for l in &est.lines {
            let prog_amt = ((l.amount_cents as i128 * pct_bps as i128) / 10_000).max(1) as i64;
            let prog_qty =
                ((l.quantity_hundredths as i128 * pct_bps as i128) / 10_000).max(1) as i64;
            inv_lines.push(NewInvoiceLineInput {
                item_id: l.item_id.clone(),
                item_name: l.item_name.clone(),
                description: format!(
                    "{} ({:.1}% Progress Billing on {})",
                    l.description,
                    pct_bps as f64 / 100.0,
                    est.estimate_number
                ),
                quantity_hundredths: prog_qty,
                unit_price_cents: l.unit_price_cents,
                amount_cents: prog_amt,
                income_account_id: Some(l.income_account_id.clone()),
                class_name: l.class_name.clone(),
                is_taxable: l.is_taxable,
            });
        }

        let inv = self.create_invoice(NewInvoiceInput {
            invoice_number: None,
            customer_id: est.customer_id.clone(),
            invoice_date: input.invoice_date,
            due_date: input.due_date,
            terms: "Net 15".to_string(),
            ar_account_id: input.ar_account_id,
            memo: format!(
                "Progress Invoice ({:.1}%) from Estimate {} — {}",
                pct_bps as f64 / 100.0,
                est.estimate_number,
                est.memo
            ),
            customer_message: est.customer_message,
            tax_rate_bps: est.tax_rate_bps,
            post_immediately: true,
            lines: inv_lines,
        })?;

        let new_status = if pct_bps >= 10_000 {
            "CONVERTED"
        } else {
            "ACCEPTED"
        };
        let _ = self.sqlite.execute(
            "UPDATE estimates SET status = ?1, converted_invoice_id = ?2 WHERE id = ?3",
            params![new_status, inv.id, est.id],
        );

        Ok(inv)
    }

    pub fn list_price_levels(&mut self) -> LedgerResult<Vec<PriceLevel>> {
        let _ = self.ensure_enterprise_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, level_type, adjustment_bps, is_active, created_at
                 FROM price_levels
                 ORDER BY adjustment_bps DESC, name ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(PriceLevel {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    level_type: r.get(2)?,
                    adjustment_bps: r.get(3)?,
                    is_active: r.get::<_, i64>(4)? != 0,
                    created_at: r.get(5)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_price_level(&mut self, input: UpsertPriceLevelInput) -> LedgerResult<PriceLevel> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(LedgerError::Validation(
                "Price Level name cannot be empty".to_string(),
            ));
        }
        let now = Utc::now().to_rfc3339();
        let id = input
            .id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        self.sqlite
            .execute(
                "INSERT INTO price_levels (id, name, level_type, adjustment_bps, is_active, created_at)
                 VALUES (?1, ?2, 'FIXED_PCT', ?3, 1, ?4)
                 ON CONFLICT(name) DO UPDATE SET adjustment_bps = excluded.adjustment_bps",
                params![id, name, input.adjustment_bps.clamp(-9000, 20000), now],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_price_levels()?
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(&name))
            .ok_or_else(|| LedgerError::NotFound("Price Level missing after upsert".to_string()))
    }

    // =========================================================================
    // PHASE 16: Fixed Asset Manager & Multi-Currency Exchange Rates
    // =========================================================================

    pub fn list_fixed_assets(&mut self) -> LedgerResult<Vec<FixedAsset>> {
        let _ = self.ensure_enterprise_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, asset_number, name, category, purchase_date,
                        purchase_cost_cents, salvage_value_cents, useful_life_months,
                        depreciation_method, accumulated_depreciation_cents,
                        asset_account_id, accum_depr_account_id, depr_expense_account_id,
                        last_depreciation_date, created_at
                 FROM fixed_assets
                 ORDER BY asset_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                let cost: i64 = r.get(5)?;
                let accum: i64 = r.get(9)?;
                Ok(FixedAsset {
                    id: r.get(0)?,
                    asset_number: r.get(1)?,
                    name: r.get(2)?,
                    category: r.get(3)?,
                    purchase_date: r.get(4)?,
                    purchase_cost_cents: cost,
                    salvage_value_cents: r.get(6)?,
                    useful_life_months: r.get(7)?,
                    depreciation_method: r.get(8)?,
                    accumulated_depreciation_cents: accum,
                    net_book_value_cents: (cost - accum).max(0),
                    asset_account_id: r.get(10)?,
                    accum_depr_account_id: r.get(11)?,
                    depr_expense_account_id: r.get(12)?,
                    last_depreciation_date: r.get(13)?,
                    created_at: r.get(14)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_fixed_asset(&mut self, input: NewFixedAssetInput) -> LedgerResult<FixedAsset> {
        validate_iso_date(&input.purchase_date)?;
        if input.name.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Fixed Asset name cannot be empty".to_string(),
            ));
        }
        let asset_acc_id = match input
            .asset_account_id
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            Some(id) => id.to_string(),
            None => self.resolve_or_create_system_account(
                "1510",
                "Machinery, Equipment & Lab Systems",
                AccountSubtype::FixedAsset,
            )?,
        };
        let accum_acc_id = match input
            .accum_depr_account_id
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            Some(id) => id.to_string(),
            None => self.resolve_or_create_system_account(
                "1590",
                "Accumulated Depreciation",
                AccountSubtype::FixedAsset,
            )?,
        };
        let depr_exp_id = match input
            .depr_expense_account_id
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            Some(id) => id.to_string(),
            None => self.resolve_or_create_system_account(
                "6850",
                "Depreciation Expense",
                AccountSubtype::Expense,
            )?,
        };

        let asset_number = match input.asset_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_doc_number("fixed_assets", "asset_number", "FA")?,
        };
        let id = input
            .id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();

        self.sqlite
            .execute(
                "INSERT INTO fixed_assets (
                    id, asset_number, name, category, purchase_date,
                    purchase_cost_cents, salvage_value_cents, useful_life_months,
                    depreciation_method, accumulated_depreciation_cents,
                    asset_account_id, accum_depr_account_id, depr_expense_account_id,
                    last_depreciation_date, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10, ?11, ?12, NULL, ?13)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    category = excluded.category,
                    purchase_date = excluded.purchase_date,
                    purchase_cost_cents = excluded.purchase_cost_cents,
                    salvage_value_cents = excluded.salvage_value_cents,
                    useful_life_months = excluded.useful_life_months,
                    depreciation_method = excluded.depreciation_method",
                params![
                    id,
                    asset_number,
                    input.name.trim(),
                    input.category.trim(),
                    input.purchase_date.trim(),
                    input.purchase_cost_cents.max(100),
                    input.salvage_value_cents.max(0),
                    input.useful_life_months.max(12),
                    input.depreciation_method.trim(),
                    asset_acc_id,
                    accum_acc_id,
                    depr_exp_id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_fixed_assets()?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(|| LedgerError::NotFound("Fixed Asset missing after upsert".to_string()))
    }

    pub fn record_fixed_asset_depreciation(
        &mut self,
        input: RecordDepreciationInput,
    ) -> LedgerResult<FixedAsset> {
        validate_iso_date(&input.depreciation_date)?;
        let asset = self
            .list_fixed_assets()?
            .into_iter()
            .find(|a| a.id == input.asset_id.trim())
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Fixed Asset '{}' not found", input.asset_id))
            })?;

        let depreciable_base =
            (asset.purchase_cost_cents - asset.salvage_value_cents).max(0);
        let remaining_depreciable =
            (depreciable_base - asset.accumulated_depreciation_cents).max(0);
        if remaining_depreciable <= 0 {
            return Err(LedgerError::Validation(format!(
                "Fixed Asset {} ({}) is already fully depreciated to salvage value",
                asset.asset_number, asset.name
            )));
        }

        let months = input.months_to_depreciate.clamp(1, 120);
        let monthly_depr = if asset.depreciation_method.eq_ignore_ascii_case("DOUBLE_DECLINING") {
            ((asset.net_book_value_cents * 2) / asset.useful_life_months.max(12)).max(100)
        } else {
            (depreciable_base / asset.useful_life_months.max(12)).max(100)
        };
        let depr_amount = (monthly_depr * months).min(remaining_depreciable);

        let memo = if input.memo.trim().is_empty() {
            format!(
                "Depreciation ({} mos {}) — {} ({})",
                months, asset.depreciation_method, asset.name, asset.asset_number
            )
        } else {
            input.memo.trim().to_string()
        };

        let _je = self.create_journal_entry(NewJournalEntryInput {
            entry_number: None,
            entry_date: input.depreciation_date.trim().to_string(),
            memo,
            post_immediately: true,
            source_type: Some("FIXED_ASSET_DEPRECIATION".to_string()),
            lines: vec![
                NewJournalLineInput {
                    account_id: asset.depr_expense_account_id.clone(),
                    description: format!("Depreciation Expense — {}", asset.name),
                    debit_cents: depr_amount,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: asset.accum_depr_account_id.clone(),
                    description: format!("Accumulated Depreciation — {}", asset.name),
                    debit_cents: 0,
                    credit_cents: depr_amount,
                },
            ],
        })?;

        let new_accum = asset.accumulated_depreciation_cents + depr_amount;
        self.sqlite
            .execute(
                "UPDATE fixed_assets
                 SET accumulated_depreciation_cents = ?1, last_depreciation_date = ?2
                 WHERE id = ?3",
                params![new_accum, input.depreciation_date.trim(), asset.id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_fixed_assets()?
            .into_iter()
            .find(|a| a.id == asset.id)
            .ok_or_else(|| LedgerError::NotFound("Fixed Asset missing after depreciation".to_string()))
    }

    pub fn list_currency_rates(&mut self) -> LedgerResult<Vec<CurrencyExchangeRate>> {
        let _ = self.ensure_enterprise_sample_data_seeded();

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT currency_code, currency_name, symbol, rate_to_usd_micros, updated_at
                 FROM currency_rates
                 ORDER BY CASE WHEN currency_code = 'USD' THEN 0 ELSE 1 END, currency_code ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(CurrencyExchangeRate {
                    currency_code: r.get(0)?,
                    currency_name: r.get(1)?,
                    symbol: r.get(2)?,
                    rate_to_usd_micros: r.get(3)?,
                    updated_at: r.get(4)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_currency_rate(
        &mut self,
        input: UpsertCurrencyRateInput,
    ) -> LedgerResult<CurrencyExchangeRate> {
        let code = input.currency_code.trim().to_uppercase();
        if code.len() != 3 {
            return Err(LedgerError::Validation(
                "Currency code must be a 3-letter ISO code (e.g. CAD, EUR, GBP)".to_string(),
            ));
        }
        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "INSERT INTO currency_rates (currency_code, currency_name, symbol, rate_to_usd_micros, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(currency_code) DO UPDATE SET
                    currency_name = excluded.currency_name,
                    symbol = excluded.symbol,
                    rate_to_usd_micros = excluded.rate_to_usd_micros,
                    updated_at = excluded.updated_at",
                params![
                    code,
                    input.currency_name.trim(),
                    input.symbol.trim(),
                    input.rate_to_usd_micros.max(100),
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.list_currency_rates()?
            .into_iter()
            .find(|c| c.currency_code == code)
            .ok_or_else(|| LedgerError::NotFound("Currency missing after upsert".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InitCompanyInput;
    use ledger_core::{
        BomComponentInput, ChartTemplate, FulfillSalesOrderLineSpec, NewCatalogItemInput,
        NewPurchaseOrderInput, NewPurchaseOrderLineInput, ReceivePurchaseOrderLineSpec,
    };

    #[test]
    fn test_phases_12_to_16_full_quickbooks_enterprise_parity() {
        let mut store = LedgerStorage::open_in_memory().expect("open in-memory");
        store
            .init_company(InitCompanyInput {
                name: "Enterprise Parity Dental & Medical Supply".to_string(),
                legal_name: "Enterprise Parity Dental & Medical Supply Inc.".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .expect("init company");

        let bank_id = store
            .list_accounts_with_balances(false, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.code == "1000")
            .unwrap()
            .account
            .id;

        // 1. Phase 12: Employees & Payroll Center
        let emps = store.list_employees().unwrap();
        assert!(emps.len() >= 3);
        let paycheck = store
            .run_employee_payroll(RunPayrollInput {
                employee_id: emps[0].id.clone(),
                pay_period_start: "2026-11-01".to_string(),
                pay_period_end: "2026-11-15".to_string(),
                pay_date: "2026-11-16".to_string(),
                hours_worked_hundredths: 8000,
                bank_account_id: bank_id.clone(),
                expense_account_id: None,
                liability_account_id: None,
                memo: "Bi-weekly November payroll".to_string(),
            })
            .unwrap();
        assert!(paycheck.gross_pay_cents > paycheck.net_pay_cents);
        assert!(paycheck.employer_taxes_cents > 0);

        let payroll_rep = store
            .get_payroll_summary_report("2026-01-01", "2026-12-31")
            .unwrap();
        assert_eq!(payroll_rep.paychecks.len(), 1);
        assert!(payroll_rep.current_payroll_liability_balance_cents > 0);

        // 2. Phase 13: Budgets & Budget vs. Actual Report
        let bva = store
            .get_budget_vs_actual_report(2026, "2026-01-01", "2026-12-31", ReportEngine::DuckDb)
            .unwrap();
        assert!(!bva.income_rows.is_empty());
        assert!(bva.total_budget_income_cents > 0);

        // 3. Phase 14: Sales Orders, BOM Assemblies & Partial PO Receiving
        let orders = store.list_sales_orders().unwrap();
        assert!(!orders.is_empty());
        let fulfilled_inv = store
            .fulfill_sales_order_to_invoice(FulfillSalesOrderInput {
                sales_order_id: orders[0].id.clone(),
                invoice_date: "2026-11-10".to_string(),
                due_date: "2026-12-10".to_string(),
                ar_account_id: None,
                line_specs: Some(vec![FulfillSalesOrderLineSpec {
                    line_number: 1,
                    quantity_to_fulfill_hundredths: 200, // Partial 2 of 4 units
                }]),
            })
            .unwrap();
        assert!(fulfilled_inv.total_cents > 0);
        let updated_so = store
            .list_sales_orders()
            .unwrap()
            .into_iter()
            .find(|s| s.id == orders[0].id)
            .unwrap();
        assert_eq!(updated_so.status, "PARTIAL");

        // BOM Assembly build
        let comp_item = store
            .create_catalog_item(NewCatalogItemInput {
                id: None,
                name: "SYR-100 — Composite Syringe Barrel".to_string(),
                item_type: "INVENTORY".to_string(),
                description: "Raw syringe component".to_string(),
                sales_price_cents: 1800,
                purchase_cost_cents: 900,
                income_account_id: None,
                expense_account_id: None,
                asset_account_id: None,
                quantity_on_hand: Some(50),
                reorder_point: Some(10),
                is_taxable: true,
            })
            .unwrap();
        let asm_item = store
            .create_catalog_item(NewCatalogItemInput {
                id: None,
                name: "KIT-500 — Complete Restorative Kit Assembly".to_string(),
                item_type: "INVENTORY_ASSEMBLY".to_string(),
                description: "Finished surgical restorative kit".to_string(),
                sales_price_cents: 9500,
                purchase_cost_cents: 2700,
                income_account_id: None,
                expense_account_id: None,
                asset_account_id: None,
                quantity_on_hand: Some(2),
                reorder_point: Some(5),
                is_taxable: true,
            })
            .unwrap();
        let bom = store
            .save_item_bom(SaveItemBomInput {
                assembly_item_id: asm_item.id.clone(),
                components: vec![BomComponentInput {
                    component_item_id: comp_item.id.clone(),
                    quantity_per_assembly: 3,
                }],
            })
            .unwrap();
        assert_eq!(bom.len(), 1);
        assert_eq!(bom[0].extended_cost_cents, 2700);

        let build_rec = store
            .build_inventory_assembly(BuildAssemblyInput {
                assembly_item_id: asm_item.id.clone(),
                quantity_to_build: 4,
                build_date: "2026-11-12".to_string(),
                memo: "Build 4 kits for Q4 stock".to_string(),
            })
            .unwrap();
        assert_eq!(build_rec.quantity_built, 4);

        // Partial PO receiving
        let vend_id = store.list_vendors().unwrap()[0].id.clone();
        let po = store
            .create_purchase_order(NewPurchaseOrderInput {
                po_number: Some("PO-PARTIAL-1".to_string()),
                vendor_id: vend_id,
                po_date: "2026-11-01".to_string(),
                expected_date: "2026-11-15".to_string(),
                memo: "Split shipment PO".to_string(),
                lines: vec![NewPurchaseOrderLineInput {
                    expense_account_id: String::new(),
                    item_id: Some(comp_item.id.clone()),
                    item_name: Some(comp_item.name.clone()),
                    description: "Syringe barrels batch".to_string(),
                    quantity: 10,
                    unit_cost_cents: 900,
                    amount_cents: 9000,
                    customer_job_id: None,
                    class_name: None,
                }],
            })
            .unwrap();
        let partial_bill = store
            .receive_purchase_order_partial(ReceivePurchaseOrderPartialInput {
                po_id: po.id.clone(),
                bill_date: "2026-11-08".to_string(),
                due_date: "2026-12-08".to_string(),
                ap_account_id: None,
                line_specs: vec![ReceivePurchaseOrderLineSpec {
                    line_number: 1,
                    quantity_to_receive: 6,
                }],
            })
            .unwrap();
        assert_eq!(partial_bill.total_cents, 5400);

        // 4. Phase 15: Customer Statement, Progress Invoicing & Price Levels
        let cust_id = store.list_customers().unwrap()[0].id.clone();
        let stmt_rep = store
            .get_customer_statement(&cust_id, "2026-01-01", "2026-12-31")
            .unwrap();
        assert!(!stmt_rep.lines.is_empty());

        let ests = store.list_estimates().unwrap();
        let prog_inv = store
            .convert_estimate_progress_to_invoice(ProgressInvoiceEstimateInput {
                estimate_id: ests[0].id.clone(),
                percentage_bps: 5000, // 50% milestone
                invoice_date: "2026-11-14".to_string(),
                due_date: "2026-12-14".to_string(),
                ar_account_id: None,
            })
            .unwrap();
        assert_eq!(prog_inv.total_cents, ests[0].total_cents / 2);

        let pls = store.list_price_levels().unwrap();
        assert!(pls.len() >= 4);

        // 5. Phase 16: Fixed Asset Depreciation & Multi-Currency
        let assets = store.list_fixed_assets().unwrap();
        assert!(assets.len() >= 2);
        let depr_asset = store
            .record_fixed_asset_depreciation(RecordDepreciationInput {
                asset_id: assets[0].id.clone(),
                depreciation_date: "2026-11-30".to_string(),
                months_to_depreciate: 1,
                memo: "November monthly straight-line depreciation".to_string(),
            })
            .unwrap();
        assert!(depr_asset.accumulated_depreciation_cents > 0);

        let fx = store.list_currency_rates().unwrap();
        assert!(fx.len() >= 5);

        // Verify Trial Balance remains 100% balanced across both SQLite and DuckDB!
        let tb_sql = store
            .get_trial_balance("2026-12-31", ReportEngine::Sqlite)
            .unwrap();
        let tb_duck = store
            .get_trial_balance("2026-12-31", ReportEngine::DuckDb)
            .unwrap();
        assert!(tb_sql.is_balanced);
        assert_eq!(tb_sql.rows, tb_duck.rows);
    }
}
