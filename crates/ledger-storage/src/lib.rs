pub mod accountant_repo;
pub mod analytics_suite;
pub mod ap_repo;
pub mod ar_repo;
pub mod automation_repo;
pub mod bank_sync;
pub mod banking_repo;
pub mod commercial_repo;
pub mod dashboard_repo;
pub mod enterprise_parity;
pub mod enterprise_repo;
pub mod entities_repo;
pub mod extended_reports;
pub mod forms_repo;
pub mod internal_archive;
pub mod invoicing_automation;
pub mod llm_agent;
pub mod operations_repo;
pub mod parity_workflows;
pub mod personal_power_repo;
pub mod personal_ux_suite;
pub mod qb_accounting_workflows;
pub mod qb_centers_cleanup;
pub mod qb_contractor_jobs;
pub mod qb_enterprise_controls;
pub mod qb_enterprise_inv_rbac;
pub mod qb_export;
pub mod qb_inventory_fulfillment;
pub mod qb_payroll_loans;
pub mod qb_payroll_timesheets;
pub mod qb_roundtrip;
pub mod qb_xlsx_zip;
pub mod qbb_crypto;
pub mod qbo_sync;
pub mod qbx;
pub mod scanner_repo;
pub mod schema;
pub mod security_backups_auth;
pub mod statements;
pub mod tax_cpa_repo;
pub mod tax_nexus_binder;

pub use automation_repo::{
    check_github_latest_release, is_backup_due, AppUpdateStatus, BackupScheduleConfig,
    SaveBackupScheduleInput,
};
pub use internal_archive::{
    LedgerArchiveImportResult, LedgerArchivePreview, LedgerExportFilter,
};
pub use invoicing_automation::{
    AutomationBatchItemPreview, AutomationBatchRunResult, AutomationRunHistoryEntry,
    AutomationRunnerSettings, InvoiceBrandTemplate, PaymentLinkSettings, RecurringBillingSchedule,
    ResolvedInvoicePayLink, UpsertRecurringBillingScheduleInput,
};
pub use llm_agent::{
    build_followup_tool_call, execute_prepared_connection_test, execute_prepared_list_llm_models,
    execute_prepared_llm_call, execute_prepared_llm_call_streaming, extract_agent_tool_call,
    extract_pdf_text_preview, is_local_endpoint_url, parse_provider_models_response,
    parse_sse_stream_delta, redact_pii, AgentChatAttachment, AgentChatInput, AgentChatResponse,
    AgentCustomPrompt, AgentMessageRecord, AgentProposal, AgentSessionSummary, ListLlmModelsInput,
    ListLlmModelsResult, LlmConnectionTestResult, LlmModelOption, LlmProviderConfigSummary,
    LlmProviderVaultEntry, MonthEndAuditFinding, MonthEndAuditReport, PreparedAgentChatTurn,
    PreparedBankFeedCategorization, PreparedConnectionTest, PreparedListLlmModels,
    PreparedLlmCall, PreparedReceiptVisionExtraction, SaveAgentPromptInput,
    SaveLlmProviderConfigInput,
};
pub use personal_power_repo::{
    BillCalendarDay, BillCalendarReport, CalendarScheduledItem, CreateSplitTransactionInput,
    InvestmentHolding, NetWorthSnapshot, SplitLineInput, UpsertInvestmentHoldingInput,
};
pub use personal_ux_suite::{
    simulate_fire_projection, BudgetEnvelopeSummary, DetectedSubscription,
    EnvelopeBudgetMonthReport, FireProjectionYear, FireSimulationInput, FireSimulationResult,
    PaletteSearchResult, ReceiptBankFeedMatch, ReceiptMatchConfirmResult, SubscriptionAuditReport,
    UpsertBudgetEnvelopeInput,
};
pub use qb_accounting_workflows::{
    AmortizationBatchPostResult, AmortizationBatchPostedItem, AmortizationPeriodPreview,
    AmortizationScheduleRecord, BatchInvoiceCreatedRow, BatchInvoiceTemplateLine,
    BatchInvoicingInput, BatchInvoicingResult, BouncedCheckNsfRecord, ConsolidatedCompanyColumn,
    ConsolidatedEliminationApplied, ConsolidatedEliminationInput, ConsolidatedFinancialReport,
    ConsolidatedLineRow, ConsolidatedReportInput, CreateAmortizationScheduleInput,
    CreditCardTxnRecord, NewCreditCardTxnInput, ReconcileCreditCardPayInput,
    ReconcileCreditCardResult, RecordBouncedCheckNsfInput,
};
pub use qb_centers_cleanup::{
    BatchEnterInput, BatchEnterResult, BatchEnterRow, BulkCleanupResult, CdrCheckItem,
    ClientDataReviewReport, ComparativeFinancialReport, ComparativeReportRow, CustomReportTemplate,
    EntityCenterDossier, EntityCenterTxnRow, EntityCrmNote, NewEntityCrmNoteInput,
    QuickZoomDrilldownReport, QuickZoomLine, SaveCustomReportTemplateInput, VoidedDeletedRow,
};
pub use qb_contractor_jobs::{
    BillableExpenseItem, CustomerRetainerRecord, InvoiceBillableExpensesInput,
    JobChangeOrderRecord, JobCostBudgetRow, JobWipReport, NewBillableExpenseInput,
    NewCustomerRetainerInput, NewJobChangeOrderInput, RetainerActivityStatement,
    RetainerDrawdownInput, RetainerDrawdownRecord, RetainerStatementLine,
    UpsertJobCostBudgetInput, UpsertVendorCertInput, VendorComplianceCert,
};
pub use qb_enterprise_controls::{
    CustomFieldDefinition, CustomFieldReportEntityRow, CustomFieldReportGroup,
    CustomFieldSummaryReport, CustomFieldValueEntry, MergeRecordsPreview, MergeRecordsResult,
    MergeTableImpact, SetCustomFieldValueInput, SpendApprovalRequestRecord, SpendApprovalRule,
    SpendApprovalStepRecord, SubmitSpendApprovalInput, UpsertCustomFieldDefinitionInput,
    UpsertSpendApprovalRuleInput,
};
pub use qb_enterprise_inv_rbac::{
    LandedCostAllocationLine, LandedCostInput, LandedCostRecord, ReorderPoGenerationResult,
    ReorderPoLineSummary, RoleModulePermission, SaveRolePermissionInput, SetWarehouseStockInput,
    UpsertWarehouseInput, WarehouseRecord, WarehouseStockMatrix, WarehouseStockRow,
    WarehouseTransferInput, WarehouseTransferRecord,
};
pub use qb_export::QbExportValidationReport;
pub use qb_inventory_fulfillment::{
    BackorderPoLine, BackorderReport, BackorderSalesLine, CreateDropShipPoInput,
    DropShipOrderRecord, InventoryCycleCountDetail, InventoryCycleCountLine,
    InventoryCycleCountSummary, InventorySerialRecord, ItemBarcodeRecord, RecallAffectedCustomer,
    RecallAffectedInvoice, RecallTraceReport, RecallWarehouseStock, RegisterSerialNumbersInput,
    UpdateCycleCountLineInput,
};
pub use qb_payroll_loans::{
    calculate_payroll_withholding, AmortizationRow, Compliance1099Report, Compliance1099VendorRow,
    Form940Summary, Form941Summary, LoanPaymentRecord, LoanRecord, NachaBatchInput,
    NachaEntryInput, NewLoanInput, PayrollCalcInput, PayrollTaxBreakdown, PayrollTaxRunRecord,
    RecordLoanPaymentInput, RunFullPayrollInput, VendorW9Input, VendorW9Record, W2EmployeeSummary,
    W2W3SummaryReport,
};
pub use qb_payroll_timesheets::{
    BenefitCalcLine, BenefitsAndStateTaxResult, EmployeeBenefitDeduction, EmployeePayStub,
    PayStubBenefitLine, StatePayrollTaxRate, UpsertEmployeeBenefitInput,
    UpsertStatePayrollTaxRateInput, UpsertWorkersCompClassInput, WeeklyTimesheetReport,
    WeeklyTimesheetRow, WeeklyTimesheetRowInput, WeeklyTimesheetSyncResult, WorkersCompClass,
    WorkersCompClassSummaryRow, WorkersCompEmployeeRow, WorkersCompReport,
};
pub use qb_roundtrip::{
    build_account_full_name_map, sanitize_qb_desktop_name, QbDuplicateMatch, QbDuplicateReport,
    QbExportScope,
};
pub use qb_xlsx_zip::{
    build_xlsx_workbook, inspect_csv_headers, parse_xlsx_sheets, read_zip_entries,
    CsvColumnMapping, CsvHeaderInspection,
};
pub use qbo_sync::{
    build_qbo_push_payloads, ingest_qbo_query_payloads, QboApiConfigSummary, QboSyncResult,
    SaveQboApiConfigInput,
};
pub use qbx::{
    QbImportCommitResult, QbImportPreview, StagedQbAccount, StagedQbEntity, StagedQbLine,
    StagedQbTransaction,
};
pub use scanner_repo::{
    SaveScannerSettingsInput, ScanReceiptInput, ScannedReceiptDraft, ScannerSettings,
};
pub use security_backups_auth::{
    build_aws_sigv4_put_headers, execute_prepared_offsite_backup, ActiveUserSession,
    AttributedAuditLogEntry, OffsiteBackupRunRecord, OffsiteBackupTargetSummary,
    OffsiteBackupUploadOutcome, PreparedOffsiteBackup, SecurityVaultStatus,
    UpsertOffsiteBackupTargetInput,
};
pub use tax_cpa_repo::{
    AccountTaxMapping, EmailOutboxLogEntry, EmailSettings, Form1099FilingSummary,
    Form1099VendorRow, OverdueInvoiceReminder, RecordEmailDispatchInput, TaxLineSummaryReport,
    TaxLineSummaryRow, UpsertTaxMappingInput,
};
pub use tax_nexus_binder::{
    CpaCloseBinderResult, SalesTaxFilingWorksheet, SalesTaxFilingWorksheetRow,
    SalesTaxJurisdiction, SalesTaxNexusReport, SalesTaxNexusStateRow,
    UpsertSalesTaxJurisdictionInput, UpsertSalesTaxNexusStateInput,
};

use chrono::Utc;
use duckdb::Connection as DuckConnection;
use ledger_core::{
    validate_iso_date, validate_journal_entry_input, Account, AccountRegisterReport,
    AccountSubtype, AccountType, AccountWithBalance, ChartTemplate, CompanyMetadata, EntryStatus,
    GeneralLedgerAccountSection, GeneralLedgerReport, JournalEntry, JournalLine, LedgerError,
    LedgerResult, NewAccountInput, NewJournalEntryInput, NewJournalLineInput, NormalBalance,
    RegisterEntryRow, ReportEngine, TrialBalanceReport, TrialBalanceRow, UpdateAccountInput,
    get_seed_accounts,
};
use rusqlite::{params, Connection as SqliteConnection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Instant;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: String,
    pub event_type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitCompanyInput {
    pub name: String,
    pub legal_name: String,
    pub currency_code: String,
    pub fiscal_year_start_month: u8,
    pub template: ChartTemplate,
    pub seed_sample_data: bool,
}

pub struct LedgerStorage {
    sqlite_path: Option<PathBuf>,
    sqlite: SqliteConnection,
    duckdb: DuckConnection,
}

impl LedgerStorage {
    /// Opens or creates a SQLite company file at `path` and initializes an embedded DuckDB analytical engine.
    pub fn open<P: AsRef<Path>>(path: P) -> LedgerResult<Self> {
        let path_buf = path.as_ref().to_path_buf();
        if let Some(parent) = path_buf.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    LedgerError::Storage(format!("Failed to create directory {:?}: {}", parent, e))
                })?;
            }
        }

        let sqlite = SqliteConnection::open(&path_buf).map_err(|e| {
            LedgerError::Storage(format!("Failed to open SQLite DB {:?}: {}", path_buf, e))
        })?;

        let duckdb = DuckConnection::open_in_memory().map_err(|e| {
            LedgerError::Storage(format!("Failed to initialize DuckDB engine: {}", e))
        })?;

        let storage = Self {
            sqlite_path: Some(path_buf),
            sqlite,
            duckdb,
        };
        storage.init_schemas()?;
        Ok(storage)
    }

    /// Creates an in-memory SQLite + DuckDB instance (ideal for unit/integration tests).
    pub fn open_in_memory() -> LedgerResult<Self> {
        let sqlite = SqliteConnection::open_in_memory().map_err(|e| {
            LedgerError::Storage(format!("Failed to open in-memory SQLite: {}", e))
        })?;
        let duckdb = DuckConnection::open_in_memory().map_err(|e| {
            LedgerError::Storage(format!("Failed to open in-memory DuckDB: {}", e))
        })?;

        let storage = Self {
            sqlite_path: None,
            sqlite,
            duckdb,
        };
        storage.init_schemas()?;
        Ok(storage)
    }

    pub fn sqlite_path(&self) -> Option<&Path> {
        self.sqlite_path.as_deref()
    }

    fn init_schemas(&self) -> LedgerResult<()> {
        self.sqlite
            .execute_batch(schema::SQLITE_SCHEMA_DDL)
            .map_err(|e| LedgerError::Storage(format!("SQLite schema init failed: {}", e)))?;
        let _ = self.sqlite.execute(
            "ALTER TABLE purchase_order_lines ADD COLUMN quantity_received INTEGER NOT NULL DEFAULT 0",
            [],
        );
        self.duckdb
            .execute_batch(schema::DUCKDB_SCHEMA_DDL)
            .map_err(|e| LedgerError::Storage(format!("DuckDB schema init failed: {}", e)))?;
        Ok(())
    }

    fn record_audit(
        conn: &SqliteConnection,
        event_type: &str,
        entity_type: &str,
        entity_id: &str,
        summary: &str,
    ) -> LedgerResult<()> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO audit_log (id, event_type, entity_type, entity_id, summary, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, event_type, entity_type, entity_id, summary, now],
        )
        .map_err(|e| LedgerError::Storage(format!("Failed to write audit log: {}", e)))?;
        crate::security_backups_auth::stamp_audit_actor(conn, &id);
        Ok(())
    }

    /// Returns the company metadata if initialized.
    pub fn get_company_metadata(&self) -> LedgerResult<Option<CompanyMetadata>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, name, legal_name, currency_code, fiscal_year_start_month, closing_date, created_at
                 FROM company_metadata LIMIT 1",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let metadata = stmt
            .query_row([], |row| {
                Ok(CompanyMetadata {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    legal_name: row.get(2)?,
                    currency_code: row.get(3)?,
                    fiscal_year_start_month: row.get::<_, u8>(4)?,
                    closing_date: row.get(5)?,
                    created_at: row.get(6)?,
                })
            })
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Ok(metadata)
    }

    /// Initializes the company metadata, seeds the Chart of Accounts template, and optionally seeds sample transactions.
    pub fn init_company(&mut self, input: InitCompanyInput) -> LedgerResult<CompanyMetadata> {
        if input.name.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Company name cannot be empty".to_string(),
            ));
        }

        let now = Utc::now().to_rfc3339();
        let company_id = Uuid::new_v4().to_string();
        let legal_name = if input.legal_name.trim().is_empty() {
            input.name.trim().to_string()
        } else {
            input.legal_name.trim().to_string()
        };
        let currency = if input.currency_code.trim().is_empty() {
            "USD".to_string()
        } else {
            input.currency_code.trim().to_uppercase()
        };
        let fy_month = input.fiscal_year_start_month.clamp(1, 12);

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            // Clear self-referential and cross-table nullable FKs first so ON DELETE RESTRICT never triggers
            tx.execute("UPDATE journal_entries SET reversed_by_id = NULL", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("UPDATE customer_payments SET bank_deposit_id = NULL", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("UPDATE customers SET parent_id = NULL", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute(
                "UPDATE vendors SET default_expense_account_id = NULL",
                [],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute(
                "UPDATE items SET income_account_id = NULL, expense_account_id = NULL, asset_account_id = NULL",
                [],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("UPDATE classes SET parent_id = NULL", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("UPDATE accounts SET parent_id = NULL", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute("DELETE FROM year_end_closings", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM vendor_credit_lines", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM vendor_credits", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM purchase_order_lines", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM purchase_orders", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM credit_memo_lines", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM credit_memos", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM sales_receipt_lines", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM sales_receipts", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM estimate_lines", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM estimates", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM time_entries", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM sales_tax_remittances", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM sales_tax_codes", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM memorized_transactions", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM inventory_adjustments", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM inventory_item_stock", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM journal_line_clearance", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM bank_reconciliations", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM bank_feed_items", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM bank_feed_rules", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM funds_transfers", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM direct_disbursement_lines", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM direct_disbursements", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM bill_payment_allocations", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM vendor_bill_payments", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM vendor_bill_lines", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM vendor_bills", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM payment_allocations", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM customer_payments", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM bank_deposits", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM invoice_lines", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM invoices", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM journal_lines", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM journal_entries", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM customers", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM vendors", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM items", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM classes", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM accounts", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            tx.execute("DELETE FROM company_metadata", [])
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO company_metadata (id, name, legal_name, currency_code, fiscal_year_start_month, closing_date, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)",
                params![company_id, input.name.trim(), legal_name, currency, fy_month, now],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

            let specs = get_seed_accounts(input.template);
            let mut code_to_id: HashMap<String, String> = HashMap::new();

            // First pass: insert accounts without parent_id
            for spec in &specs {
                let acc_id = Uuid::new_v4().to_string();
                let acc_type = spec.subtype.account_type();
                let norm = acc_type.normal_balance();
                tx.execute(
                    "INSERT INTO accounts (
                        id, code, name, account_type, account_subtype, normal_balance,
                        parent_id, description, is_active, is_system, opening_balance_cents, created_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, 1, ?8, 0, ?9)",
                    params![
                        acc_id,
                        spec.code,
                        spec.name,
                        acc_type.as_str(),
                        spec.subtype.as_str(),
                        norm.as_str(),
                        spec.description,
                        if spec.is_system { 1 } else { 0 },
                        now
                    ],
                )
                .map_err(|e| LedgerError::Storage(format!("Failed to seed account {}: {}", spec.code, e)))?;
                code_to_id.insert(spec.code.to_string(), acc_id);
            }

            // Second pass: wire parent_id for sub-accounts
            for spec in &specs {
                if let Some(parent_code) = spec.parent_code {
                    if let (Some(acc_id), Some(parent_id)) =
                        (code_to_id.get(spec.code), code_to_id.get(parent_code))
                    {
                        tx.execute(
                            "UPDATE accounts SET parent_id = ?1 WHERE id = ?2",
                            params![parent_id, acc_id],
                        )
                        .map_err(|e| LedgerError::Storage(e.to_string()))?;
                    }
                }
            }

            Self::record_audit(
                &tx,
                "COMPANY_INITIALIZED",
                "COMPANY",
                &company_id,
                &format!(
                    "Initialized company '{}' with {:?} template ({} accounts)",
                    input.name.trim(),
                    input.template,
                    specs.len()
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        if input.seed_sample_data {
            match input.template {
                ChartTemplate::PersonalFinance => self.seed_personal_sample_transactions()?,
                ChartTemplate::Blank => {}
                _ => self.seed_sample_transactions()?,
            }
        }

        self.get_company_metadata()?
            .ok_or_else(|| LedgerError::NotFound("Company metadata missing after init".to_string()))
    }

    /// Seeds realistic personal finance transactions for the current month using PersonalFinance COA.
    pub fn seed_personal_sample_transactions(&mut self) -> LedgerResult<()> {
        let code_map = self.get_account_code_to_id_map()?;
        let get_id = |code: &str| -> LedgerResult<String> {
            code_map.get(code).cloned().ok_or_else(|| {
                LedgerError::NotFound(format!("Required personal account code '{}' not found", code))
            })
        };

        let ym = Utc::now().format("%Y-%m").to_string();
        let d = |day: &str| format!("{ym}-{day}");

        let personal_entries = vec![
            NewJournalEntryInput {
                entry_number: Some("PF-0001".to_string()),
                entry_date: d("01"),
                memo: "Starting balances — Checking, Savings, Investments & Card".to_string(),
                post_immediately: true,
                source_type: Some("OPENING_BALANCE".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "Personal Checking starting balance".to_string(),
                        debit_cents: 640_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1050")?,
                        description: "High-Yield Savings starting balance".to_string(),
                        debit_cents: 1_850_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1400")?,
                        description: "Brokerage portfolio starting balance".to_string(),
                        debit_cents: 3_200_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("2100")?,
                        description: "Everyday Credit Card carried balance".to_string(),
                        debit_cents: 0,
                        credit_cents: 85_000,
                    },
                    NewJournalLineInput {
                        account_id: get_id("3000")?,
                        description: "Opening Net Worth offset".to_string(),
                        debit_cents: 0,
                        credit_cents: 5_605_000,
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("PF-0002".to_string()),
                entry_date: d("01"),
                memo: "Direct Deposit — Bi-weekly Paycheck".to_string(),
                post_immediately: true,
                source_type: Some("PERSONAL_INCOME".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "Paycheck direct deposit to Personal Checking".to_string(),
                        debit_cents: 345_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("4000")?,
                        description: "Net salary income".to_string(),
                        debit_cents: 0,
                        credit_cents: 345_000,
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("PF-0003".to_string()),
                entry_date: d("02"),
                memo: "Monthly Apartment Rent".to_string(),
                post_immediately: true,
                source_type: Some("PERSONAL_EXPENSE".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("6000")?,
                        description: "Monthly rent payment".to_string(),
                        debit_cents: 185_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "Paid from Personal Checking".to_string(),
                        debit_cents: 0,
                        credit_cents: 185_000,
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("PF-0004".to_string()),
                entry_date: d("03"),
                memo: "Trader Joe's & Weekly Groceries".to_string(),
                post_immediately: true,
                source_type: Some("PERSONAL_EXPENSE".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("6100")?,
                        description: "Weekly household groceries".to_string(),
                        debit_cents: 42_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("2100")?,
                        description: "Charged to Everyday Credit Card".to_string(),
                        debit_cents: 0,
                        credit_cents: 42_000,
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("PF-0005".to_string()),
                entry_date: d("04"),
                memo: "Electric & Fiber Internet Auto-Pay".to_string(),
                post_immediately: true,
                source_type: Some("PERSONAL_EXPENSE".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("6300")?,
                        description: "Home electric & fiber internet".to_string(),
                        debit_cents: 19_500,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "Auto-paid from Personal Checking".to_string(),
                        debit_cents: 0,
                        credit_cents: 19_500,
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("PF-0006".to_string()),
                entry_date: d("05"),
                memo: "Coffee Shops, Dining Out & Streaming Bundle".to_string(),
                post_immediately: true,
                source_type: Some("PERSONAL_EXPENSE".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("6200")?,
                        description: "Restaurants & coffee".to_string(),
                        debit_cents: 11_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("6600")?,
                        description: "Music & streaming subscriptions".to_string(),
                        debit_cents: 4_500,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("2100")?,
                        description: "Charged to Everyday Credit Card".to_string(),
                        debit_cents: 0,
                        credit_cents: 15_500,
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("PF-0007".to_string()),
                entry_date: d("06"),
                memo: "Monthly Auto-Transfer to High-Yield Savings".to_string(),
                post_immediately: true,
                source_type: Some("TRANSFER".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("1050")?,
                        description: "Transfer into High-Yield Savings".to_string(),
                        debit_cents: 60_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "Transfer from Personal Checking".to_string(),
                        debit_cents: 0,
                        credit_cents: 60_000,
                    },
                ],
            },
        ];

        for entry in personal_entries {
            self.create_journal_entry(entry)?;
        }

        Ok(())
    }

    /// Seeds realistic SMB double-entry transactions for exploring the Chart of Accounts, Register, and Reports.
    pub fn seed_sample_transactions(&mut self) -> LedgerResult<()> {
        let code_map = self.get_account_code_to_id_map()?;
        let get_id = |code: &str| -> LedgerResult<String> {
            code_map.get(code).cloned().ok_or_else(|| {
                LedgerError::NotFound(format!("Required seed account code '{}' not found", code))
            })
        };

        let sample_entries = vec![
            NewJournalEntryInput {
                entry_number: Some("JE-0001".to_string()),
                entry_date: "2026-10-01".to_string(),
                memo: "Owner initial capital contribution to Operating Checking & Savings".to_string(),
                post_immediately: true,
                source_type: Some("OPENING_BALANCE".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "Initial operating cash deposit".to_string(),
                        debit_cents: 5_000_000, // $50,000.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1050")?,
                        description: "Initial reserve savings deposit".to_string(),
                        debit_cents: 2_500_000, // $25,000.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("3100")?,
                        description: "Owner capital investment".to_string(),
                        debit_cents: 0,
                        credit_cents: 7_500_000, // $75,000.00
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("JE-0002".to_string()),
                entry_date: "2026-10-03".to_string(),
                memo: "Purchase workstation & office equipment (Cash + Corporate Card split)".to_string(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("1510")?,
                        description: "3x Developer Workstations & Standing Desks".to_string(),
                        debit_cents: 840_000, // $8,400.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "ACH down payment".to_string(),
                        debit_cents: 0,
                        credit_cents: 500_000, // $5,000.00
                    },
                    NewJournalLineInput {
                        account_id: get_id("2100")?,
                        description: "Balance charged to corporate credit card".to_string(),
                        debit_cents: 0,
                        credit_cents: 340_000, // $3,400.00
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("JE-0003".to_string()),
                entry_date: "2026-10-05".to_string(),
                memo: "October office lease & utility bill payment".to_string(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("6600")?,
                        description: "October office suite rent".to_string(),
                        debit_cents: 320_000, // $3,200.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("6800")?,
                        description: "Fiber internet & electric service".to_string(),
                        debit_cents: 42_500, // $425.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "Paid via Operating Checking".to_string(),
                        debit_cents: 0,
                        credit_cents: 362_500, // $3,625.00
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("JE-0004".to_string()),
                entry_date: "2026-10-12".to_string(),
                memo: "Client billing — Acme Manufacturing Q4 Architecture Retainer".to_string(),
                post_immediately: true,
                source_type: Some("INVOICE".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("1100")?,
                        description: "Invoice #INV-1001 - Acme Manufacturing".to_string(),
                        debit_cents: 1_850_000, // $18,500.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("4000")?,
                        description: "Systems engineering & consulting services".to_string(),
                        debit_cents: 0,
                        credit_cents: 1_850_000, // $18,500.00
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("JE-0005".to_string()),
                entry_date: "2026-10-18".to_string(),
                memo: "Receive partial wire payment from Acme Manufacturing (#INV-1001)".to_string(),
                post_immediately: true,
                source_type: Some("PAYMENT".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "Incoming wire transfer from Acme Manufacturing".to_string(),
                        debit_cents: 1_200_000, // $12,000.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1100")?,
                        description: "Applied to Invoice #INV-1001".to_string(),
                        debit_cents: 0,
                        credit_cents: 1_200_000, // $12,000.00
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("JE-0006".to_string()),
                entry_date: "2026-10-25".to_string(),
                memo: "Cloud infrastructure, SaaS tools & contractor accrual".to_string(),
                post_immediately: true,
                source_type: Some("BILL".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("6700")?,
                        description: "Cloud hosting & CI/CD subscriptions".to_string(),
                        debit_cents: 68_000, // $680.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("6100")?,
                        description: "UI/UX design contractor invoice".to_string(),
                        debit_cents: 240_000, // $2,400.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("2000")?,
                        description: "Vendor bills payable (Net 30)".to_string(),
                        debit_cents: 0,
                        credit_cents: 308_000, // $3,080.00
                    },
                ],
            },
            NewJournalEntryInput {
                entry_number: Some("JE-0007".to_string()),
                entry_date: "2026-10-31".to_string(),
                memo: "October semi-monthly payroll & depreciation".to_string(),
                post_immediately: true,
                source_type: Some("GENERAL_JOURNAL".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: get_id("6500")?,
                        description: "October gross payroll & employer taxes".to_string(),
                        debit_cents: 620_000, // $6,200.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("6900")?,
                        description: "Monthly equipment depreciation".to_string(),
                        debit_cents: 14_000, // $140.00
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: get_id("1000")?,
                        description: "Net payroll direct deposit".to_string(),
                        debit_cents: 0,
                        credit_cents: 495_000, // $4,950.00
                    },
                    NewJournalLineInput {
                        account_id: get_id("2300")?,
                        description: "Payroll tax withholdings payable".to_string(),
                        debit_cents: 0,
                        credit_cents: 125_000, // $1,250.00
                    },
                    NewJournalLineInput {
                        account_id: get_id("1590")?,
                        description: "Accumulated depreciation - equipment".to_string(),
                        debit_cents: 0,
                        credit_cents: 14_000, // $140.00
                    },
                ],
            },
        ];

        for entry in sample_entries {
            self.create_journal_entry(entry)?;
        }

        // Seed sample QuickBooks-style Customers, Vendors, Items, and Classes
        let acme = self.upsert_customer(
            "Acme Manufacturing",
            "Acme Manufacturing Corp",
            "ap@acmemfg.example",
            "555-0142",
            "100 Industrial Pkwy, Detroit, MI",
            "Net 15",
            5_000_000,
        )?;
        let horizon = self.upsert_customer(
            "Horizon Biotech",
            "Horizon Biotech Labs Inc.",
            "finance@horizonbio.example",
            "555-0188",
            "450 Kendall Sq, Cambridge, MA",
            "Net 15",
            2_500_000,
        )?;
        let _ = self.create_customer(ledger_core::NewCustomerInput {
            name: "Q4 Cloud Migration".to_string(),
            company_name: "Acme Manufacturing Corp".to_string(),
            parent_id: Some(acme.id.clone()),
            email: "ap@acmemfg.example".to_string(),
            phone: "555-0142".to_string(),
            billing_address: "100 Industrial Pkwy, Detroit, MI".to_string(),
            terms: "Net 15".to_string(),
            credit_limit_cents: 2_500_000,
        });
        let _ = self.upsert_vendor(
            "Metro Commercial Properties",
            "Metro Commercial Properties LLC",
            "leasing@metroprop.example",
            "555-0199",
            "800 Market St, Suite 400",
            "Due on Receipt",
            "12-3456789",
            false,
        );
        let apex = self.upsert_vendor(
            "Apex Cloud Services",
            "Apex Cloud Infrastructure Inc.",
            "billing@apexcloud.example",
            "555-0123",
            "410 Terry Ave N, Seattle, WA",
            "Net 30",
            "98-7654321",
            false,
        )?;
        let studiok = self.upsert_vendor(
            "Studio K Design LLC",
            "Studio K Design LLC",
            "karen@studiok.example",
            "555-0174",
            "210 Barton Springs Rd, Austin, TX",
            "Net 15",
            "45-8899001",
            true,
        )?;
        let item_retainer = self.upsert_item(
            "Systems Architecture Retainer",
            "SERVICE",
            "Monthly systems engineering & architecture advisory",
            1_850_000,
            0,
        )?;
        let item_hourly = self.upsert_item(
            "Senior Rust Engineering (Hourly)",
            "SERVICE",
            "Custom software engineering services",
            22_500,
            0,
        )?;
        let _ = self.upsert_class("Commercial");
        let _ = self.upsert_class("Enterprise");
        let _ = self.upsert_class("R&D Internal");

        // Link INV-1001 & PMT-0001 to the October JE-0004 & JE-0005 entries
        let now = Utc::now().to_rfc3339();
        let inv1_id = Uuid::new_v4().to_string();
        let je4_id: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM journal_entries WHERE entry_number = 'JE-0004'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        let je5_id: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM journal_entries WHERE entry_number = 'JE-0005'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.sqlite
            .execute(
                "INSERT INTO invoices (
                    id, invoice_number, customer_id, customer_name, invoice_date, due_date,
                    terms, status, ar_account_id, memo, customer_message,
                    subtotal_cents, tax_rate_bps, tax_cents, total_cents,
                    amount_paid_cents, balance_due_cents, journal_entry_id, created_at
                ) VALUES (?1, 'INV-1001', ?2, ?3, '2026-10-12', '2026-10-27', 'Net 15', 'PARTIAL', ?4,
                          'Q4 Architecture Retainer', 'Thank you for your business!',
                          1850000, 0, 0, 1850000, 1200000, 650000, ?5, ?6)",
                params![
                    inv1_id,
                    acme.id,
                    acme.name,
                    get_id("1100")?,
                    je4_id,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.sqlite
            .execute(
                "INSERT INTO invoice_lines (
                    id, invoice_id, line_number, item_id, item_name, description,
                    quantity_hundredths, unit_price_cents, amount_cents,
                    income_account_id, class_name, is_taxable
                ) VALUES (?1, ?2, 1, ?3, ?4, 'Q4 Systems Engineering & Advisory Retainer', 100, 1850000, 1850000, ?5, 'Enterprise', 0)",
                params![
                    Uuid::new_v4().to_string(),
                    inv1_id,
                    item_retainer.id,
                    item_retainer.name,
                    get_id("4000")?
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        if let Some(je5) = je5_id {
            let pmt1_id = Uuid::new_v4().to_string();
            self.sqlite
                .execute(
                    "INSERT INTO customer_payments (
                        id, payment_number, customer_id, customer_name, payment_date,
                        payment_method, reference_number, deposit_to_account_id,
                        total_amount_cents, memo, journal_entry_id, bank_deposit_id, created_at
                    ) VALUES (?1, 'PMT-0001', ?2, ?3, '2026-10-18', 'WIRE', 'WIRE-8821', ?4, 1200000,
                              'Partial wire payment on INV-1001', ?5, NULL, ?6)",
                    params![pmt1_id, acme.id, acme.name, get_id("1000")?, je5, now],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            self.sqlite
                .execute(
                    "INSERT INTO payment_allocations (
                        id, payment_id, invoice_id, invoice_number, amount_cents
                    ) VALUES (?1, ?2, ?3, 'INV-1001', 1200000)",
                    params![Uuid::new_v4().to_string(), pmt1_id, inv1_id],
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        // Also create INV-1002 on 2026-11-01 + a partial Undeposited Funds check payment on 2026-11-02
        let inv2 = self.create_invoice(ledger_core::NewInvoiceInput {
            invoice_number: Some("INV-1002".to_string()),
            customer_id: horizon.id.clone(),
            invoice_date: "2026-11-01".to_string(),
            due_date: "2026-11-16".to_string(),
            terms: "Net 15".to_string(),
            ar_account_id: Some(get_id("1100")?),
            memo: "Embedded Rust Pipeline Optimization (20 hrs)".to_string(),
            customer_message: "We appreciate your partnership.".to_string(),
            tax_rate_bps: 0,
            post_immediately: true,
            lines: vec![ledger_core::NewInvoiceLineInput {
                item_id: Some(item_hourly.id.clone()),
                item_name: item_hourly.name.clone(),
                description: "20 hours @ $225.00/hr".to_string(),
                quantity_hundredths: 2000,
                unit_price_cents: 22_500,
                amount_cents: 450_000,
                income_account_id: Some(get_id("4000")?),
                class_name: Some("Commercial".to_string()),
                is_taxable: false,
            }],
        })?;

        let _ = self.receive_customer_payment(ledger_core::NewCustomerPaymentInput {
            customer_id: horizon.id,
            payment_date: "2026-11-02".to_string(),
            payment_method: "CHECK".to_string(),
            reference_number: "CHK-4092".to_string(),
            deposit_to_account_id: Some(get_id("1200")?), // Undeposited Funds!
            memo: "50% check payment awaiting bank deposit".to_string(),
            allocations: vec![ledger_core::NewPaymentAllocationInput {
                invoice_id: inv2.id,
                amount_cents: 225_000,
            }],
        })?;

        // Seed Phase 4 Vendor Bills, Partial Bill Payment (1099 contractor), and Direct Check
        let _bill1 = self.create_vendor_bill(ledger_core::NewVendorBillInput {
            bill_number: Some("BILL-1001".to_string()),
            vendor_id: apex.id,
            ref_no: "AWS-NOV-2026".to_string(),
            bill_date: "2026-11-01".to_string(),
            due_date: "2026-12-01".to_string(),
            terms: "Net 30".to_string(),
            ap_account_id: Some(get_id("2000")?),
            memo: "November Cloud Compute & Object Storage Cluster".to_string(),
            lines: vec![ledger_core::NewVendorBillLineInput {
                expense_account_id: get_id("6700")?,
                item_id: None,
                item_name: None,
                description: "Production Kubernetes & GPU instances".to_string(),
                amount_cents: 145_000, // $1,450.00
                customer_job_id: Some(acme.id.clone()),
                is_billable: true,
                class_name: Some("Enterprise".to_string()),
            }],
        })?;

        let bill2 = self.create_vendor_bill(ledger_core::NewVendorBillInput {
            bill_number: Some("BILL-1002".to_string()),
            vendor_id: studiok.id.clone(),
            ref_no: "SK-2026-19".to_string(),
            bill_date: "2026-11-02".to_string(),
            due_date: "2026-11-17".to_string(),
            terms: "Net 15".to_string(),
            ap_account_id: Some(get_id("2000")?),
            memo: "Design System & Accessibility Audit (1099-NEC Contractor)".to_string(),
            lines: vec![ledger_core::NewVendorBillLineInput {
                expense_account_id: get_id("6100")?,
                item_id: None,
                item_name: None,
                description: "UI Component Library & WCAG Audit".to_string(),
                amount_cents: 320_000, // $3,200.00
                customer_job_id: None,
                is_billable: false,
                class_name: Some("Commercial".to_string()),
            }],
        })?;

        // Pay $1,800.00 of Studio K Design LLC's bill (crosses the $600 1099-NEC threshold!)
        let _ = self.pay_vendor_bills(ledger_core::NewVendorBillPaymentInput {
            payment_date: "2026-11-03".to_string(),
            payment_account_id: get_id("1000")?,
            payment_method: "ACH".to_string(),
            reference_number: "ACH-9920".to_string(),
            memo: "Partial ACH payment to Studio K Design LLC".to_string(),
            allocations: vec![ledger_core::NewBillPaymentAllocationInput {
                bill_id: bill2.id,
                applied_cents: 180_000, // $1,800.00 paid, $1,400.00 remaining open
            }],
        })?;

        // Record a direct check disbursement (Write Checks)
        let _ = self.create_direct_disbursement(ledger_core::NewDirectDisbursementInput {
            disbursement_type: "CHECK".to_string(),
            doc_number: Some("CHK-5001".to_string()),
            disbursement_date: "2026-11-04".to_string(),
            payment_account_id: get_id("1000")?,
            vendor_id: Some(studiok.id),
            payee_name: "Studio K Design LLC".to_string(),
            memo: "Brand Iconography & Vector Asset Pack".to_string(),
            lines: vec![ledger_core::NewDirectDisbursementLineInput {
                expense_account_id: get_id("6100")?,
                description: "Custom vector icon set".to_string(),
                amount_cents: 45_000, // $450.00
                customer_job_id: None,
                is_billable: false,
                class_name: Some("Commercial".to_string()),
            }],
        })?;

        self.seed_sample_banking_data()?;
        self.seed_sample_operations_data()?;
        self.seed_sample_commercial_data()?;
        self.ensure_enterprise_sample_data_seeded()?;

        Ok(())
    }

    fn get_account_code_to_id_map(&self) -> LedgerResult<HashMap<String, String>> {
        let mut stmt = self
            .sqlite
            .prepare("SELECT code, id FROM accounts")
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|e| LedgerError::Storage(e.to_string()))?;
        let mut map = HashMap::new();
        for r in rows {
            let (code, id) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
            map.insert(code, id);
        }
        Ok(map)
    }

    /// Updates or clears the company closing date lock.
    pub fn update_closing_date(&mut self, closing_date: Option<String>) -> LedgerResult<CompanyMetadata> {
        let normalized = match closing_date {
            Some(ref s) if !s.trim().is_empty() => {
                validate_iso_date(s)?;
                Some(s.trim().to_string())
            }
            _ => None,
        };

        self.sqlite
            .execute(
                "UPDATE company_metadata SET closing_date = ?1",
                params![normalized],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.get_company_metadata()?
            .ok_or_else(|| LedgerError::NotFound("Company metadata not found".to_string()))
    }

    /// Lists all accounts along with their total debits, total credits, and normal-direction balance.
    pub fn list_accounts_with_balances(
        &self,
        include_inactive: bool,
        as_of_date: Option<&str>,
    ) -> LedgerResult<Vec<AccountWithBalance>> {
        let date_bound = match as_of_date {
            Some(d) if !d.trim().is_empty() => {
                validate_iso_date(d)?;
                d.trim().to_string()
            }
            _ => "9999-12-31".to_string(),
        };

        let sql = "
            SELECT
                a.id,
                a.code,
                a.name,
                a.account_type,
                a.account_subtype,
                a.normal_balance,
                a.parent_id,
                a.description,
                a.is_active,
                a.is_system,
                a.opening_balance_cents,
                a.created_at,
                COALESCE(SUM(CASE WHEN je.status = 'POSTED' AND je.entry_date <= ?1 THEN jl.debit_cents ELSE 0 END), 0) AS total_debits,
                COALESCE(SUM(CASE WHEN je.status = 'POSTED' AND je.entry_date <= ?1 THEN jl.credit_cents ELSE 0 END), 0) AS total_credits
            FROM accounts a
            LEFT JOIN journal_lines jl ON jl.account_id = a.id
            LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
            WHERE (?2 = 1 OR a.is_active = 1)
            GROUP BY a.id
            ORDER BY a.code ASC
        ";

        let mut stmt = self
            .sqlite
            .prepare(sql)
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(
                params![date_bound, if include_inactive { 1 } else { 0 }],
                |row| {
                    let account_type_str: String = row.get(3)?;
                    let account_subtype_str: String = row.get(4)?;
                    let normal_balance_str: String = row.get(5)?;
                    let total_debits: i64 = row.get(12)?;
                    let total_credits: i64 = row.get(13)?;

                    let account_type =
                        AccountType::from_str(&account_type_str).unwrap_or(AccountType::Asset);
                    let account_subtype = AccountSubtype::from_str(&account_subtype_str)
                        .unwrap_or(AccountSubtype::Bank);
                    let normal_balance = NormalBalance::from_str(&normal_balance_str)
                        .unwrap_or_else(|_| account_type.normal_balance());
                    let balance_cents = normal_balance.compute_balance(total_debits, total_credits);

                    Ok(AccountWithBalance {
                        account: Account {
                            id: row.get(0)?,
                            code: row.get(1)?,
                            name: row.get(2)?,
                            account_type,
                            account_subtype,
                            normal_balance,
                            parent_id: row.get(6)?,
                            description: row.get(7)?,
                            is_active: row.get::<_, i64>(8)? != 0,
                            is_system: row.get::<_, i64>(9)? != 0,
                            opening_balance_cents: row.get(10)?,
                            created_at: row.get(11)?,
                        },
                        total_debit_cents: total_debits,
                        total_credit_cents: total_credits,
                        balance_cents,
                    })
                },
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn get_account_with_balance(&self, account_id: &str) -> LedgerResult<AccountWithBalance> {
        let all = self.list_accounts_with_balances(true, None)?;
        all.into_iter()
            .find(|a| a.account.id == account_id)
            .ok_or_else(|| LedgerError::NotFound(format!("Account '{}' not found", account_id)))
    }

    /// Creates a new account in the Chart of Accounts.
    /// If `opening_balance_cents != 0`, automatically posts an Opening Balance Journal Entry against `3000 - Opening Balance Equity`.
    pub fn create_account(&mut self, input: NewAccountInput) -> LedgerResult<AccountWithBalance> {
        input.validate()?;
        let code = input.code.trim().to_string();
        let name = input.name.trim().to_string();

        // Check duplicate code
        let exists: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM accounts WHERE code = ?1",
                params![code],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        if exists.is_some() {
            return Err(LedgerError::Conflict(format!(
                "An account with code '{}' already exists",
                code
            )));
        }

        let account_id = Uuid::new_v4().to_string();
        let account_type = input.account_subtype.account_type();
        let normal_balance = account_type.normal_balance();
        let now = Utc::now().to_rfc3339();
        let parent_id = input
            .parent_id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        self.sqlite
            .execute(
                "INSERT INTO accounts (
                    id, code, name, account_type, account_subtype, normal_balance,
                    parent_id, description, is_active, is_system, opening_balance_cents, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, 0, ?9, ?10)",
                params![
                    account_id,
                    code,
                    name,
                    account_type.as_str(),
                    input.account_subtype.as_str(),
                    normal_balance.as_str(),
                    parent_id,
                    input.description.trim(),
                    input.opening_balance_cents,
                    now
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to create account: {}", e)))?;

        Self::record_audit(
            &self.sqlite,
            "ACCOUNT_CREATED",
            "ACCOUNT",
            &account_id,
            &format!("Created account {} - {} ({})", code, name, account_type),
        )?;

        if input.opening_balance_cents != 0 {
            let obe_id: String = match self
                .sqlite
                .query_row(
                    "SELECT id FROM accounts WHERE account_subtype = 'OPENING_BALANCE_EQUITY' LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| LedgerError::Storage(e.to_string()))?
            {
                Some(id) => id,
                None => {
                    let new_obe_id = Uuid::new_v4().to_string();
                    self.sqlite
                        .execute(
                            "INSERT INTO accounts (
                                id, code, name, account_type, account_subtype, normal_balance,
                                parent_id, description, is_active, is_system, opening_balance_cents, created_at
                            ) VALUES (?1, '3000', 'Opening Balance Equity', 'EQUITY', 'OPENING_BALANCE_EQUITY', 'CREDIT', NULL, 'System Opening Balance Equity', 1, 1, 0, ?2)",
                            params![new_obe_id, now],
                        )
                        .map_err(|e| LedgerError::Storage(e.to_string()))?;
                    new_obe_id
                }
            };

            let ob_date = input
                .opening_balance_date
                .filter(|d| !d.trim().is_empty())
                .unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());

            let amount = input.opening_balance_cents.abs();
            let is_positive = input.opening_balance_cents > 0;
            let (acc_debit, acc_credit) = match (normal_balance, is_positive) {
                (NormalBalance::Debit, true) | (NormalBalance::Credit, false) => (amount, 0),
                (NormalBalance::Credit, true) | (NormalBalance::Debit, false) => (0, amount),
            };

            let je_input = NewJournalEntryInput {
                entry_number: None,
                entry_date: ob_date,
                memo: format!("Opening balance for {} ({})", name, code),
                post_immediately: true,
                source_type: Some("OPENING_BALANCE".to_string()),
                lines: vec![
                    NewJournalLineInput {
                        account_id: account_id.clone(),
                        description: "Opening balance".to_string(),
                        debit_cents: acc_debit,
                        credit_cents: acc_credit,
                    },
                    NewJournalLineInput {
                        account_id: obe_id,
                        description: format!("Opening balance offset for {}", code),
                        debit_cents: acc_credit,
                        credit_cents: acc_debit,
                    },
                ],
            };
            self.create_journal_entry(je_input)?;
        }

        self.get_account_with_balance(&account_id)
    }

    pub fn update_account(&mut self, input: UpdateAccountInput) -> LedgerResult<AccountWithBalance> {
        input.validate()?;
        let existing = self.get_account_with_balance(&input.id)?;

        // Check code uniqueness if changed
        if existing.account.code != input.code.trim() {
            let duplicate: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT id FROM accounts WHERE code = ?1 AND id != ?2",
                    params![input.code.trim(), input.id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            if duplicate.is_some() {
                return Err(LedgerError::Conflict(format!(
                    "Account code '{}' is already in use",
                    input.code.trim()
                )));
            }
        }

        if let Some(ref pid) = input.parent_id {
            if pid == &input.id {
                return Err(LedgerError::Validation(
                    "An account cannot be its own parent".to_string(),
                ));
            }
        }

        let account_type = input.account_subtype.account_type();
        let normal_balance = account_type.normal_balance();
        let parent_id = input
            .parent_id
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        self.sqlite
            .execute(
                "UPDATE accounts
                 SET code = ?1, name = ?2, account_type = ?3, account_subtype = ?4,
                     normal_balance = ?5, parent_id = ?6, description = ?7, is_active = ?8
                 WHERE id = ?9",
                params![
                    input.code.trim(),
                    input.name.trim(),
                    account_type.as_str(),
                    input.account_subtype.as_str(),
                    normal_balance.as_str(),
                    parent_id,
                    input.description.trim(),
                    if input.is_active { 1 } else { 0 },
                    input.id
                ],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Self::record_audit(
            &self.sqlite,
            "ACCOUNT_UPDATED",
            "ACCOUNT",
            &input.id,
            &format!("Updated account {} - {}", input.code.trim(), input.name.trim()),
        )?;

        self.get_account_with_balance(&input.id)
    }

    /// Generates the next sequential journal entry number (`JE-0001`, `JE-0002`, ...).
    pub fn next_entry_number(&self) -> LedgerResult<String> {
        let count: i64 = self
            .sqlite
            .query_row("SELECT COUNT(*) FROM journal_entries", [], |r| r.get(0))
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut candidate_num = count + 1;
        loop {
            let candidate = format!("JE-{:04}", candidate_num);
            let exists: Option<String> = self
                .sqlite
                .query_row(
                    "SELECT id FROM journal_entries WHERE entry_number = ?1",
                    params![candidate],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
            if exists.is_none() {
                return Ok(candidate);
            }
            candidate_num += 1;
        }
    }

    /// Creates and validates a new multi-line Journal Entry (either Draft or immediately Posted).
    pub fn create_journal_entry(&mut self, input: NewJournalEntryInput) -> LedgerResult<JournalEntry> {
        let closing_date = self
            .get_company_metadata()?
            .and_then(|m| m.closing_date);

        validate_journal_entry_input(&input, closing_date.as_deref())?;

        let entry_number = match input.entry_number {
            Some(ref s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => self.next_entry_number()?,
        };

        let dup: Option<String> = self
            .sqlite
            .query_row(
                "SELECT id FROM journal_entries WHERE entry_number = ?1",
                params![entry_number],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        if dup.is_some() {
            return Err(LedgerError::Conflict(format!(
                "Journal entry number '{}' already exists",
                entry_number
            )));
        }

        let entry_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let status = if input.post_immediately {
            EntryStatus::Posted
        } else {
            EntryStatus::Draft
        };
        let posted_at = if input.post_immediately {
            Some(now.clone())
        } else {
            None
        };
        let source_type = input
            .source_type
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "GENERAL_JOURNAL".to_string());

        {
            let tx = self
                .sqlite
                .transaction()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            tx.execute(
                "INSERT INTO journal_entries (
                    id, entry_number, entry_date, memo, status, source_type,
                    source_id, reversed_by_id, created_at, posted_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL, ?7, ?8)",
                params![
                    entry_id,
                    entry_number,
                    input.entry_date.trim(),
                    input.memo.trim(),
                    status.as_str(),
                    source_type,
                    now,
                    posted_at
                ],
            )
            .map_err(|e| LedgerError::Storage(format!("Failed to insert journal entry: {}", e)))?;

            for (idx, line) in input.lines.iter().enumerate() {
                // Verify account exists and is active
                let acc_exists: Option<i64> = tx
                    .query_row(
                        "SELECT is_active FROM accounts WHERE id = ?1",
                        params![line.account_id.trim()],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(|e| LedgerError::Storage(e.to_string()))?;

                match acc_exists {
                    None => {
                        return Err(LedgerError::NotFound(format!(
                            "Account '{}' on line {} does not exist",
                            line.account_id,
                            idx + 1
                        )))
                    }
                    Some(0) => {
                        return Err(LedgerError::Validation(format!(
                            "Account '{}' on line {} is inactive",
                            line.account_id,
                            idx + 1
                        )))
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
                        line.account_id.trim(),
                        line.description.trim(),
                        line.debit_cents,
                        line.credit_cents
                    ],
                )
                .map_err(|e| LedgerError::Storage(format!("Failed to insert journal line: {}", e)))?;
            }

            Self::record_audit(
                &tx,
                if input.post_immediately {
                    "JOURNAL_ENTRY_POSTED"
                } else {
                    "JOURNAL_ENTRY_DRAFTED"
                },
                "JOURNAL_ENTRY",
                &entry_id,
                &format!(
                    "{} {} ({}) - {}",
                    status.as_str(),
                    entry_number,
                    input.entry_date.trim(),
                    input.memo.trim()
                ),
            )?;

            tx.commit()
                .map_err(|e| LedgerError::Storage(e.to_string()))?;
        }

        self.get_journal_entry(&entry_id)
    }

    /// Posts a Draft journal entry.
    pub fn post_draft_entry(&mut self, entry_id: &str) -> LedgerResult<JournalEntry> {
        let entry = self.get_journal_entry(entry_id)?;
        if entry.status != EntryStatus::Draft {
            return Err(LedgerError::Validation(format!(
                "Only DRAFT entries can be posted (current status: {})",
                entry.status
            )));
        }

        let now = Utc::now().to_rfc3339();
        self.sqlite
            .execute(
                "UPDATE journal_entries SET status = 'POSTED', posted_at = ?1 WHERE id = ?2",
                params![now, entry_id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Self::record_audit(
            &self.sqlite,
            "JOURNAL_ENTRY_POSTED",
            "JOURNAL_ENTRY",
            entry_id,
            &format!("Posted draft journal entry {}", entry.entry_number),
        )?;

        self.get_journal_entry(entry_id)
    }

    /// Voids a journal entry while preserving its lines and audit trail.
    pub fn void_journal_entry(&mut self, entry_id: &str, reason: &str) -> LedgerResult<JournalEntry> {
        let entry = self.get_journal_entry(entry_id)?;
        if entry.status == EntryStatus::Voided {
            return Err(LedgerError::Validation(
                "Journal entry is already voided".to_string(),
            ));
        }

        if let Some(close_date) = self.get_company_metadata()?.and_then(|m| m.closing_date) {
            if !close_date.is_empty() && entry.entry_date <= close_date {
                return Err(LedgerError::ClosedPeriodViolation {
                    entry_date: entry.entry_date,
                    closing_date: close_date,
                });
            }
        }

        let updated_memo = if reason.trim().is_empty() {
            format!("[VOID] {}", entry.memo)
        } else {
            format!("[VOID: {}] {}", reason.trim(), entry.memo)
        };

        self.sqlite
            .execute(
                "UPDATE journal_entries SET status = 'VOIDED', memo = ?1 WHERE id = ?2",
                params![updated_memo, entry_id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Self::record_audit(
            &self.sqlite,
            "JOURNAL_ENTRY_VOIDED",
            "JOURNAL_ENTRY",
            entry_id,
            &format!("Voided journal entry {}: {}", entry.entry_number, updated_memo),
        )?;

        self.get_journal_entry(entry_id)
    }

    /// Creates a reversing Journal Entry on `reversal_date` with swapped Debits and Credits,
    /// and marks the original entry's `reversed_by_id`.
    pub fn reverse_journal_entry(
        &mut self,
        entry_id: &str,
        reversal_date: &str,
    ) -> LedgerResult<JournalEntry> {
        let orig = self.get_journal_entry(entry_id)?;
        if orig.status != EntryStatus::Posted {
            return Err(LedgerError::Validation(
                "Only POSTED journal entries can be reversed".to_string(),
            ));
        }
        if orig.reversed_by_id.is_some() {
            return Err(LedgerError::Conflict(format!(
                "Journal entry {} has already been reversed",
                orig.entry_number
            )));
        }

        let reversed_lines: Vec<NewJournalLineInput> = orig
            .lines
            .iter()
            .map(|l| NewJournalLineInput {
                account_id: l.account_id.clone(),
                description: format!("Reversal of {} - {}", orig.entry_number, l.description),
                debit_cents: l.credit_cents,
                credit_cents: l.debit_cents,
            })
            .collect();

        let reversal_input = NewJournalEntryInput {
            entry_number: None,
            entry_date: reversal_date.trim().to_string(),
            memo: format!("Reversal of {} ({})", orig.entry_number, orig.memo),
            post_immediately: true,
            source_type: Some("REVERSAL".to_string()),
            lines: reversed_lines,
        };

        let reversal_entry = self.create_journal_entry(reversal_input)?;

        self.sqlite
            .execute(
                "UPDATE journal_entries SET reversed_by_id = ?1, source_id = COALESCE(source_id, ?2) WHERE id = ?2",
                params![reversal_entry.id, orig.id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        self.sqlite
            .execute(
                "UPDATE journal_entries SET source_id = ?1 WHERE id = ?2",
                params![orig.id, reversal_entry.id],
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        Self::record_audit(
            &self.sqlite,
            "JOURNAL_ENTRY_REVERSED",
            "JOURNAL_ENTRY",
            &orig.id,
            &format!(
                "Reversed {} with {}",
                orig.entry_number, reversal_entry.entry_number
            ),
        )?;

        self.get_journal_entry(&reversal_entry.id)
    }

    pub fn get_journal_entry(&self, entry_id: &str) -> LedgerResult<JournalEntry> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, entry_number, entry_date, memo, status, source_type, source_id, reversed_by_id, created_at, posted_at
                 FROM journal_entries WHERE id = ?1",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut entry = stmt
            .query_row(params![entry_id], |row| {
                let status_str: String = row.get(4)?;
                Ok(JournalEntry {
                    id: row.get(0)?,
                    entry_number: row.get(1)?,
                    entry_date: row.get(2)?,
                    memo: row.get(3)?,
                    status: EntryStatus::from_str(&status_str).unwrap_or(EntryStatus::Posted),
                    source_type: row.get(5)?,
                    source_id: row.get(6)?,
                    reversed_by_id: row.get(7)?,
                    created_at: row.get(8)?,
                    posted_at: row.get(9)?,
                    lines: Vec::new(),
                    total_debit_cents: 0,
                    total_credit_cents: 0,
                })
            })
            .optional()
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .ok_or_else(|| {
                LedgerError::NotFound(format!("Journal entry '{}' not found", entry_id))
            })?;

        let lines = self.load_lines_for_entry(&entry.id)?;
        entry.total_debit_cents = lines.iter().map(|l| l.debit_cents).sum();
        entry.total_credit_cents = lines.iter().map(|l| l.credit_cents).sum();
        entry.lines = lines;
        Ok(entry)
    }

    fn load_lines_for_entry(&self, entry_id: &str) -> LedgerResult<Vec<JournalLine>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT jl.id, jl.journal_entry_id, jl.line_number, jl.account_id, a.code, a.name,
                        jl.description, jl.debit_cents, jl.credit_cents
                 FROM journal_lines jl
                 JOIN accounts a ON a.id = jl.account_id
                 WHERE jl.journal_entry_id = ?1
                 ORDER BY jl.line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![entry_id], |row| {
                Ok(JournalLine {
                    id: row.get(0)?,
                    journal_entry_id: row.get(1)?,
                    line_number: row.get::<_, i64>(2)? as usize,
                    account_id: row.get(3)?,
                    account_code: row.get(4)?,
                    account_name: row.get(5)?,
                    description: row.get(6)?,
                    debit_cents: row.get(7)?,
                    credit_cents: row.get(8)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn list_journal_entries(
        &self,
        status_filter: Option<EntryStatus>,
        search: Option<&str>,
    ) -> LedgerResult<Vec<JournalEntry>> {
        let status_param = status_filter.map(|s| s.as_str().to_string());
        let search_pattern = search
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", s));

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id FROM journal_entries
                 WHERE (?1 IS NULL OR status = ?1)
                   AND (?2 IS NULL OR entry_number LIKE ?2 OR memo LIKE ?2)
                 ORDER BY entry_date DESC, entry_number DESC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let ids: Vec<String> = stmt
            .query_map(params![status_param, search_pattern], |row| row.get(0))
            .map_err(|e| LedgerError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut entries = Vec::with_capacity(ids.len());
        for id in ids {
            entries.push(self.get_journal_entry(&id)?);
        }
        Ok(entries)
    }

    /// Returns the chronological Account Register for a single account with running balance.
    pub fn get_account_register(
        &self,
        account_id: &str,
        start_date: Option<&str>,
        end_date: Option<&str>,
    ) -> LedgerResult<AccountRegisterReport> {
        let account_with_bal = self.get_account_with_balance(account_id)?;
        let normal_balance = account_with_bal.account.normal_balance;

        let start = match start_date {
            Some(s) if !s.trim().is_empty() => {
                validate_iso_date(s)?;
                s.trim().to_string()
            }
            _ => "0000-01-01".to_string(),
        };
        let end = match end_date {
            Some(s) if !s.trim().is_empty() => {
                validate_iso_date(s)?;
                s.trim().to_string()
            }
            _ => "9999-12-31".to_string(),
        };

        // Calculate opening balance before `start`
        let (prior_debits, prior_credits): (i64, i64) = self
            .sqlite
            .query_row(
                "SELECT
                    COALESCE(SUM(jl.debit_cents), 0),
                    COALESCE(SUM(jl.credit_cents), 0)
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 WHERE jl.account_id = ?1 AND je.status = 'POSTED' AND je.entry_date < ?2",
                params![account_id, start],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let opening_balance_cents = normal_balance.compute_balance(prior_debits, prior_credits);

        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT
                    jl.id,
                    je.id,
                    je.entry_number,
                    je.entry_date,
                    je.memo,
                    jl.description,
                    jl.debit_cents,
                    jl.credit_cents,
                    (
                        SELECT CASE
                            WHEN COUNT(*) > 1 THEN '-SPLIT-'
                            WHEN COUNT(*) = 1 THEN MAX(a2.code || ' · ' || a2.name)
                            ELSE ''
                        END
                        FROM journal_lines jl2
                        JOIN accounts a2 ON a2.id = jl2.account_id
                        WHERE jl2.journal_entry_id = je.id AND jl2.id != jl.id
                    ) AS split_summary,
                    COALESCE(jlc.cleared_status, 'UNCLEARED') AS cleared_status
                 FROM journal_lines jl
                 JOIN journal_entries je ON je.id = jl.journal_entry_id
                 LEFT JOIN journal_line_clearance jlc ON jlc.line_id = jl.id
                 WHERE jl.account_id = ?1
                   AND je.status = 'POSTED'
                   AND je.entry_date >= ?2
                   AND je.entry_date <= ?3
                 ORDER BY je.entry_date ASC, je.entry_number ASC, jl.line_number ASC",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut running = opening_balance_cents;
        let mapped = stmt
            .query_map(params![account_id, start, end], |row| {
                let debit_cents: i64 = row.get(6)?;
                let credit_cents: i64 = row.get(7)?;
                let signed_change_cents = normal_balance.compute_balance(debit_cents, credit_cents);
                running += signed_change_cents;
                Ok(RegisterEntryRow {
                    line_id: row.get(0)?,
                    journal_entry_id: row.get(1)?,
                    entry_number: row.get(2)?,
                    entry_date: row.get(3)?,
                    memo: row.get(4)?,
                    line_description: row.get(5)?,
                    split_account_summary: row.get(8)?,
                    debit_cents,
                    credit_cents,
                    signed_change_cents,
                    running_balance_cents: running,
                    cleared_status: row.get(9)?,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut rows = Vec::new();
        for r in mapped {
            rows.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        Ok(AccountRegisterReport {
            account: account_with_bal,
            opening_balance_cents,
            rows,
            ending_balance_cents: running,
        })
    }

    /// Synchronizes the SQLite transactional tables into the embedded DuckDB analytical engine
    /// so DuckDB OLAP queries execute 100% offline with zero network dependency.
    fn sync_sqlite_to_duckdb(&self) -> LedgerResult<()> {
        self.duckdb
            .execute_batch(
                "DELETE FROM vendor_bills;
                 DELETE FROM invoices;
                 DELETE FROM journal_lines;
                 DELETE FROM journal_entries;
                 DELETE FROM accounts;",
            )
            .map_err(|e| LedgerError::Storage(format!("DuckDB reset failed: {}", e)))?;

        // Sync accounts
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, code, name, account_type, account_subtype, normal_balance,
                            parent_id, description, is_active, is_system, opening_balance_cents, created_at
                     FROM accounts",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            let mut appender = self
                .duckdb
                .appender("accounts")
                .map_err(|e| LedgerError::Storage(format!("DuckDB accounts appender: {}", e)))?;

            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get::<_, String>(7)?,
                        row.get::<_, i64>(8)? != 0,
                        row.get::<_, i64>(9)? != 0,
                        row.get::<_, i64>(10)?,
                        row.get::<_, String>(11)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for r in rows {
                let (
                    id,
                    code,
                    name,
                    account_type,
                    account_subtype,
                    normal_balance,
                    parent_id,
                    description,
                    is_active,
                    is_system,
                    opening_balance_cents,
                    created_at,
                ) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                appender
                    .append_row(duckdb::params![
                        id,
                        code,
                        name,
                        account_type,
                        account_subtype,
                        normal_balance,
                        parent_id,
                        description,
                        is_active,
                        is_system,
                        opening_balance_cents,
                        created_at
                    ])
                    .map_err(|e| LedgerError::Storage(format!("DuckDB append account: {}", e)))?;
            }
            appender
                .flush()
                .map_err(|e| LedgerError::Storage(format!("DuckDB flush accounts: {}", e)))?;
        }

        // Sync journal_entries
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, entry_number, entry_date, memo, status, source_type,
                            source_id, reversed_by_id, created_at, posted_at
                     FROM journal_entries",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            let mut appender = self.duckdb.appender("journal_entries").map_err(|e| {
                LedgerError::Storage(format!("DuckDB journal_entries appender: {}", e))
            })?;

            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get::<_, Option<String>>(7)?,
                        row.get::<_, String>(8)?,
                        row.get::<_, Option<String>>(9)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for r in rows {
                let (
                    id,
                    entry_number,
                    entry_date,
                    memo,
                    status,
                    source_type,
                    source_id,
                    reversed_by_id,
                    created_at,
                    posted_at,
                ) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                appender
                    .append_row(duckdb::params![
                        id,
                        entry_number,
                        entry_date,
                        memo,
                        status,
                        source_type,
                        source_id,
                        reversed_by_id,
                        created_at,
                        posted_at
                    ])
                    .map_err(|e| LedgerError::Storage(format!("DuckDB append entry: {}", e)))?;
            }
            appender
                .flush()
                .map_err(|e| LedgerError::Storage(format!("DuckDB flush entries: {}", e)))?;
        }

        // Sync journal_lines
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, journal_entry_id, line_number, account_id, description, debit_cents, credit_cents
                     FROM journal_lines",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            let mut appender = self.duckdb.appender("journal_lines").map_err(|e| {
                LedgerError::Storage(format!("DuckDB journal_lines appender: {}", e))
            })?;

            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, i64>(6)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for r in rows {
                let (
                    id,
                    journal_entry_id,
                    line_number,
                    account_id,
                    description,
                    debit_cents,
                    credit_cents,
                ) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                appender
                    .append_row(duckdb::params![
                        id,
                        journal_entry_id,
                        line_number,
                        account_id,
                        description,
                        debit_cents,
                        credit_cents
                    ])
                    .map_err(|e| LedgerError::Storage(format!("DuckDB append line: {}", e)))?;
            }
            appender
                .flush()
                .map_err(|e| LedgerError::Storage(format!("DuckDB flush lines: {}", e)))?;
        }

        // Sync invoices
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, invoice_number, customer_id, customer_name, invoice_date,
                            due_date, terms, status, total_cents, amount_paid_cents, balance_due_cents
                     FROM invoices",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            let mut appender = self.duckdb.appender("invoices").map_err(|e| {
                LedgerError::Storage(format!("DuckDB invoices appender: {}", e))
            })?;

            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, String>(7)?,
                        row.get::<_, i64>(8)?,
                        row.get::<_, i64>(9)?,
                        row.get::<_, i64>(10)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for r in rows {
                let (
                    id,
                    invoice_number,
                    customer_id,
                    customer_name,
                    invoice_date,
                    due_date,
                    terms,
                    status,
                    total_cents,
                    amount_paid_cents,
                    balance_due_cents,
                ) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                appender
                    .append_row(duckdb::params![
                        id,
                        invoice_number,
                        customer_id,
                        customer_name,
                        invoice_date,
                        due_date,
                        terms,
                        status,
                        total_cents,
                        amount_paid_cents,
                        balance_due_cents
                    ])
                    .map_err(|e| LedgerError::Storage(format!("DuckDB append invoice: {}", e)))?;
            }
            appender
                .flush()
                .map_err(|e| LedgerError::Storage(format!("DuckDB flush invoices: {}", e)))?;
        }

        // Sync vendor_bills
        {
            let mut stmt = self
                .sqlite
                .prepare(
                    "SELECT id, bill_number, vendor_id, vendor_name, ref_no, bill_date,
                            due_date, terms, status, total_cents, amount_paid_cents, balance_due_cents
                     FROM vendor_bills",
                )
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            let mut appender = self.duckdb.appender("vendor_bills").map_err(|e| {
                LedgerError::Storage(format!("DuckDB vendor_bills appender: {}", e))
            })?;

            let rows = stmt
                .query_map([], |row| {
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
                        row.get::<_, i64>(10)?,
                        row.get::<_, i64>(11)?,
                    ))
                })
                .map_err(|e| LedgerError::Storage(e.to_string()))?;

            for r in rows {
                let (
                    id,
                    bill_number,
                    vendor_id,
                    vendor_name,
                    ref_no,
                    bill_date,
                    due_date,
                    terms,
                    status,
                    total_cents,
                    amount_paid_cents,
                    balance_due_cents,
                ) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
                appender
                    .append_row(duckdb::params![
                        id,
                        bill_number,
                        vendor_id,
                        vendor_name,
                        ref_no,
                        bill_date,
                        due_date,
                        terms,
                        status,
                        total_cents,
                        amount_paid_cents,
                        balance_due_cents
                    ])
                    .map_err(|e| LedgerError::Storage(format!("DuckDB append bill: {}", e)))?;
            }
            appender
                .flush()
                .map_err(|e| LedgerError::Storage(format!("DuckDB flush vendor_bills: {}", e)))?;
        }

        Ok(())
    }

    /// Generates a Trial Balance report as of `as_of_date` using either `ReportEngine::Sqlite` or `ReportEngine::DuckDb`.
    pub fn get_trial_balance(
        &self,
        as_of_date: &str,
        engine: ReportEngine,
    ) -> LedgerResult<TrialBalanceReport> {
        let date_bound = if as_of_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(as_of_date)?;
            as_of_date.trim().to_string()
        };

        match engine {
            ReportEngine::Sqlite => self.get_trial_balance_sqlite(&date_bound),
            ReportEngine::DuckDb => self.get_trial_balance_duckdb(&date_bound),
        }
    }

    fn get_trial_balance_sqlite(&self, as_of_date: &str) -> LedgerResult<TrialBalanceReport> {
        let timer = Instant::now();

        let sql = "
            SELECT
                a.id,
                a.code,
                a.name,
                a.account_type,
                a.account_subtype,
                a.normal_balance,
                COALESCE(SUM(CASE WHEN je.status = 'POSTED' AND je.entry_date <= ?1 THEN jl.debit_cents ELSE 0 END), 0) AS raw_debits,
                COALESCE(SUM(CASE WHEN je.status = 'POSTED' AND je.entry_date <= ?1 THEN jl.credit_cents ELSE 0 END), 0) AS raw_credits
            FROM accounts a
            LEFT JOIN journal_lines jl ON jl.account_id = a.id
            LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
            GROUP BY a.id
            HAVING raw_debits > 0 OR raw_credits > 0
            ORDER BY a.code ASC
        ";

        let mut stmt = self
            .sqlite
            .prepare(sql)
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mapped = stmt
            .query_map(params![as_of_date], |row| {
                let account_type_str: String = row.get(3)?;
                let account_subtype_str: String = row.get(4)?;
                let normal_balance_str: String = row.get(5)?;
                let raw_debit_cents: i64 = row.get(6)?;
                let raw_credit_cents: i64 = row.get(7)?;
                let net = raw_debit_cents - raw_credit_cents;
                let (debit_balance_cents, credit_balance_cents) = if net >= 0 {
                    (net, 0)
                } else {
                    (0, -net)
                };

                let account_type =
                    AccountType::from_str(&account_type_str).unwrap_or(AccountType::Asset);
                let account_subtype =
                    AccountSubtype::from_str(&account_subtype_str).unwrap_or(AccountSubtype::Bank);
                let normal_balance = NormalBalance::from_str(&normal_balance_str)
                    .unwrap_or_else(|_| account_type.normal_balance());

                Ok(TrialBalanceRow {
                    account_id: row.get(0)?,
                    account_code: row.get(1)?,
                    account_name: row.get(2)?,
                    account_type,
                    account_subtype,
                    normal_balance,
                    raw_debit_cents,
                    raw_credit_cents,
                    debit_balance_cents,
                    credit_balance_cents,
                })
            })
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let mut rows = Vec::new();
        for r in mapped {
            rows.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        let total_debit_cents: i64 = rows.iter().map(|r| r.debit_balance_cents).sum();
        let total_credit_cents: i64 = rows.iter().map(|r| r.credit_balance_cents).sum();
        let execution_time_us = timer.elapsed().as_micros() as u64;

        Ok(TrialBalanceReport {
            engine: ReportEngine::Sqlite,
            as_of_date: as_of_date.to_string(),
            execution_time_us,
            rows,
            total_debit_cents,
            total_credit_cents,
            is_balanced: total_debit_cents == total_credit_cents,
        })
    }

    fn get_trial_balance_duckdb(&self, as_of_date: &str) -> LedgerResult<TrialBalanceReport> {
        self.sync_sqlite_to_duckdb()?;
        let timer = Instant::now();

        let sql = "
            SELECT
                a.id,
                a.code,
                a.name,
                a.account_type,
                a.account_subtype,
                a.normal_balance,
                CAST(COALESCE(SUM(jl.debit_cents) FILTER (WHERE je.status = 'POSTED' AND je.entry_date <= ?), 0) AS BIGINT) AS raw_debits,
                CAST(COALESCE(SUM(jl.credit_cents) FILTER (WHERE je.status = 'POSTED' AND je.entry_date <= ?), 0) AS BIGINT) AS raw_credits
            FROM accounts a
            LEFT JOIN journal_lines jl ON jl.account_id = a.id
            LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
            GROUP BY a.id, a.code, a.name, a.account_type, a.account_subtype, a.normal_balance
            HAVING raw_debits > 0 OR raw_credits > 0
            ORDER BY a.code ASC
        ";

        let mut stmt = self
            .duckdb
            .prepare(sql)
            .map_err(|e| LedgerError::Storage(format!("DuckDB prepare failed: {}", e)))?;

        let mapped = stmt
            .query_map(duckdb::params![as_of_date, as_of_date], |row| {
                let account_type_str: String = row.get(3)?;
                let account_subtype_str: String = row.get(4)?;
                let normal_balance_str: String = row.get(5)?;
                let raw_debit_cents: i64 = row.get(6)?;
                let raw_credit_cents: i64 = row.get(7)?;
                let net = raw_debit_cents - raw_credit_cents;
                let (debit_balance_cents, credit_balance_cents) = if net >= 0 {
                    (net, 0)
                } else {
                    (0, -net)
                };

                let account_type =
                    AccountType::from_str(&account_type_str).unwrap_or(AccountType::Asset);
                let account_subtype =
                    AccountSubtype::from_str(&account_subtype_str).unwrap_or(AccountSubtype::Bank);
                let normal_balance = NormalBalance::from_str(&normal_balance_str)
                    .unwrap_or_else(|_| account_type.normal_balance());

                Ok(TrialBalanceRow {
                    account_id: row.get(0)?,
                    account_code: row.get(1)?,
                    account_name: row.get(2)?,
                    account_type,
                    account_subtype,
                    normal_balance,
                    raw_debit_cents,
                    raw_credit_cents,
                    debit_balance_cents,
                    credit_balance_cents,
                })
            })
            .map_err(|e| LedgerError::Storage(format!("DuckDB query failed: {}", e)))?;

        let mut rows = Vec::new();
        for r in mapped {
            rows.push(r.map_err(|e| LedgerError::Storage(e.to_string()))?);
        }

        let total_debit_cents: i64 = rows.iter().map(|r| r.debit_balance_cents).sum();
        let total_credit_cents: i64 = rows.iter().map(|r| r.credit_balance_cents).sum();
        let execution_time_us = timer.elapsed().as_micros() as u64;

        Ok(TrialBalanceReport {
            engine: ReportEngine::DuckDb,
            as_of_date: as_of_date.to_string(),
            execution_time_us,
            rows,
            total_debit_cents,
            total_credit_cents,
            is_balanced: total_debit_cents == total_credit_cents,
        })
    }

    /// Generates a General Ledger Detail report across `[start_date, end_date]` using either SQLite or DuckDB.
    pub fn get_general_ledger_report(
        &self,
        start_date: &str,
        end_date: &str,
        engine: ReportEngine,
    ) -> LedgerResult<GeneralLedgerReport> {
        let start = if start_date.trim().is_empty() {
            "0000-01-01".to_string()
        } else {
            validate_iso_date(start_date)?;
            start_date.trim().to_string()
        };
        let end = if end_date.trim().is_empty() {
            Utc::now().format("%Y-%m-%d").to_string()
        } else {
            validate_iso_date(end_date)?;
            end_date.trim().to_string()
        };

        match engine {
            ReportEngine::Sqlite => self.get_general_ledger_sqlite(&start, &end),
            ReportEngine::DuckDb => self.get_general_ledger_duckdb(&start, &end),
        }
    }

    fn get_general_ledger_sqlite(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<GeneralLedgerReport> {
        let timer = Instant::now();
        let accounts = self.list_accounts_with_balances(true, Some(end_date))?;

        let mut sections = Vec::new();
        let mut grand_total_debit_cents = 0i64;
        let mut grand_total_credit_cents = 0i64;

        for acc_bal in accounts {
            let reg = self.get_account_register(
                &acc_bal.account.id,
                Some(start_date),
                Some(end_date),
            )?;
            if reg.opening_balance_cents == 0 && reg.rows.is_empty() {
                continue;
            }
            let section_debits: i64 = reg.rows.iter().map(|r| r.debit_cents).sum();
            let section_credits: i64 = reg.rows.iter().map(|r| r.credit_cents).sum();
            grand_total_debit_cents += section_debits;
            grand_total_credit_cents += section_credits;

            sections.push(GeneralLedgerAccountSection {
                account_id: acc_bal.account.id,
                account_code: acc_bal.account.code,
                account_name: acc_bal.account.name,
                account_type: acc_bal.account.account_type,
                normal_balance: acc_bal.account.normal_balance,
                opening_balance_cents: reg.opening_balance_cents,
                lines: reg.rows,
                total_debit_cents: section_debits,
                total_credit_cents: section_credits,
                ending_balance_cents: reg.ending_balance_cents,
            });
        }

        let execution_time_us = timer.elapsed().as_micros() as u64;
        Ok(GeneralLedgerReport {
            engine: ReportEngine::Sqlite,
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            execution_time_us,
            sections,
            grand_total_debit_cents,
            grand_total_credit_cents,
        })
    }

    fn get_general_ledger_duckdb(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> LedgerResult<GeneralLedgerReport> {
        self.sync_sqlite_to_duckdb()?;
        let timer = Instant::now();

        // 1. Query opening balances & account headers via DuckDB FILTER aggregation
        let acct_sql = "
            SELECT
                a.id,
                a.code,
                a.name,
                a.account_type,
                a.normal_balance,
                CAST(COALESCE(SUM(jl.debit_cents) FILTER (WHERE je.status = 'POSTED' AND je.entry_date < ?), 0) AS BIGINT) AS prior_debits,
                CAST(COALESCE(SUM(jl.credit_cents) FILTER (WHERE je.status = 'POSTED' AND je.entry_date < ?), 0) AS BIGINT) AS prior_credits,
                CAST(COALESCE(COUNT(jl.id) FILTER (WHERE je.status = 'POSTED' AND je.entry_date >= ? AND je.entry_date <= ?), 0) AS BIGINT) AS period_count
            FROM accounts a
            LEFT JOIN journal_lines jl ON jl.account_id = a.id
            LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
            GROUP BY a.id, a.code, a.name, a.account_type, a.normal_balance
            ORDER BY a.code ASC
        ";

        let mut acct_stmt = self
            .duckdb
            .prepare(acct_sql)
            .map_err(|e| LedgerError::Storage(format!("DuckDB GL acct prepare: {}", e)))?;

        struct AcctHeader {
            id: String,
            code: String,
            name: String,
            account_type: AccountType,
            normal_balance: NormalBalance,
            opening_balance_cents: i64,
        }

        let mut headers = Vec::new();
        let acct_rows = acct_stmt
            .query_map(
                duckdb::params![start_date, start_date, start_date, end_date],
                |row| {
                    let id: String = row.get(0)?;
                    let code: String = row.get(1)?;
                    let name: String = row.get(2)?;
                    let account_type_str: String = row.get(3)?;
                    let normal_balance_str: String = row.get(4)?;
                    let prior_debits: i64 = row.get(5)?;
                    let prior_credits: i64 = row.get(6)?;
                    let period_count: i64 = row.get(7)?;

                    let account_type =
                        AccountType::from_str(&account_type_str).unwrap_or(AccountType::Asset);
                    let normal_balance = NormalBalance::from_str(&normal_balance_str)
                        .unwrap_or_else(|_| account_type.normal_balance());
                    let opening_balance_cents =
                        normal_balance.compute_balance(prior_debits, prior_credits);

                    Ok((
                        AcctHeader {
                            id,
                            code,
                            name,
                            account_type,
                            normal_balance,
                            opening_balance_cents,
                        },
                        period_count,
                    ))
                },
            )
            .map_err(|e| LedgerError::Storage(format!("DuckDB GL acct query: {}", e)))?;

        for r in acct_rows {
            let (hdr, period_count) = r.map_err(|e| LedgerError::Storage(e.to_string()))?;
            if hdr.opening_balance_cents != 0 || period_count > 0 {
                headers.push(hdr);
            }
        }

        // 2. Query period lines via DuckDB analytical query
        let lines_sql = "
            SELECT
                jl.account_id,
                jl.id,
                je.id,
                je.entry_number,
                je.entry_date,
                je.memo,
                jl.description,
                jl.debit_cents,
                jl.credit_cents,
                COALESCE((
                    SELECT CASE
                        WHEN COUNT(*) > 1 THEN '-SPLIT-'
                        WHEN COUNT(*) = 1 THEN MAX(a2.code || ' · ' || a2.name)
                        ELSE ''
                    END
                    FROM journal_lines jl2
                    JOIN accounts a2 ON a2.id = jl2.account_id
                    WHERE jl2.journal_entry_id = je.id AND jl2.id != jl.id
                ), '') AS split_summary
            FROM journal_lines jl
            JOIN journal_entries je ON je.id = jl.journal_entry_id
            WHERE je.status = 'POSTED'
              AND je.entry_date >= ?
              AND je.entry_date <= ?
            ORDER BY jl.account_id ASC, je.entry_date ASC, je.entry_number ASC, jl.line_number ASC
        ";

        let mut lines_stmt = self
            .duckdb
            .prepare(lines_sql)
            .map_err(|e| LedgerError::Storage(format!("DuckDB GL lines prepare: {}", e)))?;

        let raw_lines = lines_stmt
            .query_map(duckdb::params![start_date, end_date], |row| {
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
            .map_err(|e| LedgerError::Storage(format!("DuckDB GL lines query: {}", e)))?;

        let mut by_account: HashMap<
            String,
            Vec<(String, String, String, String, String, String, i64, i64, String)>,
        > = HashMap::new();

        for r in raw_lines {
            let (acc_id, line_id, je_id, entry_num, entry_date, memo, desc, dr, cr, split) =
                r.map_err(|e| LedgerError::Storage(e.to_string()))?;
            by_account.entry(acc_id).or_default().push((
                line_id, je_id, entry_num, entry_date, memo, desc, dr, cr, split,
            ));
        }

        let mut sections = Vec::new();
        let mut grand_total_debit_cents = 0i64;
        let mut grand_total_credit_cents = 0i64;

        let mut clearance_map: HashMap<String, String> = HashMap::new();
        if let Ok(mut clr_stmt) = self
            .sqlite
            .prepare("SELECT line_id, cleared_status FROM journal_line_clearance")
        {
            if let Ok(clr_rows) = clr_stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }) {
                for cr in clr_rows.flatten() {
                    clearance_map.insert(cr.0, cr.1);
                }
            }
        }

        for hdr in headers {
            let mut running = hdr.opening_balance_cents;
            let mut rows = Vec::new();
            let mut section_debits = 0i64;
            let mut section_credits = 0i64;

            if let Some(acct_lines) = by_account.remove(&hdr.id) {
                for (line_id, je_id, entry_num, entry_date, memo, desc, dr, cr, split) in
                    acct_lines
                {
                    let signed_change_cents = hdr.normal_balance.compute_balance(dr, cr);
                    running += signed_change_cents;
                    section_debits += dr;
                    section_credits += cr;
                    let cleared_status = clearance_map
                        .get(&line_id)
                        .cloned()
                        .unwrap_or_else(|| "UNCLEARED".to_string());

                    rows.push(RegisterEntryRow {
                        line_id,
                        journal_entry_id: je_id,
                        entry_number: entry_num,
                        entry_date,
                        memo,
                        line_description: desc,
                        split_account_summary: split,
                        debit_cents: dr,
                        credit_cents: cr,
                        signed_change_cents,
                        running_balance_cents: running,
                        cleared_status,
                    });
                }
            }

            grand_total_debit_cents += section_debits;
            grand_total_credit_cents += section_credits;

            sections.push(GeneralLedgerAccountSection {
                account_id: hdr.id,
                account_code: hdr.code,
                account_name: hdr.name,
                account_type: hdr.account_type,
                normal_balance: hdr.normal_balance,
                opening_balance_cents: hdr.opening_balance_cents,
                lines: rows,
                total_debit_cents: section_debits,
                total_credit_cents: section_credits,
                ending_balance_cents: running,
            });
        }

        let execution_time_us = timer.elapsed().as_micros() as u64;
        Ok(GeneralLedgerReport {
            engine: ReportEngine::DuckDb,
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            execution_time_us,
            sections,
            grand_total_debit_cents,
            grand_total_credit_cents,
        })
    }

    pub fn list_audit_logs(&self, limit: usize) -> LedgerResult<Vec<AuditLogEntry>> {
        let mut stmt = self
            .sqlite
            .prepare(
                "SELECT id, event_type, entity_type, entity_id, summary, created_at
                 FROM audit_log
                 ORDER BY created_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| LedgerError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(AuditLogEntry {
                    id: row.get(0)?,
                    event_type: row.get(1)?,
                    entity_type: row.get(2)?,
                    entity_id: row.get(3)?,
                    summary: row.get(4)?,
                    created_at: row.get(5)?,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_company_init_and_dual_engine_reports_match() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        let meta = storage
            .init_company(InitCompanyInput {
                name: "Northstar Engineering LLC".to_string(),
                legal_name: "Northstar Engineering LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        assert_eq!(meta.name, "Northstar Engineering LLC");

        // Compare SQLite and DuckDB Trial Balance reports
        let tb_sqlite = storage
            .get_trial_balance("2026-12-31", ReportEngine::Sqlite)
            .unwrap();
        let tb_duckdb = storage
            .get_trial_balance("2026-12-31", ReportEngine::DuckDb)
            .unwrap();

        assert!(tb_sqlite.is_balanced);
        assert!(tb_duckdb.is_balanced);
        assert!(tb_sqlite.total_debit_cents > 0);
        assert_eq!(tb_sqlite.total_debit_cents, tb_duckdb.total_debit_cents);
        assert_eq!(tb_sqlite.total_credit_cents, tb_duckdb.total_credit_cents);
        assert_eq!(tb_sqlite.rows, tb_duckdb.rows);

        // Compare SQLite and DuckDB General Ledger reports
        let gl_sqlite = storage
            .get_general_ledger_report("2026-10-01", "2026-10-31", ReportEngine::Sqlite)
            .unwrap();
        let gl_duckdb = storage
            .get_general_ledger_report("2026-10-01", "2026-10-31", ReportEngine::DuckDb)
            .unwrap();

        assert_eq!(
            gl_sqlite.grand_total_debit_cents,
            gl_duckdb.grand_total_debit_cents
        );
        assert_eq!(
            gl_sqlite.grand_total_credit_cents,
            gl_duckdb.grand_total_credit_cents
        );
        assert_eq!(gl_sqlite.sections, gl_duckdb.sections);
    }

    #[test]
    fn test_opening_balance_and_reversal_workflow() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Test Co".to_string(),
                legal_name: "Test Co".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::Blank,
                seed_sample_data: false,
            })
            .unwrap();

        // Create a checking account with $10,000.00 opening balance
        let checking = storage
            .create_account(NewAccountInput {
                code: "1010".to_string(),
                name: "Primary Checking".to_string(),
                account_subtype: AccountSubtype::Bank,
                parent_id: None,
                description: "Main bank account".to_string(),
                opening_balance_cents: 1_000_000,
                opening_balance_date: Some("2026-01-01".to_string()),
            })
            .unwrap();

        assert_eq!(checking.balance_cents, 1_000_000);

        // Create an expense account
        let rent = storage
            .create_account(NewAccountInput {
                code: "6100".to_string(),
                name: "Office Rent".to_string(),
                account_subtype: AccountSubtype::Expense,
                parent_id: None,
                description: "Monthly rent".to_string(),
                opening_balance_cents: 0,
                opening_balance_date: None,
            })
            .unwrap();

        // Post a $2,000 rent payment journal entry
        let je = storage
            .create_journal_entry(NewJournalEntryInput {
                entry_number: None,
                entry_date: "2026-01-15".to_string(),
                memo: "January rent".to_string(),
                post_immediately: true,
                source_type: None,
                lines: vec![
                    NewJournalLineInput {
                        account_id: rent.account.id.clone(),
                        description: "Jan rent".to_string(),
                        debit_cents: 200_000,
                        credit_cents: 0,
                    },
                    NewJournalLineInput {
                        account_id: checking.account.id.clone(),
                        description: "Check #101".to_string(),
                        debit_cents: 0,
                        credit_cents: 200_000,
                    },
                ],
            })
            .unwrap();

        let checking_after = storage.get_account_with_balance(&checking.account.id).unwrap();
        assert_eq!(checking_after.balance_cents, 800_000);

        // Reverse the entry
        let reversal = storage
            .reverse_journal_entry(&je.id, "2026-01-16")
            .unwrap();
        assert_eq!(reversal.source_type, "REVERSAL");

        let checking_restored = storage.get_account_with_balance(&checking.account.id).unwrap();
        assert_eq!(checking_restored.balance_cents, 1_000_000);
    }

    #[test]
    fn test_financial_statements_sqlite_and_duckdb_parity() {
        use ledger_core::AccountingBasis;

        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Northstar Engineering LLC".to_string(),
                legal_name: "Northstar Engineering LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        // 1. Profit & Loss (Accrual & Cash)
        let pnl_sqlite = storage
            .get_profit_and_loss(
                "2026-10-01",
                "2026-10-31",
                AccountingBasis::Accrual,
                ReportEngine::Sqlite,
            )
            .unwrap();
        let pnl_duck = storage
            .get_profit_and_loss(
                "2026-10-01",
                "2026-10-31",
                AccountingBasis::Accrual,
                ReportEngine::DuckDb,
            )
            .unwrap();

        assert_eq!(pnl_sqlite.total_income_cents, 1_850_000);
        assert_eq!(pnl_sqlite.net_income_cents, pnl_duck.net_income_cents);
        assert_eq!(pnl_sqlite.income_rows, pnl_duck.income_rows);
        assert_eq!(pnl_sqlite.expense_rows, pnl_duck.expense_rows);

        // Cash basis excludes pure non-cash accruals (JE-0004 Invoice & JE-0006 Bill)
        let pnl_cash_sqlite = storage
            .get_profit_and_loss(
                "2026-10-01",
                "2026-10-31",
                AccountingBasis::Cash,
                ReportEngine::Sqlite,
            )
            .unwrap();
        let pnl_cash_duck = storage
            .get_profit_and_loss(
                "2026-10-01",
                "2026-10-31",
                AccountingBasis::Cash,
                ReportEngine::DuckDb,
            )
            .unwrap();
        assert_eq!(pnl_cash_sqlite.net_income_cents, pnl_cash_duck.net_income_cents);

        // 2. Balance Sheet (Accrual & Cash) — Assets == Liabilities + Equity
        let bs_sqlite = storage
            .get_balance_sheet("2026-10-31", AccountingBasis::Accrual, ReportEngine::Sqlite)
            .unwrap();
        let bs_duck = storage
            .get_balance_sheet("2026-10-31", AccountingBasis::Accrual, ReportEngine::DuckDb)
            .unwrap();

        assert!(bs_sqlite.is_balanced);
        assert!(bs_duck.is_balanced);
        assert_eq!(bs_sqlite.total_assets_cents, bs_duck.total_assets_cents);
        assert_eq!(
            bs_sqlite.total_liabilities_and_equity_cents,
            bs_duck.total_liabilities_and_equity_cents
        );
        assert_eq!(bs_sqlite.net_income_ytd_cents, pnl_sqlite.net_income_cents);

        // 3. Statement of Cash Flows
        let cf_sqlite = storage
            .get_cash_flow_statement("2026-10-01", "2026-10-31", ReportEngine::Sqlite)
            .unwrap();
        let cf_duck = storage
            .get_cash_flow_statement("2026-10-01", "2026-10-31", ReportEngine::DuckDb)
            .unwrap();

        assert_eq!(
            cf_sqlite.beginning_cash_cents + cf_sqlite.net_cash_change_cents,
            cf_sqlite.ending_cash_cents
        );
        assert_eq!(cf_sqlite.ending_cash_cents, cf_duck.ending_cash_cents);
        assert_eq!(cf_sqlite.net_cash_change_cents, cf_duck.net_cash_change_cents);
    }

    #[test]
    fn test_quickbooks_iif_and_qbo_import_export_roundtrip() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Test Co".to_string(),
                legal_name: "Test Co".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::Blank,
                seed_sample_data: false,
            })
            .unwrap();

        let (file_name, iif_content) = LedgerStorage::generate_sample_qb_file("IIF");
        let preview = storage.preview_qb_import(&file_name, &iif_content).unwrap();

        assert_eq!(preview.detected_format, "IIF");
        assert!(preview.is_balanced);
        assert!(preview.accounts.len() >= 8);
        assert!(preview.transactions.len() >= 3);

        let commit = storage
            .commit_qb_import(preview, true, Some("Imported IIF Co".to_string()))
            .unwrap();
        assert!(commit.is_trial_balance_verified);
        assert!(commit.imported_transactions >= 3);
        assert!(commit.imported_entities >= 4);

        // Also import QBO Web Connect feed on top
        let (qbo_name, qbo_content) = LedgerStorage::generate_sample_qb_file("QBO");
        let qbo_preview = storage.preview_qb_import(&qbo_name, &qbo_content).unwrap();
        assert_eq!(qbo_preview.detected_format, "QBO_OFX");
        assert!(qbo_preview.is_balanced);

        let qbo_commit = storage
            .commit_qb_import(qbo_preview, false, None)
            .unwrap();
        assert!(qbo_commit.is_trial_balance_verified);
        assert_eq!(qbo_commit.imported_transactions, 3);

        // Verify IIF export works
        let exported = storage.export_company_to_iif().unwrap();
        assert!(exported.contains("!ACCNT\tNAME\tACCNTTYPE"));
        assert!(exported.contains("!TRNS\tTRNSTYPE"));
    }

    #[test]
    fn test_order_to_cash_invoicing_payments_deposits_and_ar_aging() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Northstar Engineering LLC".to_string(),
                legal_name: "Northstar Engineering LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        // 1. Verify seeded A/R Aging parity across SQLite and DuckDB
        let aging_sqlite = storage
            .get_ar_aging_report("2026-12-31", ReportEngine::Sqlite)
            .unwrap();
        let aging_duck = storage
            .get_ar_aging_report("2026-12-31", ReportEngine::DuckDb)
            .unwrap();

        assert_eq!(aging_sqlite.grand_total_cents, aging_duck.grand_total_cents);
        assert_eq!(aging_sqlite.customer_rows, aging_duck.customer_rows);
        assert_eq!(aging_sqlite.invoice_rows, aging_duck.invoice_rows);
        assert!(aging_sqlite.grand_total_cents > 0);

        // 2. Verify Undeposited Funds payment can be batched into a Bank Deposit
        let undeposited = storage.list_customer_payments(true).unwrap();
        assert_eq!(undeposited.len(), 1);
        assert_eq!(undeposited[0].total_amount_cents, 225_000);

        let checking_id = storage
            .list_accounts_with_balances(false, None)
            .unwrap()
            .into_iter()
            .find(|a| a.account.code == "1000")
            .unwrap()
            .account
            .id;

        let dep = storage
            .create_bank_deposit(ledger_core::NewBankDepositInput {
                deposit_date: "2026-11-05".to_string(),
                bank_account_id: checking_id,
                memo: "Batch deposit of customer checks".to_string(),
                payment_ids: vec![undeposited[0].id.clone()],
                fee_account_id: None,
                fee_cents: 1_500, // $15.00 bank processing fee
            })
            .unwrap();

        assert_eq!(dep.gross_deposit_cents, 225_000);
        assert_eq!(dep.net_deposit_cents, 223_500);

        // Undeposited funds queue is now empty and Trial Balance remains 100% balanced
        assert!(storage.list_customer_payments(true).unwrap().is_empty());
        let tb = storage
            .get_trial_balance("2026-12-31", ReportEngine::DuckDb)
            .unwrap();
        assert!(tb.is_balanced);
    }

    #[test]
    fn test_encrypted_qbb_backup_unlock_and_import() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Encrypted QBB Test Co".to_string(),
                legal_name: "Encrypted QBB Test Co".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();

        let (file_name, qbb_content) = LedgerStorage::generate_sample_qb_file("QBB_ENCRYPTED");
        assert!(file_name.ends_with(".qbb"));
        assert!(qbb_content.starts_with("QBB_BASE64:"));

        // 1. Without password -> PASSWORD_REQUIRED
        let locked_preview = storage
            .preview_qb_import_with_password(&file_name, &qbb_content, None)
            .unwrap();
        assert!(locked_preview.is_encrypted);
        assert_eq!(locked_preview.encryption_status, "PASSWORD_REQUIRED");
        assert!(locked_preview.transactions.is_empty());

        // 2. With invalid password -> INVALID_PASSWORD
        let bad_pw_preview = storage
            .preview_qb_import_with_password(&file_name, &qbb_content, Some("wrong-pass"))
            .unwrap();
        assert!(bad_pw_preview.is_encrypted);
        assert_eq!(bad_pw_preview.encryption_status, "INVALID_PASSWORD");
        assert!(bad_pw_preview.transactions.is_empty());

        // 3. With valid password ("quickbooks123") -> UNLOCKED and all accounts/entities/transactions staged
        let unlocked_preview = storage
            .preview_qb_import_with_password(&file_name, &qbb_content, Some("quickbooks123"))
            .unwrap();
        assert!(unlocked_preview.is_encrypted);
        assert_eq!(unlocked_preview.encryption_status, "UNLOCKED");
        assert_eq!(unlocked_preview.detected_format, "QBB_ENCRYPTED");
        assert!(unlocked_preview.is_balanced);
        assert_eq!(unlocked_preview.transactions.len(), 5);
        assert!(!unlocked_preview.accounts.is_empty());

        let commit = storage
            .commit_qb_import(unlocked_preview, false, None)
            .unwrap();
        assert_eq!(commit.imported_transactions, 5);
        assert!(commit.is_trial_balance_verified);

        // 4. Verify exporting company to encrypted .QBB and round-tripping
        let exported_qbb_b64 = storage
            .export_company_to_qbb(Some("my-vault-key-2026"))
            .unwrap();
        let roundtrip_preview = storage
            .preview_qb_import_with_password(
                "exported_backup.qbb",
                &format!("QBB_BASE64:{}", exported_qbb_b64),
                Some("my-vault-key-2026"),
            )
            .unwrap();
        assert_eq!(roundtrip_preview.encryption_status, "UNLOCKED");
        assert!(roundtrip_preview.is_balanced);
        assert_eq!(roundtrip_preview.transactions.len(), 5);
    }

    #[test]
    fn test_procure_to_pay_bills_payments_checks_ap_aging_and_1099() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Cascade Systems LLC".to_string(),
                legal_name: "Cascade Systems LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        // 1. Verify SQLite and DuckDB A/P Aging match 100%
        let ap_sqlite = storage
            .get_ap_aging_report("2026-12-31", ReportEngine::Sqlite)
            .unwrap();
        let ap_duck = storage
            .get_ap_aging_report("2026-12-31", ReportEngine::DuckDb)
            .unwrap();

        assert_eq!(ap_sqlite.grand_total_cents, ap_duck.grand_total_cents);
        assert_eq!(ap_sqlite.vendor_rows, ap_duck.vendor_rows);
        assert_eq!(ap_sqlite.bill_rows, ap_duck.bill_rows);
        // BILL-1001 ($1,450.00 open) + BILL-1002 ($1,400.00 open after $1,800 payment) = $2,850.00 (285_000 cents)
        assert_eq!(ap_sqlite.grand_total_cents, 285_000);

        // 2. Verify 1099-NEC contractor report ($1,800 bill payment + $450 direct check = $2,250.00 >= $600 threshold)
        let rpt_1099 = storage
            .get_vendor_1099_report("2026-01-01", "2026-12-31")
            .unwrap();
        assert_eq!(rpt_1099.reportable_vendor_count, 1);
        assert_eq!(rpt_1099.total_1099_disbursed_cents, 225_000);
        assert!(rpt_1099.rows[0].meets_threshold);

        // 3. Verify Trial Balance remains 100% balanced
        let tb = storage
            .get_trial_balance("2026-12-31", ReportEngine::DuckDb)
            .unwrap();
        assert!(tb.is_balanced);

        // 4. Verify re-initializing company or committing a QuickBooks import (both Merge and New Company modes)
        //    on a database with sub-accounts, Customer:Job hierarchies, invoices, and bills never triggers FK errors.
        let (sample_name, sample_iif) = LedgerStorage::generate_sample_qb_file("IIF");
        let preview_merge = storage.preview_qb_import(&sample_name, &sample_iif).unwrap();
        let res_merge = storage
            .commit_qb_import(preview_merge.clone(), false, None)
            .expect("commit_qb_import merge mode should succeed");
        assert!(res_merge.is_trial_balance_verified);

        let res_new_co = storage
            .commit_qb_import(preview_merge, true, Some("Imported Clean Co".to_string()))
            .expect("commit_qb_import create_new_company mode should succeed without FK error");
        assert!(res_new_co.is_trial_balance_verified);
        assert!(!storage.list_purchase_orders().unwrap().is_empty());
        assert!(!storage.list_estimates().unwrap().is_empty());

        let qbb_path = "/home/jts/Downloads/EquadentV2017_08Apr17_2 Restore 03.09.25 (Backup Nov 03,2026  09 36 AM).QBB";
        if std::path::Path::new(qbb_path).exists() {
            use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
            use std::io::Read;
            let mut f = std::fs::File::open(qbb_path).unwrap();
            let mut buf = vec![0u8; 24 * 1024 * 1024];
            let n = f.read(&mut buf).unwrap();
            buf.truncate(n);
            let b64_content = format!("QBB_BASE64:{}", BASE64.encode(&buf));

            // Seed full sample data again so sub-accounts and Customer:Jobs are populated
            storage
                .init_company(InitCompanyInput {
                    name: "Pre-Import Seeded Co".to_string(),
                    legal_name: "Pre-Import Seeded Co".to_string(),
                    currency_code: "USD".to_string(),
                    fiscal_year_start_month: 1,
                    template: ChartTemplate::ServiceBusiness,
                    seed_sample_data: true,
                })
                .unwrap();

            let eq_preview = storage
                .preview_qb_import_with_password("Equadent.QBB", &b64_content, Some("test"))
                .unwrap();
            assert!(eq_preview.is_balanced);
            assert!(eq_preview.accounts.len() >= 90);

            // Commit in Merge mode
            let eq_merge = storage
                .commit_qb_import(eq_preview.clone(), false, None)
                .expect("Equadent QBB merge commit should succeed");
            assert!(eq_merge.is_trial_balance_verified);

            // Commit in Create New Company mode
            let eq_new = storage
                .commit_qb_import(eq_preview, true, Some("Equadent Inc.".to_string()))
                .expect("Equadent QBB new company commit should succeed");
            assert!(eq_new.is_trial_balance_verified);
            assert!(eq_new.imported_accounts >= 90);
            assert!(eq_new.imported_entities >= 200);
            assert!(eq_new.imported_transactions >= 100);
            assert!(!storage.list_invoices(None, None).unwrap().is_empty());
            assert!(!storage.list_vendor_bills(None, None).unwrap().is_empty());
            assert!(!storage.list_purchase_orders().unwrap().is_empty());
            assert!(!storage.list_customer_payments(false).unwrap().is_empty());
            assert!(!storage.list_direct_disbursements().unwrap().is_empty());
            assert!(!storage.list_items().unwrap().is_empty());
            assert!(storage.list_customers().unwrap().len() >= 15);
            assert!(storage.list_vendors().unwrap().len() >= 100);

            // Verify inventory items have complete product data (cost, sales price, GL accounts, QOH)
            let imported_items = storage.list_items().unwrap();
            let first_item = &imported_items[0];
            assert!(first_item.purchase_cost_cents > 0);
            assert!(first_item.sales_price_cents > 0);
            assert!(first_item.quantity_on_hand > 0);
            assert!(first_item.income_account_id.is_some());
            assert!(first_item.expense_account_id.is_some());
            assert!(first_item.asset_account_id.is_some());

            let inv_val = storage.get_inventory_valuation_report("2026-12-31").unwrap();
            assert!(!inv_val.rows.is_empty());
            assert!(inv_val.total_quantity > 0);
            assert!(inv_val.total_asset_value_cents > 0);

            // Verify editing an existing product in-place by id (including renaming SKU and updating stock/cost)
            let edited = storage
                .create_catalog_item(ledger_core::NewCatalogItemInput {
                    id: Some(first_item.id.clone()),
                    name: format!("{}-PRO", first_item.name),
                    item_type: "INVENTORY".to_string(),
                    description: "Updated Dental Surgical Kit".to_string(),
                    sales_price_cents: 24_500,
                    purchase_cost_cents: 14_000,
                    income_account_id: first_item.income_account_id.clone(),
                    expense_account_id: first_item.expense_account_id.clone(),
                    asset_account_id: first_item.asset_account_id.clone(),
                    quantity_on_hand: Some(42),
                    reorder_point: Some(10),
                    is_taxable: true,
                })
                .unwrap();
            assert_eq!(edited.id, first_item.id);
            assert_eq!(edited.quantity_on_hand, 42);
            assert_eq!(edited.reorder_point, 10);
            assert_eq!(edited.purchase_cost_cents, 14_000);
            assert_eq!(edited.sales_price_cents, 24_500);
        }
    }

    #[test]
    fn test_phase5_bank_feeds_rules_reconciliation_and_transfers() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Cascade Banking Co".to_string(),
                legal_name: "Cascade Banking Co".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        let code_map = storage.get_account_code_to_id_map().unwrap();
        let bank_1000_id = code_map.get("1000").unwrap().clone();
        let savings_1050_id = code_map.get("1050").unwrap().clone();
        let bank_fee_6300_id = code_map.get("6300").unwrap().clone();

        // 1. Verify default Bank Feed Rules were seeded
        let rules = storage.list_bank_feed_rules().unwrap();
        assert!(rules.len() >= 5);

        // 2. Verify sample Bank Feed items were imported and auto-matched / rule-suggested
        let items = storage.list_bank_feed_items(Some(&bank_1000_id)).unwrap();
        assert_eq!(items.len(), 6);

        // Find the ACME $12,000 wire -> should auto-match JE-0005
        let acme_item = items
            .iter()
            .find(|i| i.fit_id == "FIT-20261018-ACME")
            .unwrap();
        assert_eq!(
            acme_item.matched_entry_number.as_deref(),
            Some("JE-0005")
        );

        let matched = storage
            .accept_bank_feed_item(ledger_core::AcceptBankFeedItemInput {
                feed_item_id: acme_item.id.clone(),
                action: "MATCH_EXISTING".to_string(),
                target_account_id: None,
                payee_name: None,
                memo: None,
                class_name: None,
                matched_journal_entry_id: None,
            })
            .unwrap();
        assert_eq!(matched.status, "MATCHED");

        // Find the AWS $940 debit -> should have suggested rule for 6700 Software & Cloud Subscriptions
        let aws_item = items
            .iter()
            .find(|i| i.fit_id == "FIT-20261104-AWS")
            .unwrap();
        assert_eq!(aws_item.suggested_account_code.as_deref(), Some("6700"));

        let added = storage
            .accept_bank_feed_item(ledger_core::AcceptBankFeedItemInput {
                feed_item_id: aws_item.id.clone(),
                action: "ADD_NEW".to_string(),
                target_account_id: None,
                payee_name: None,
                memo: None,
                class_name: None,
                matched_journal_entry_id: None,
            })
            .unwrap();
        assert_eq!(added.status, "ADDED");
        assert!(added.matched_journal_entry_id.is_some());

        // 3. Test Split-Pane Reconciliation Workspace & Finish Reconciliation
        let ws = storage
            .get_reconciliation_workspace(&bank_1000_id, "2026-11-30")
            .unwrap();
        assert_eq!(ws.beginning_balance_cents, 0);
        assert!(ws.cleared_inflows_count >= 2);
        assert!(ws.cleared_outflows_count >= 3);

        let cleared_ids: Vec<String> = ws
            .inflows
            .iter()
            .chain(ws.outflows.iter())
            .filter(|l| l.cleared_status == "CLEARED")
            .map(|l| l.line_id.clone())
            .collect();

        // With $25.00 (2_500 cents) bank service charge, expected statement ending balance is `ws.cleared_balance_cents - 2_500`
        let target_ending_cents = ws.cleared_balance_cents - 2_500;

        let rec = storage
            .finish_reconciliation(ledger_core::FinishReconciliationInput {
                account_id: bank_1000_id.clone(),
                statement_date: "2026-11-30".to_string(),
                statement_ending_balance_cents: target_ending_cents,
                cleared_line_ids: cleared_ids,
                service_charge_cents: 2_500,
                service_charge_date: Some("2026-11-30".to_string()),
                service_charge_account_id: Some(bank_fee_6300_id),
                interest_earned_cents: 0,
                interest_earned_date: None,
                interest_earned_account_id: None,
            })
            .unwrap();
        assert_eq!(rec.ending_balance_cents, target_ending_cents);

        // Next reconciliation workspace must now show beginning_balance_cents == target_ending_cents!
        let ws_after = storage
            .get_reconciliation_workspace(&bank_1000_id, "2026-12-31")
            .unwrap();
        assert_eq!(ws_after.beginning_balance_cents, target_ending_cents);

        // 4. Test Funds Transfer Between Accounts (`TRF-0001`)
        let trf = storage
            .create_funds_transfer(ledger_core::NewFundsTransferInput {
                transfer_date: "2026-11-05".to_string(),
                from_account_id: bank_1000_id,
                to_account_id: savings_1050_id,
                amount_cents: 500_000, // $5,000.00
                memo: "Sweep excess operating cash to reserve savings".to_string(),
            })
            .unwrap();
        assert_eq!(trf.transfer_number, "TRF-0001");
        assert_eq!(trf.amount_cents, 500_000);

        let tb = storage
            .get_trial_balance("2026-12-31", ReportEngine::DuckDb)
            .unwrap();
        assert!(tb.is_balanced);
    }

    #[test]
    fn test_phase6_inventory_memorized_salestax_time_and_year_end_closing() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Phase 6 Operations Corp".to_string(),
                legal_name: "Phase 6 Operations Corp".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: true,
            })
            .unwrap();

        let accounts = storage.list_accounts_with_balances(true, None).unwrap();
        let find_code = |c: &str| {
            accounts
                .iter()
                .find(|a| a.account.code == c)
                .map(|a| a.account.id.clone())
                .unwrap()
        };

        let bank_1000 = find_code("1000");
        let ar_1100 = find_code("1100");
        let inv_1300 = find_code("1300");
        let tax_payable_2100 = find_code("2100");
        let re_3100 = find_code("3100");
        let income_4000 = find_code("4000");
        let cogs_5000 = find_code("5000");

        // 1. Inventory Valuation Report & Quantity/Value Adjustment
        let inv_report = storage
            .get_inventory_valuation_report("2026-11-30")
            .unwrap();
        assert!(inv_report.rows.len() >= 3);
        assert!(inv_report.total_asset_value_cents > 0);
        assert!(inv_report.reorder_alert_count >= 1);

        let pdu_item = inv_report
            .rows
            .iter()
            .find(|r| r.item_name.contains("Power Distribution Unit"))
            .unwrap();
        assert_eq!(pdu_item.quantity_on_hand, 6);

        let adj = storage
            .create_inventory_adjustment(ledger_core::NewInventoryAdjustmentInput {
                adjustment_date: "2026-11-10".to_string(),
                reference_number: "ADJ-1001".to_string(),
                item_id: pdu_item.item_id.clone(),
                new_qty: 10,
                unit_cost_cents: Some(25_000),
                inventory_asset_account_id: inv_1300,
                adjustment_account_id: cogs_5000,
                memo: "Restock 4 PDUs after physical warehouse count".to_string(),
            })
            .unwrap();
        assert_eq!(adj.qty_change, 4);
        assert_eq!(adj.value_change_cents, 100_000); // +$1,000.00

        // 2. Memorized Transactions List & Post Now
        let mems = storage.list_memorized_transactions().unwrap();
        assert!(mems.len() >= 4);
        let lease_mem = mems
            .iter()
            .find(|m| m.name.contains("Office Suite Lease"))
            .unwrap();
        let posted_je = storage
            .post_memorized_transaction(&lease_mem.id, Some("2026-11-05".to_string()))
            .unwrap();
        assert_eq!(posted_je.total_debit_cents, 320_000);
        let mems_after = storage.list_memorized_transactions().unwrap();
        let lease_after = mems_after
            .iter()
            .find(|m| m.id == lease_mem.id)
            .unwrap();
        assert_eq!(lease_after.last_posted_date.as_deref(), Some("2026-11-05"));
        assert_eq!(lease_after.next_due_date, "2026-12-05");

        // 3. Sales Tax Liability Report & Pay Sales Tax
        let tax_report = storage
            .get_sales_tax_liability_report("2026-01-01", "2026-12-31")
            .unwrap();
        assert!(!tax_report.rows.is_empty());

        let rem = storage
            .pay_sales_tax(ledger_core::PaySalesTaxInput {
                payment_date: "2026-11-20".to_string(),
                period_end_date: "2026-10-31".to_string(),
                reference_number: "STAX-2026Q4".to_string(),
                tax_agency_vendor_id: None,
                bank_account_id: bank_1000,
                tax_payable_account_id: tax_payable_2100,
                amount_cents: 50_000, // $500.00
                memo: "Remit October sales tax liability".to_string(),
            })
            .unwrap();
        assert_eq!(rem.amount_cents, 50_000);

        // 4. Time Tracking & Convert Billable Time to Invoice
        let time_rows = storage.list_time_entries(None).unwrap();
        assert!(time_rows.len() >= 3);
        let acme_cust_id = time_rows
            .iter()
            .find(|t| t.customer_name == "Acme Manufacturing")
            .unwrap()
            .customer_id
            .clone();
        let unbilled_acme: Vec<String> = time_rows
            .iter()
            .filter(|t| t.customer_id == acme_cust_id && t.billing_status == "UNBILLED")
            .map(|t| t.id.clone())
            .collect();
        assert_eq!(unbilled_acme.len(), 2);

        let time_inv = storage
            .convert_time_entries_to_invoice(ledger_core::ConvertTimeToInvoiceInput {
                customer_id: acme_cust_id,
                time_entry_ids: unbilled_acme,
                invoice_date: "2026-11-15".to_string(),
                due_date: "2026-12-15".to_string(),
                ar_account_id: ar_1100,
                default_income_account_id: income_4000,
                memo: "November billable consulting hours".to_string(),
            })
            .unwrap();
        assert_eq!(time_inv.total_cents, 209_000); // $1,350 + $740 = $2,090.00

        // 5. Year-End Closing Preview & Execution (Roll Net Income to Retained Earnings)
        let close_preview = storage.preview_year_end_close("2026-12-31").unwrap();
        assert!(close_preview.total_revenue_cents > 0);
        assert!(close_preview.total_expense_cents > 0);

        let close_rec = storage
            .execute_year_end_close(ledger_core::ExecuteYearEndCloseInput {
                fiscal_year_end_date: "2026-12-31".to_string(),
                retained_earnings_account_id: re_3100,
                set_period_lock_to_fiscal_end: true,
                memo: "FY 2026 Official Year-End Closing Entry".to_string(),
            })
            .unwrap();
        assert_eq!(close_rec.net_income_cents, close_preview.net_income_cents);

        // After year-end close, all Revenue & Expense balances as of 2026-12-31 must be $0.00!
        let post_close_preview = storage.preview_year_end_close("2026-12-31").unwrap();
        assert_eq!(post_close_preview.total_revenue_cents, 0);
        assert_eq!(post_close_preview.total_expense_cents, 0);
        assert_eq!(post_close_preview.net_income_cents, 0);

        // Both SQLite and DuckDB Trial Balance must remain 100% balanced and identical!
        let tb_sqlite = storage
            .get_trial_balance("2026-12-31", ReportEngine::Sqlite)
            .unwrap();
        let tb_duckdb = storage
            .get_trial_balance("2026-12-31", ReportEngine::DuckDb)
            .unwrap();
        assert!(tb_sqlite.is_balanced);
        assert_eq!(tb_sqlite.rows, tb_duckdb.rows);
    }

    #[test]
    fn test_new_company_without_sample_data_stays_clean() {
        let mut storage = LedgerStorage::open_in_memory().unwrap();
        storage
            .init_company(InitCompanyInput {
                name: "Clean Startup LLC".to_string(),
                legal_name: "Clean Startup LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();

        // Chart of Accounts template should exist, while all operational & transactional tables are empty.
        assert!(!storage.list_accounts_with_balances(false, None).unwrap().is_empty());
        assert!(storage.list_journal_entries(None, None).unwrap().is_empty());
        assert!(storage.list_customers().unwrap().is_empty());
        assert!(storage.list_vendors().unwrap().is_empty());
        assert!(storage.list_items().unwrap().is_empty());
        assert!(storage.list_invoices(None, None).unwrap().is_empty());
        assert!(storage.list_vendor_bills(None, None).unwrap().is_empty());
        assert!(storage.list_bank_feed_rules().unwrap().is_empty());
        assert!(storage.list_bank_feed_items(None).unwrap().is_empty());
        assert!(storage.list_memorized_transactions().unwrap().is_empty());
        assert!(storage.list_estimates().unwrap().is_empty());
        assert!(storage.list_sales_receipts().unwrap().is_empty());
        assert!(storage.list_credit_memos().unwrap().is_empty());
        assert!(storage.list_purchase_orders().unwrap().is_empty());
        assert!(storage.list_vendor_credits().unwrap().is_empty());
        assert!(storage.list_employees().unwrap().is_empty());
        assert!(storage.list_fixed_assets().unwrap().is_empty());
        assert!(storage.list_sales_orders().unwrap().is_empty());
        assert!(storage.list_price_levels().unwrap().is_empty());
        assert!(storage.list_currency_rates().unwrap().is_empty());

        let pnl_class = storage
            .get_profit_and_loss_by_class("2026-01-01", "2026-12-31", ReportEngine::Sqlite)
            .unwrap();
        assert_eq!(pnl_class.total_net_income_cents, 0);
        let job_prof = storage
            .get_job_profitability_report("2026-01-01", "2026-12-31", ReportEngine::Sqlite)
            .unwrap();
        assert!(job_prof.rows.is_empty());
        let payroll = storage
            .get_payroll_summary_report("2026-01-01", "2026-12-31")
            .unwrap();
        assert!(payroll.paychecks.is_empty());

        // Adding real user records must not trigger retroactive sample seeding on subsequent reads.
        let customer = storage
            .create_customer(ledger_core::NewCustomerInput {
                name: "Real Client Co".to_string(),
                company_name: "Real Client Co".to_string(),
                parent_id: None,
                email: "ap@realclient.example".to_string(),
                phone: "555-0100".to_string(),
                billing_address: "100 Main St".to_string(),
                terms: "Net 30".to_string(),
                credit_limit_cents: 0,
            })
            .unwrap();
        let _vendor = storage
            .create_vendor(ledger_core::NewVendorInput {
                name: "Real Supplier LLC".to_string(),
                company_name: "Real Supplier LLC".to_string(),
                email: "billing@realsupplier.example".to_string(),
                phone: "555-0200".to_string(),
                address: "200 Oak Ave".to_string(),
                terms: "Net 30".to_string(),
                tax_id: "".to_string(),
                is_1099_eligible: false,
            })
            .unwrap();
        let _invoice = storage
            .create_invoice(ledger_core::NewInvoiceInput {
                invoice_number: None,
                customer_id: customer.id,
                invoice_date: "2026-11-01".to_string(),
                due_date: "2026-12-01".to_string(),
                terms: "Net 30".to_string(),
                ar_account_id: None,
                memo: "Real engagement".to_string(),
                customer_message: "Thank you".to_string(),
                tax_rate_bps: 0,
                post_immediately: true,
                lines: vec![ledger_core::NewInvoiceLineInput {
                    item_id: None,
                    item_name: "Consulting".to_string(),
                    description: "Initial retainer".to_string(),
                    quantity_hundredths: 100,
                    unit_price_cents: 150_000,
                    amount_cents: 150_000,
                    income_account_id: None,
                    class_name: None,
                    is_taxable: false,
                }],
            })
            .unwrap();

        assert_eq!(storage.list_invoices(None, None).unwrap().len(), 1);
        assert!(storage.list_estimates().unwrap().is_empty());
        assert!(storage.list_sales_receipts().unwrap().is_empty());
        assert!(storage.list_credit_memos().unwrap().is_empty());
        assert!(storage.list_purchase_orders().unwrap().is_empty());
        assert!(storage.list_vendor_credits().unwrap().is_empty());
        assert!(storage.list_employees().unwrap().is_empty());
        assert!(storage.list_fixed_assets().unwrap().is_empty());
        assert!(storage.list_sales_orders().unwrap().is_empty());
    }
}

