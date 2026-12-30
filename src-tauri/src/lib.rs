use ledger_core::{
    AcceptBankFeedItemInput, AccountRegisterReport, AccountWithBalance, AccountingBasis,
    AccountingClass, ApAgingReport, ArAgingReport, AssemblyBuildRecord, AssessFinanceChargeInput,
    AuditTrailReport, BalanceSheetReport, BankDeposit, BankFeedItem, BankFeedRule,
    BankReconciliationRecord, BillableCostCandidate, BomComponent, BudgetAccountTarget, BudgetVsActualReport,
    BuildAssemblyInput, CashFlowReport, CatalogItem, ChartTemplate, CheckPrintQueueItem,
    CompanyMetadata, ConvertTimeToInvoiceInput, CreditMemo, CurrencyExchangeRate, Customer,
    CustomerPayment, CustomerRefund, CustomerStatementReport, DirectDisbursement,
    DocumentAttachment, Employee, EntryStatus, Estimate, ExecuteYearEndCloseInput,
    FinishReconciliationInput, FixedAsset, FormTemplateConfig, FulfillSalesOrderInput,
    FundsTransferRecord, GeneralLedgerReport, GlobalFindResultRow, ImportBankFeedInput,
    InventoryAdjustmentRecord, InventoryStockStatusReport, InventoryValuationReport, Invoice,
    ItemReceipt, JobProfitabilityReport, JournalEntry, MarkChecksPrintedInput, MemorizedReport,
    MemorizedTransaction, NewAccountInput, NewBankDepositInput, NewBankFeedRuleInput,
    NewCatalogItemInput, NewCreditMemoInput, NewCustomerInput, NewCustomerPaymentInput,
    NewCustomerRefundInput, NewDirectDisbursementInput, NewDocumentAttachmentInput,
    NewEmployeeInput, NewEstimateInput, NewFixedAssetInput, NewFundsTransferInput,
    NewInventoryAdjustmentInput, NewInvoiceInput, NewItemReceiptInput, NewJournalEntryInput,
    NewMemorizedReportInput, NewMemorizedTransactionInput, NewPurchaseOrderInput,
    NewSalesOrderInput, NewSalesReceiptInput, NewSalesTaxCodeInput, NewTimeActivityInput,
    NewVendorBillInput, NewVendorBillPaymentInput, NewVendorCreditInput, NewVendorInput,
    OpenInvoicesReport, PayPayrollLiabilitiesInput, PaySalesTaxInput, PaycheckRecord,
    PayrollSummaryReport, PeriodGranularity, PriceLevel, ProfitAndLossByClassReport,
    ProfitAndLossByPeriodReport, ProfitAndLossReport, ProgressInvoiceEstimateInput, PurchaseOrder,
    QueueCheckPrintInput, ReceivePurchaseOrderPartialInput,
    ReconciliationWorkspace, RecordDepreciationInput, ReportEngine, RunPayrollInput,
    SalesBreakdownReport, SalesOrder, SalesReceipt, SalesTaxCode, SalesTaxLiabilityReport,
    SalesTaxRemittanceRecord, SaveItemBomInput, TimeActivityEntry, TransactionListReport,
    TrialBalanceReport, UnbilledJobCostsReport, UnpaidBillsReport, UpdateAccountInput,
    UpsertBudgetTargetInput, UpsertCurrencyRateInput, UpsertPriceLevelInput, Vendor,
    Vendor1099Report, VendorBill, VendorBillPayment, VendorCredit, YearEndClosePreview,
    YearEndClosingRecord,
};
use ledger_storage::accountant_repo::{
    AppUserProfile, BatchReclassifyInput, DbIntegrityReport, NewUomSetInput, UnitOfMeasureSet,
};
use ledger_storage::analytics_suite::{
    CashFlowForecastReport, DebtPayoffSimulation, FinancialGoal, SmartAlert, TagUsageSummary,
    TaggedEntrySummary, TransactionTag, UpsertFinancialGoalInput,
};
use ledger_storage::automation_repo::{
    check_github_latest_release_for_bundle, download_release_file, sanitize_asset_filename,
    validate_github_release_url, UpdateInstallProgress, UpdateInstallResult,
};
use ledger_storage::bank_sync::{
    BankSyncAccountLink, BankSyncConnectionSummary, BankSyncRunResult, ConnectPlaidInput,
    ConnectSimpleFinInput,
};
use ledger_storage::dashboard_repo::{
    CustomDashboard, DashboardWidget, MonthlyTrendPoint, NewDashboardInput, UpsertWidgetInput,
    WidgetQueryResult,
};
use ledger_storage::enterprise_parity::{
    AccountantAdjustmentImportResult, FxRevaluationPreview, FxRevaluationResult, InventoryLot,
    MileageLog, NewInventoryLotInput, NewMileageLogInput, PayrollTaxFormsPreview,
    PostFxRevaluationInput,
};
use ledger_storage::{
    build_followup_tool_call, execute_prepared_connection_test, execute_prepared_list_llm_models,
    execute_prepared_llm_call, execute_prepared_llm_call_streaming,
    execute_prepared_offsite_backup, extract_agent_tool_call,
    inspect_csv_headers as storage_inspect_csv_headers, is_backup_due, AccountTaxMapping,
    ActiveUserSession, AgentChatInput, AgentChatResponse, AgentCustomPrompt, AgentMessageRecord,
    AgentProposal, AgentSessionSummary, AmortizationBatchPostResult, AmortizationPeriodPreview,
    AmortizationRow, AmortizationScheduleRecord, AppUpdateStatus, AttributedAuditLogEntry,
    AuditLogEntry, AutomationBatchRunResult, AutomationRunHistoryEntry, AutomationRunnerSettings,
    BackorderReport, BackupScheduleConfig, BatchEnterInput, BatchEnterResult,
    BatchInvoicingInput, BatchInvoicingResult, BenefitsAndStateTaxResult, BillCalendarReport,
    BillableExpenseItem, BouncedCheckNsfRecord, BudgetEnvelopeSummary, BulkCleanupResult,
    ClientDataReviewReport, ComparativeFinancialReport, Compliance1099Report,
    ConsolidatedFinancialReport, ConsolidatedReportInput, CpaCloseBinderResult,
    CreateAmortizationScheduleInput, CreateDropShipPoInput, CreateSplitTransactionInput,
    CreditCardTxnRecord, CsvColumnMapping, CsvHeaderInspection, CustomFieldDefinition,
    CustomFieldSummaryReport, CustomFieldValueEntry, CustomReportTemplate,
    CustomerRetainerRecord, DropShipOrderRecord, EmailOutboxLogEntry, EmailSettings,
    EmployeeBenefitDeduction, EmployeePayStub, EntityCenterDossier, EntityCrmNote,
    EnvelopeBudgetMonthReport, FireSimulationInput, FireSimulationResult, Form1099FilingSummary,
    Form940Summary, Form941Summary, InitCompanyInput, InventoryCycleCountDetail,
    InventoryCycleCountSummary, InventorySerialRecord, InvestmentHolding, InvoiceBrandTemplate,
    InvoiceBillableExpensesInput, ItemBarcodeRecord, JobChangeOrderRecord, JobCostBudgetRow,
    JobWipReport, LandedCostInput, LandedCostRecord, LedgerArchiveImportResult,
    LedgerArchivePreview, LedgerExportFilter, LedgerStorage, ListLlmModelsInput,
    ListLlmModelsResult, LlmConnectionTestResult, LlmProviderConfigSummary, LlmProviderVaultEntry,
    LoanPaymentRecord, LoanRecord, MergeRecordsPreview, MergeRecordsResult, MonthEndAuditReport,
    NachaBatchInput, NetWorthSnapshot, NewBillableExpenseInput, NewCreditCardTxnInput,
    NewCustomerRetainerInput, NewEntityCrmNoteInput, NewJobChangeOrderInput, NewLoanInput,
    OffsiteBackupRunRecord, OffsiteBackupTargetSummary, OverdueInvoiceReminder,
    PaletteSearchResult, PaymentLinkSettings, PayrollCalcInput, PayrollTaxBreakdown,
    PayrollTaxRunRecord, QbDuplicateReport, QbExportScope, QbExportValidationReport,
    QbImportCommitResult, QbImportPreview, QboApiConfigSummary, QboSyncResult,
    QuickZoomDrilldownReport, RecallTraceReport, ReceiptBankFeedMatch, ReceiptMatchConfirmResult,
    ReconcileCreditCardPayInput, ReconcileCreditCardResult, RecordBouncedCheckNsfInput,
    RecordEmailDispatchInput, RecordLoanPaymentInput, RecurringBillingSchedule,
    RegisterSerialNumbersInput, ReorderPoGenerationResult, ResolvedInvoicePayLink,
    RetainerActivityStatement, RetainerDrawdownInput, RetainerDrawdownRecord, RoleModulePermission,
    RunFullPayrollInput, SalesTaxFilingWorksheet, SalesTaxJurisdiction, SalesTaxNexusReport,
    SalesTaxNexusStateRow, SaveAgentPromptInput, SaveBackupScheduleInput,
    SaveCustomReportTemplateInput, SaveLlmProviderConfigInput, SaveQboApiConfigInput,
    SaveRolePermissionInput, SaveScannerSettingsInput, ScanReceiptInput, ScannedReceiptDraft,
    ScannerSettings, SecurityVaultStatus, SetCustomFieldValueInput, SetWarehouseStockInput,
    SpendApprovalRequestRecord, SpendApprovalRule, StatePayrollTaxRate, SubmitSpendApprovalInput,
    SubscriptionAuditReport, TaxLineSummaryReport, UpdateCycleCountLineInput,
    UpsertBudgetEnvelopeInput, UpsertCustomFieldDefinitionInput, UpsertEmployeeBenefitInput,
    UpsertInvestmentHoldingInput, UpsertJobCostBudgetInput, UpsertOffsiteBackupTargetInput,
    UpsertRecurringBillingScheduleInput, UpsertSalesTaxJurisdictionInput,
    UpsertSalesTaxNexusStateInput, UpsertSpendApprovalRuleInput, UpsertStatePayrollTaxRateInput,
    UpsertTaxMappingInput, UpsertVendorCertInput, UpsertWarehouseInput,
    UpsertWorkersCompClassInput, VendorComplianceCert, VendorW9Input, VendorW9Record,
    VoidedDeletedRow, W2W3SummaryReport, WarehouseRecord, WarehouseStockMatrix, WarehouseStockRow,
    WarehouseTransferInput, WarehouseTransferRecord, WeeklyTimesheetReport,
    WeeklyTimesheetRowInput, WeeklyTimesheetSyncResult, WorkersCompClass, WorkersCompReport,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    pub storage: Mutex<LedgerStorage>,
    pub db_path: Mutex<PathBuf>,
    pub preferences_dir: PathBuf,
    pub companies_dir: Mutex<PathBuf>,
    pub active_chat_cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppStoragePreferences {
    pub preferences_dir: String,
    pub companies_dir: String,
    pub default_companies_dir: String,
    pub active_db_path: String,
    pub log_file_path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedStoragePrefs {
    pub companies_dir: Option<String>,
    pub last_active_db_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveCompanyFileResult {
    pub old_path: String,
    pub new_path: String,
    pub was_active: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyStatusResponse {
    pub db_path: String,
    pub company: CompanyMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyFileEntry {
    pub db_path: String,
    pub file_name: String,
    pub file_size_bytes: u64,
    pub last_modified: String,
    pub company: CompanyMetadata,
    pub is_active: bool,
}

fn sanitize_company_slug(raw: &str) -> String {
    let mut slug = String::new();
    let mut prev_underscore = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !slug.is_empty() {
            slug.push('_');
            prev_underscore = true;
        }
    }
    let trimmed = slug.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "company".to_string()
    } else {
        trimmed
    }
}

fn resolve_ledger_preferences_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(appdata).join("Ledger");
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(local).join("Ledger");
        }
        if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return PathBuf::from(profile).join(".config").join("ledger");
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Ledger");
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(xdg).join("ledger");
        }
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(home).join(".config").join("ledger");
        }
    }

    std::env::temp_dir().join("ledger-config")
}

fn resolve_log_file_path(prefs_dir: &Path) -> PathBuf {
    prefs_dir.join("logs").join("ledger.log")
}

fn append_app_log(prefs_dir: &Path, level: &str, message: &str) {
    let log_path = resolve_log_file_path(prefs_dir);
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(meta) = std::fs::metadata(&log_path) {
        if meta.len() >= 2 * 1024 * 1024 {
            let rotated = log_path.with_extension("log.1");
            let _ = std::fs::remove_file(&rotated);
            let _ = std::fs::rename(&log_path, rotated);
        }
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    {
        use std::io::Write;
        let ts = chrono::Utc::now().to_rfc3339();
        let _ = writeln!(file, "[{ts}] [{level}] {message}");
    }
}

fn show_fatal_startup_dialog(title: &str, message: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("powershell.exe")
            .env("LEDGER_ERR_TITLE", title)
            .env("LEDGER_ERR_MSG", message)
            .args([
                "-NoProfile",
                "-STA",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.MessageBox]::Show($env:LEDGER_ERR_MSG, $env:LEDGER_ERR_TITLE, [System.Windows.Forms.MessageBoxButtons]::OK, [System.Windows.Forms.MessageBoxIcon]::Error) | Out-Null",
            ])
            .status();
    }
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("{title}: {message}");
    }
}

fn install_panic_hook(prefs_dir: PathBuf) {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "Unknown panic".to_string()
        };
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let msg = format!("Unhandled panic at {location}: {payload}");
        append_app_log(&prefs_dir, "PANIC", &msg);
        let log_path = resolve_log_file_path(&prefs_dir);
        show_fatal_startup_dialog(
            "Ledger Startup / Runtime Error",
            &format!(
                "Ledger encountered an unexpected error:\n\n{msg}\n\nDiagnostics log:\n{}",
                log_path.display()
            ),
        );
        default_hook(info);
    }));
}

fn current_companies_dir(state: &State<'_, AppState>) -> Result<PathBuf, String> {
    state
        .companies_dir
        .lock()
        .map(|g| g.clone())
        .map_err(|_| "Failed to lock companies_dir mutex".to_string())
}

fn read_storage_prefs(prefs_dir: &Path) -> PersistedStoragePrefs {
    let prefs_path = prefs_dir.join("storage-prefs.json");
    if let Ok(raw) = std::fs::read_to_string(prefs_path) {
        if let Ok(parsed) = serde_json::from_str::<PersistedStoragePrefs>(&raw) {
            return parsed;
        }
    }
    PersistedStoragePrefs::default()
}

fn save_storage_prefs(prefs_dir: &Path, prefs: &PersistedStoragePrefs) -> Result<(), String> {
    std::fs::create_dir_all(prefs_dir).map_err(|e| e.to_string())?;
    let prefs_path = prefs_dir.join("storage-prefs.json");
    let json = serde_json::to_string_pretty(prefs).map_err(|e| e.to_string())?;
    std::fs::write(prefs_path, json).map_err(|e| e.to_string())
}

fn read_registry_paths(prefs_dir: &Path) -> Vec<PathBuf> {
    let reg_path = prefs_dir.join("registry.json");
    if let Ok(raw) = std::fs::read_to_string(&reg_path) {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) {
            return list.into_iter().map(PathBuf::from).collect();
        }
    }
    Vec::new()
}

fn save_registry_path(prefs_dir: &Path, target: &Path) {
    let _ = std::fs::create_dir_all(prefs_dir);
    let mut paths = read_registry_paths(prefs_dir);
    let canonical_target = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let already = paths.iter().any(|p| {
        std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == canonical_target
    });
    if !already {
        paths.push(target.to_path_buf());
        let reg_path = prefs_dir.join("registry.json");
        let serialized: Vec<String> = paths
            .into_iter()
            .map(|p| p.display().to_string())
            .collect();
        if let Ok(json) = serde_json::to_string_pretty(&serialized) {
            let _ = std::fs::write(reg_path, json);
        }
    }
}

fn remove_registry_path(prefs_dir: &Path, target: &Path) {
    let canonical_target = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let paths: Vec<String> = read_registry_paths(prefs_dir)
        .into_iter()
        .filter(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()) != canonical_target)
        .map(|p| p.display().to_string())
        .collect();
    let reg_path = prefs_dir.join("registry.json");
    if let Ok(json) = serde_json::to_string_pretty(&paths) {
        let _ = std::fs::write(reg_path, json);
    }
}

fn discover_legacy_db_paths_once(prefs_dir: &Path) {
    if prefs_dir.join("registry.json").exists() {
        return;
    }
    let mut legacy_roots: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        legacy_roots.push(cwd);
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        legacy_roots.push(PathBuf::from(home));
    }
    if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
        let profile_dir = PathBuf::from(profile);
        legacy_roots.push(profile_dir.join("Downloads"));
        legacy_roots.push(profile_dir);
    }

    let prefs_canon = std::fs::canonicalize(prefs_dir).unwrap_or_else(|_| prefs_dir.to_path_buf());
    for root in legacy_roots {
        let root_canon = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
        if root_canon == prefs_canon {
            continue;
        }
        let legacy_default = root.join("company.ledger.db");
        if legacy_default.is_file() {
            save_registry_path(prefs_dir, &legacy_default);
        }
        let legacy_companies = root.join("companies");
        if legacy_companies.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&legacy_companies) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file()
                        && p.file_name()
                            .and_then(|s| s.to_str())
                            .map(|s| s.ends_with(".db"))
                            .unwrap_or(false)
                    {
                        save_registry_path(prefs_dir, &p);
                    }
                }
            }
        }
    }
}

fn discover_company_db_paths(
    prefs_dir: &Path,
    companies_dir: &Path,
    active_path: &Path,
) -> Vec<PathBuf> {
    let _ = std::fs::create_dir_all(companies_dir);
    let mut candidates: Vec<PathBuf> = Vec::new();
    candidates.push(active_path.to_path_buf());

    if let Ok(entries) = std::fs::read_dir(companies_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default();
                if name.ends_with(".db") {
                    candidates.push(path);
                }
            }
        }
    }

    for reg_path in read_registry_paths(prefs_dir) {
        if reg_path.exists() && reg_path.is_file() {
            candidates.push(reg_path);
        }
    }

    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for path in candidates {
        if !path.exists() {
            continue;
        }
        let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if seen.insert(key) {
            unique.push(path);
        }
    }
    unique
}

fn remove_sqlite_file_and_sidecars(path: &Path) {
    let _ = std::fs::remove_file(path);
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let shm = PathBuf::from(format!("{}-shm", path.display()));
    let _ = std::fs::remove_file(wal);
    let _ = std::fs::remove_file(shm);
}

fn sanitize_target_db_filename(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
    {
        return Err(format!("Invalid ledger filename: '{name}'"));
    }
    if trimmed.to_ascii_lowercase().ends_with(".db") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}.ledger.db"))
    }
}

fn move_inactive_db_file(src: &Path, dest: &Path) -> Result<(), String> {
    if !src.exists() || !src.is_file() {
        return Err(format!("Source database does not exist: {}", src.display()));
    }
    if dest.exists() {
        return Err(format!(
            "Destination file already exists: {}",
            dest.display()
        ));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    {
        let storage = LedgerStorage::open(src).map_err(|e| e.to_string())?;
        storage.vacuum_backup_to(dest).map_err(|e| e.to_string())?;
    }
    remove_sqlite_file_and_sidecars(src);
    Ok(())
}

fn ensure_secondary_sample_company(companies_dir: &Path) {
    let _ = std::fs::create_dir_all(companies_dir);
    let sample_retail = companies_dir.join("summit_outdoor_gear.ledger.db");
    if !sample_retail.exists() {
        if let Ok(mut storage) = LedgerStorage::open(&sample_retail) {
            let _ = storage.init_company(InitCompanyInput {
                name: "Summit Outdoor Gear Inc.".to_string(),
                legal_name: "Summit Outdoor Gear Inc.".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::RetailBusiness,
                seed_sample_data: true,
            });
        }
    }
}

fn ensure_default_company(storage: &mut LedgerStorage) -> Result<CompanyMetadata, String> {
    if let Some(meta) = storage.get_company_metadata().map_err(|e| e.to_string())? {
        return Ok(meta);
    }

    storage
        .init_company(InitCompanyInput {
            name: "Northstar Engineering LLC".to_string(),
            legal_name: "Northstar Engineering LLC".to_string(),
            currency_code: "USD".to_string(),
            fiscal_year_start_month: 1,
            template: ChartTemplate::ServiceBusiness,
            seed_sample_data: true,
        })
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_company_status(state: State<'_, AppState>) -> Result<CompanyStatusResponse, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let active_path = state
        .db_path
        .lock()
        .map_err(|_| "Failed to lock db_path mutex".to_string())?
        .clone();
    let company = ensure_default_company(&mut storage)?;
    Ok(CompanyStatusResponse {
        db_path: active_path.display().to_string(),
        company,
    })
}

#[tauri::command]
fn list_company_files(state: State<'_, AppState>) -> Result<Vec<CompanyFileEntry>, String> {
    let active_path = state
        .db_path
        .lock()
        .map_err(|_| "Failed to lock db_path mutex".to_string())?
        .clone();
    let active_canon =
        std::fs::canonicalize(&active_path).unwrap_or_else(|_| active_path.clone());

    let companies_dir = current_companies_dir(&state)?;
    let paths = discover_company_db_paths(&state.preferences_dir, &companies_dir, &active_path);
    let mut results = Vec::new();

    for path in paths {
        let path_canon = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        let is_active = path_canon == active_canon;

        let metadata_opt = if is_active {
            let mut active_storage = state
                .storage
                .lock()
                .map_err(|_| "Failed to lock storage mutex".to_string())?;
            ensure_default_company(&mut active_storage).ok()
        } else {
            LedgerStorage::open(&path)
                .ok()
                .and_then(|s| s.get_company_metadata().ok().flatten())
        };

        if let Some(company) = metadata_opt {
            let fs_meta = std::fs::metadata(&path).ok();
            let file_size_bytes = fs_meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let last_modified = fs_meta
                .and_then(|m| m.modified().ok())
                .map(|t| {
                    let dt: chrono::DateTime<chrono::Utc> = t.into();
                    dt.format("%Y-%m-%d %H:%M UTC").to_string()
                })
                .unwrap_or_else(|| company.created_at.clone());
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("company.ledger.db")
                .to_string();

            results.push(CompanyFileEntry {
                db_path: path.display().to_string(),
                file_name,
                file_size_bytes,
                last_modified,
                company,
                is_active,
            });
        }
    }

    results.sort_by(|a, b| {
        b.is_active
            .cmp(&a.is_active)
            .then_with(|| a.company.name.to_lowercase().cmp(&b.company.name.to_lowercase()))
    });

    Ok(results)
}

#[tauri::command]
fn switch_company_file(
    state: State<'_, AppState>,
    db_path: String,
) -> Result<CompanyStatusResponse, String> {
    let target = PathBuf::from(db_path.trim());
    if target.as_os_str().is_empty() {
        return Err("Company file path cannot be empty.".to_string());
    }
    let mut new_storage = LedgerStorage::open(&target).map_err(|e| e.to_string())?;
    let company = ensure_default_company(&mut new_storage)?;

    {
        let mut storage_guard = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        *storage_guard = new_storage;
    }
    {
        let mut path_guard = state
            .db_path
            .lock()
            .map_err(|_| "Failed to lock db_path mutex".to_string())?;
        *path_guard = target.clone();
    }

    save_registry_path(&state.preferences_dir, &target);
    let mut prefs = read_storage_prefs(&state.preferences_dir);
    prefs.last_active_db_path = Some(target.display().to_string());
    let _ = save_storage_prefs(&state.preferences_dir, &prefs);

    Ok(CompanyStatusResponse {
        db_path: target.display().to_string(),
        company,
    })
}

#[tauri::command]
fn create_new_company_file(
    state: State<'_, AppState>,
    file_slug: Option<String>,
    target_dir: Option<String>,
    input: InitCompanyInput,
) -> Result<CompanyStatusResponse, String> {
    let base_dir = match target_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(custom) => PathBuf::from(custom),
        None => current_companies_dir(&state)?,
    };
    std::fs::create_dir_all(&base_dir).map_err(|e| e.to_string())?;
    let base_slug = sanitize_company_slug(
        file_slug
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&input.name),
    );

    let mut candidate = base_dir.join(format!("{}.ledger.db", base_slug));
    let mut counter = 2usize;
    while candidate.exists() {
        candidate = base_dir.join(format!("{}_{}.ledger.db", base_slug, counter));
        counter += 1;
    }

    let mut new_storage = LedgerStorage::open(&candidate).map_err(|e| e.to_string())?;
    let company = new_storage
        .init_company(input)
        .map_err(|e| e.to_string())?;

    {
        let mut storage_guard = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        *storage_guard = new_storage;
    }
    {
        let mut path_guard = state
            .db_path
            .lock()
            .map_err(|_| "Failed to lock db_path mutex".to_string())?;
        *path_guard = candidate.clone();
    }

    save_registry_path(&state.preferences_dir, &candidate);
    let mut prefs = read_storage_prefs(&state.preferences_dir);
    prefs.last_active_db_path = Some(candidate.display().to_string());
    let _ = save_storage_prefs(&state.preferences_dir, &prefs);

    Ok(CompanyStatusResponse {
        db_path: candidate.display().to_string(),
        company,
    })
}

#[tauri::command]
fn delete_company_file(state: State<'_, AppState>, db_path: String) -> Result<(), String> {
    let target = PathBuf::from(db_path.trim());
    let active_path = state
        .db_path
        .lock()
        .map_err(|_| "Failed to lock db_path mutex".to_string())?
        .clone();

    let target_canon = std::fs::canonicalize(&target).unwrap_or_else(|_| target.clone());
    let active_canon = std::fs::canonicalize(&active_path).unwrap_or_else(|_| active_path);

    if target_canon == active_canon {
        return Err(
            "Cannot delete the currently open company file. Switch to another company first."
                .to_string(),
        );
    }

    if target.exists() {
        remove_sqlite_file_and_sidecars(&target);
        if target.exists() {
            return Err(format!("Failed deleting company file: {}", target.display()));
        }
    }
    remove_registry_path(&state.preferences_dir, &target);
    Ok(())
}

fn build_storage_preferences_response(state: &State<'_, AppState>) -> Result<AppStoragePreferences, String> {
    let companies_dir = current_companies_dir(state)?;
    let active_path = state
        .db_path
        .lock()
        .map_err(|_| "Failed to lock db_path mutex".to_string())?
        .clone();
    let default_companies_dir = state.preferences_dir.join("companies");
    Ok(AppStoragePreferences {
        preferences_dir: state.preferences_dir.display().to_string(),
        companies_dir: companies_dir.display().to_string(),
        default_companies_dir: default_companies_dir.display().to_string(),
        active_db_path: active_path.display().to_string(),
        log_file_path: resolve_log_file_path(&state.preferences_dir)
            .display()
            .to_string(),
    })
}

#[tauri::command]
fn open_path_in_file_manager(path: String) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Path cannot be empty.".to_string());
    }
    let raw_target = PathBuf::from(trimmed);
    let target = if raw_target.is_dir() {
        raw_target
    } else if raw_target.is_file() {
        raw_target
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or(raw_target)
    } else if let Some(parent) = raw_target.parent().filter(|p| p.exists()) {
        parent.to_path_buf()
    } else {
        return Err(format!("Path does not exist: {}", raw_target.display()));
    };

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("Failed opening Explorer: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("Failed opening Finder: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("Failed opening file manager: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn get_storage_preferences(state: State<'_, AppState>) -> Result<AppStoragePreferences, String> {
    build_storage_preferences_response(&state)
}

fn move_single_company_db(
    state: &State<'_, AppState>,
    source: &Path,
    dest: &Path,
) -> Result<MoveCompanyFileResult, String> {
    if !source.exists() || !source.is_file() {
        return Err(format!("Ledger file does not exist: {}", source.display()));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed creating destination folder: {e}"))?;
    }

    let source_canon = std::fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    let dest_parent_canon = dest
        .parent()
        .and_then(|p| std::fs::canonicalize(p).ok())
        .unwrap_or_else(|| dest.parent().unwrap_or(Path::new(".")).to_path_buf());
    let dest_file_name = dest
        .file_name()
        .ok_or_else(|| "Destination path must include a filename.".to_string())?;
    let dest_canon = dest_parent_canon.join(dest_file_name);

    if source_canon == dest_canon {
        return Err("Source and destination paths are the same location.".to_string());
    }
    if dest.exists() {
        return Err(format!(
            "A ledger file already exists at destination: {}",
            dest.display()
        ));
    }

    let current_active = state
        .db_path
        .lock()
        .map_err(|_| "Failed to lock db_path mutex".to_string())?
        .clone();
    let active_canon = std::fs::canonicalize(&current_active).unwrap_or(current_active);
    let is_active = source_canon == active_canon;

    if is_active {
        let mut storage_guard = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        let mut path_guard = state
            .db_path
            .lock()
            .map_err(|_| "Failed to lock db_path mutex".to_string())?;

        storage_guard
            .vacuum_backup_to(dest)
            .map_err(|e| format!("Failed copying active ledger database: {e}"))?;
        let new_storage = LedgerStorage::open(dest)
            .map_err(|e| format!("Failed opening moved ledger database: {e}"))?;

        *storage_guard = new_storage;
        remove_sqlite_file_and_sidecars(source);
        *path_guard = dest.to_path_buf();

        remove_registry_path(&state.preferences_dir, source);
        save_registry_path(&state.preferences_dir, dest);
        let mut prefs = read_storage_prefs(&state.preferences_dir);
        prefs.last_active_db_path = Some(dest.display().to_string());
        save_storage_prefs(&state.preferences_dir, &prefs)?;

        Ok(MoveCompanyFileResult {
            old_path: source.display().to_string(),
            new_path: dest.display().to_string(),
            was_active: true,
            message: format!("Moved active ledger file to {}", dest.display()),
        })
    } else {
        move_inactive_db_file(source, dest)?;
        remove_registry_path(&state.preferences_dir, source);
        save_registry_path(&state.preferences_dir, dest);
        Ok(MoveCompanyFileResult {
            old_path: source.display().to_string(),
            new_path: dest.display().to_string(),
            was_active: false,
            message: format!("Moved ledger file to {}", dest.display()),
        })
    }
}

#[tauri::command]
fn move_company_file(
    state: State<'_, AppState>,
    source_db_path: String,
    destination_dir: String,
    new_file_name: Option<String>,
) -> Result<MoveCompanyFileResult, String> {
    let source = PathBuf::from(source_db_path.trim());
    let dest_dir_trimmed = destination_dir.trim();
    if dest_dir_trimmed.is_empty() {
        return Err("Destination folder path cannot be empty.".to_string());
    }
    let dest_dir = PathBuf::from(dest_dir_trimmed);
    let target_name = match new_file_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(custom) => sanitize_target_db_filename(custom)?,
        None => source
            .file_name()
            .and_then(|s| s.to_str())
            .map(ToString::to_string)
            .ok_or_else(|| "Unable to read source filename.".to_string())?,
    };
    let dest = dest_dir.join(target_name);
    move_single_company_db(&state, &source, &dest)
}

#[tauri::command]
fn set_default_companies_dir(
    state: State<'_, AppState>,
    new_dir: String,
    move_existing_files: bool,
) -> Result<AppStoragePreferences, String> {
    let trimmed = new_dir.trim();
    if trimmed.is_empty() {
        return Err("Default ledger folder path cannot be empty.".to_string());
    }
    let new_path = PathBuf::from(trimmed);
    std::fs::create_dir_all(&new_path)
        .map_err(|e| format!("Failed creating folder {}: {e}", new_path.display()))?;

    let old_path = current_companies_dir(&state)?;
    let old_canon = std::fs::canonicalize(&old_path).unwrap_or_else(|_| old_path.clone());
    let new_canon = std::fs::canonicalize(&new_path).unwrap_or_else(|_| new_path.clone());

    if move_existing_files && old_canon != new_canon && old_path.exists() {
        let mut to_move: Vec<(PathBuf, PathBuf)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&old_path) {
            for entry in entries.flatten() {
                let src = entry.path();
                if src.is_file() {
                    if let Some(name) = src.file_name().and_then(|s| s.to_str()) {
                        if name.ends_with(".db") {
                            let dest = new_path.join(name);
                            if dest.exists() {
                                return Err(format!(
                                    "Cannot move {}: a file already exists at {}",
                                    name,
                                    dest.display()
                                ));
                            }
                            to_move.push((src, dest));
                        }
                    }
                }
            }
        }
        for (src, dest) in to_move {
            move_single_company_db(&state, &src, &dest)?;
        }
    }

    {
        let mut guard = state
            .companies_dir
            .lock()
            .map_err(|_| "Failed to lock companies_dir mutex".to_string())?;
        *guard = new_path.clone();
    }

    let mut prefs = read_storage_prefs(&state.preferences_dir);
    prefs.companies_dir = Some(new_path.display().to_string());
    save_storage_prefs(&state.preferences_dir, &prefs)?;

    build_storage_preferences_response(&state)
}

#[tauri::command]
async fn pick_directory(
    initial_dir: Option<String>,
    title: Option<String>,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, String> {
        let prompt = title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Select Folder for Ledger Databases")
            .to_string();
        let initial = initial_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && Path::new(s).exists())
            .unwrap_or("")
            .to_string();

        #[cfg(target_os = "windows")]
        {
            let out = std::process::Command::new("powershell.exe")
                .env("LEDGER_PICK_DIR", &initial)
                .env("LEDGER_PICK_TITLE", &prompt)
                .args([
                    "-NoProfile",
                    "-STA",
                    "-Command",
                    "Add-Type -AssemblyName System.Windows.Forms; $dlg = New-Object System.Windows.Forms.FolderBrowserDialog; $dlg.Description = $env:LEDGER_PICK_TITLE; $dlg.UseDescriptionForTitle = $true; if (-not [string]::IsNullOrWhiteSpace($env:LEDGER_PICK_DIR)) { $dlg.SelectedPath = $env:LEDGER_PICK_DIR }; if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $dlg.SelectedPath }",
                ])
                .output()
                .map_err(|e| format!("Failed opening Windows folder picker: {e}"))?;
            let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return Ok(if chosen.is_empty() { None } else { Some(chosen) });
        }

        #[cfg(target_os = "macos")]
        {
            let out = std::process::Command::new("osascript")
                .args([
                    "-e",
                    &format!(
                        "POSIX path of (choose folder with prompt \"{}\")",
                        prompt.replace('"', "\\\"")
                    ),
                ])
                .output()
                .map_err(|e| format!("Failed opening macOS folder picker: {e}"))?;
            if !out.status.success() {
                return Ok(None);
            }
            let chosen = String::from_utf8_lossy(&out.stdout)
                .trim()
                .trim_end_matches('/')
                .to_string();
            return Ok(if chosen.is_empty() { None } else { Some(chosen) });
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let has_zenity = Path::new("/usr/bin/zenity").exists()
                || std::process::Command::new("zenity")
                    .arg("--version")
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
            if has_zenity {
                let mut cmd = std::process::Command::new("zenity");
                cmd.args(["--file-selection", "--directory", "--title", &prompt]);
                if !initial.is_empty() {
                    cmd.arg(format!("--filename={}/", initial.trim_end_matches('/')));
                }
                let out = cmd
                    .output()
                    .map_err(|e| format!("Failed opening folder picker: {e}"))?;
                if !out.status.success() {
                    return Ok(None);
                }
                let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if chosen.is_empty() { None } else { Some(chosen) });
            }

            let has_kdialog = Path::new("/usr/bin/kdialog").exists()
                || std::process::Command::new("kdialog")
                    .arg("--version")
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
            if has_kdialog {
                let start_arg = if initial.is_empty() { "." } else { &initial };
                let out = std::process::Command::new("kdialog")
                    .args(["--getexistingdirectory", start_arg, "--title", &prompt])
                    .output()
                    .map_err(|e| format!("Failed opening kdialog folder picker: {e}"))?;
                if !out.status.success() {
                    return Ok(None);
                }
                let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if chosen.is_empty() { None } else { Some(chosen) });
            }

            Err("No system folder dialog (zenity or kdialog) is installed. Enter the folder path manually.".to_string())
        }
    })
    .await
    .map_err(|e| format!("Folder picker task failed: {e}"))?
}

#[tauri::command]
fn init_company(
    state: State<'_, AppState>,
    input: InitCompanyInput,
) -> Result<CompanyMetadata, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.init_company(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn seed_sample_transactions(state: State<'_, AppState>) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .seed_sample_transactions()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn update_closing_date(
    state: State<'_, AppState>,
    closing_date: Option<String>,
) -> Result<CompanyMetadata, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .update_closing_date(closing_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_accounts(
    state: State<'_, AppState>,
    include_inactive: bool,
    as_of_date: Option<String>,
) -> Result<Vec<AccountWithBalance>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_accounts_with_balances(include_inactive, as_of_date.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_account(
    state: State<'_, AppState>,
    input: NewAccountInput,
) -> Result<AccountWithBalance, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_account(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_account(
    state: State<'_, AppState>,
    input: UpdateAccountInput,
) -> Result<AccountWithBalance, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.update_account(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn next_entry_number(state: State<'_, AppState>) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.next_entry_number().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_journal_entries(
    state: State<'_, AppState>,
    status_filter: Option<String>,
    search: Option<String>,
) -> Result<Vec<JournalEntry>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_status = match status_filter {
        Some(ref s) if !s.trim().is_empty() && s.trim().to_uppercase() != "ALL" => {
            Some(EntryStatus::from_str(s).map_err(|e| e.to_string())?)
        }
        _ => None,
    };
    storage
        .list_journal_entries(parsed_status, search.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_journal_entry(state: State<'_, AppState>, entry_id: String) -> Result<JournalEntry, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_journal_entry(&entry_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_journal_entry(
    state: State<'_, AppState>,
    input: NewJournalEntryInput,
) -> Result<JournalEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_journal_entry(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn post_draft_entry(state: State<'_, AppState>, entry_id: String) -> Result<JournalEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .post_draft_entry(&entry_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn void_journal_entry(
    state: State<'_, AppState>,
    entry_id: String,
    reason: String,
) -> Result<JournalEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .void_journal_entry(&entry_id, &reason)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reverse_journal_entry(
    state: State<'_, AppState>,
    entry_id: String,
    reversal_date: String,
) -> Result<JournalEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .reverse_journal_entry(&entry_id, &reversal_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_account_register(
    state: State<'_, AppState>,
    account_id: String,
    start_date: Option<String>,
    end_date: Option<String>,
) -> Result<AccountRegisterReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_account_register(&account_id, start_date.as_deref(), end_date.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_trial_balance(
    state: State<'_, AppState>,
    as_of_date: String,
    engine: String,
) -> Result<TrialBalanceReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_trial_balance(&as_of_date, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_general_ledger_report(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    engine: String,
) -> Result<GeneralLedgerReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_general_ledger_report(&start_date, &end_date, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_profit_and_loss(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    basis: String,
    engine: String,
) -> Result<ProfitAndLossReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_basis = AccountingBasis::from_str(&basis).map_err(|e| e.to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_profit_and_loss(&start_date, &end_date, parsed_basis, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_balance_sheet(
    state: State<'_, AppState>,
    as_of_date: String,
    basis: String,
    engine: String,
) -> Result<BalanceSheetReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_basis = AccountingBasis::from_str(&basis).map_err(|e| e.to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_balance_sheet(&as_of_date, parsed_basis, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_cash_flow_statement(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    engine: String,
) -> Result<CashFlowReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_cash_flow_statement(&start_date, &end_date, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_customers(state: State<'_, AppState>) -> Result<Vec<Customer>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_customers().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_vendors(state: State<'_, AppState>) -> Result<Vec<Vendor>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_vendors().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_items(state: State<'_, AppState>) -> Result<Vec<CatalogItem>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_items().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_classes(state: State<'_, AppState>) -> Result<Vec<AccountingClass>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_classes().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_customer(
    state: State<'_, AppState>,
    input: NewCustomerInput,
) -> Result<Customer, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_customer(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_catalog_item(
    state: State<'_, AppState>,
    input: NewCatalogItemInput,
) -> Result<CatalogItem, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_catalog_item(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn next_invoice_number(state: State<'_, AppState>) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.next_invoice_number().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_invoice(state: State<'_, AppState>, input: NewInvoiceInput) -> Result<Invoice, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_invoice(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_invoices(
    state: State<'_, AppState>,
    customer_id: Option<String>,
    status_filter: Option<String>,
) -> Result<Vec<Invoice>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_invoices(customer_id.as_deref(), status_filter.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn receive_customer_payment(
    state: State<'_, AppState>,
    input: NewCustomerPaymentInput,
) -> Result<CustomerPayment, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .receive_customer_payment(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_customer_payments(
    state: State<'_, AppState>,
    undeposited_only: bool,
) -> Result<Vec<CustomerPayment>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_customer_payments(undeposited_only)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_bank_deposit(
    state: State<'_, AppState>,
    input: NewBankDepositInput,
) -> Result<BankDeposit, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_bank_deposit(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_bank_deposits(state: State<'_, AppState>) -> Result<Vec<BankDeposit>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_bank_deposits().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_ar_aging_report(
    state: State<'_, AppState>,
    as_of_date: String,
    engine: String,
) -> Result<ArAgingReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_ar_aging_report(&as_of_date, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_vendor(state: State<'_, AppState>, input: NewVendorInput) -> Result<Vendor, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_vendor(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn next_bill_number(state: State<'_, AppState>) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.next_bill_number().map_err(|e| e.to_string())
}

#[tauri::command]
fn next_check_number(state: State<'_, AppState>) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.next_check_number().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_vendor_bill(
    state: State<'_, AppState>,
    input: NewVendorBillInput,
) -> Result<VendorBill, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_vendor_bill(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_vendor_bills(
    state: State<'_, AppState>,
    vendor_id: Option<String>,
    status_filter: Option<String>,
) -> Result<Vec<VendorBill>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_vendor_bills(vendor_id.as_deref(), status_filter.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn pay_vendor_bills(
    state: State<'_, AppState>,
    input: NewVendorBillPaymentInput,
) -> Result<VendorBillPayment, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.pay_vendor_bills(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_vendor_bill_payments(state: State<'_, AppState>) -> Result<Vec<VendorBillPayment>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_vendor_bill_payments()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_direct_disbursement(
    state: State<'_, AppState>,
    input: NewDirectDisbursementInput,
) -> Result<DirectDisbursement, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_direct_disbursement(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_direct_disbursements(
    state: State<'_, AppState>,
    disbursement_type: Option<String>,
) -> Result<Vec<DirectDisbursement>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let all = storage
        .list_direct_disbursements()
        .map_err(|e| e.to_string())?;
    if let Some(dtype) = disbursement_type {
        let trimmed = dtype.trim();
        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("ALL") {
            return Ok(all
                .into_iter()
                .filter(|d| d.disbursement_type.eq_ignore_ascii_case(trimmed))
                .collect());
        }
    }
    Ok(all)
}

#[tauri::command]
fn get_ap_aging_report(
    state: State<'_, AppState>,
    as_of_date: String,
    engine: String,
) -> Result<ApAgingReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_ap_aging_report(&as_of_date, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_vendor_1099_report(
    state: State<'_, AppState>,
    tax_year: i32,
) -> Result<Vendor1099Report, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let start_date = format!("{:04}-01-01", tax_year);
    let end_date = format!("{:04}-12-31", tax_year);
    storage
        .get_vendor_1099_report(&start_date, &end_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn preview_qb_import(
    state: State<'_, AppState>,
    file_name: String,
    content: String,
    password: Option<String>,
) -> Result<QbImportPreview, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .preview_qb_import_with_password(&file_name, &content, password.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn commit_qb_import(
    state: State<'_, AppState>,
    preview: QbImportPreview,
    create_new_company: bool,
    company_name: Option<String>,
) -> Result<QbImportCommitResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .commit_qb_import(preview, create_new_company, company_name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn export_company_iif(state: State<'_, AppState>) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.export_company_to_iif().map_err(|e| e.to_string())
}

#[tauri::command]
async fn export_company_qbb(
    state: State<'_, AppState>,
    password: Option<String>,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_company_to_qbb(password.as_deref())
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleQbFileResponse {
    pub file_name: String,
    pub content: String,
}

#[tauri::command]
fn generate_sample_qb_file(format: String) -> SampleQbFileResponse {
    let (file_name, content) = LedgerStorage::generate_sample_qb_file(&format);
    SampleQbFileResponse { file_name, content }
}

#[tauri::command]
fn list_audit_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<AuditLogEntry>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_audit_logs(limit.unwrap_or(100))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_bank_feed_rules(state: State<'_, AppState>) -> Result<Vec<BankFeedRule>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_bank_feed_rules().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_bank_feed_rule(
    state: State<'_, AppState>,
    input: NewBankFeedRuleInput,
) -> Result<BankFeedRule, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_bank_feed_rule(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_bank_feed_rule(state: State<'_, AppState>, rule_id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_bank_feed_rule(&rule_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn import_bank_feed(
    state: State<'_, AppState>,
    input: ImportBankFeedInput,
) -> Result<Vec<BankFeedItem>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.import_bank_feed(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_bank_feed_items(
    state: State<'_, AppState>,
    bank_account_id: Option<String>,
) -> Result<Vec<BankFeedItem>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let filter = bank_account_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    storage
        .list_bank_feed_items(filter)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn accept_bank_feed_item(
    state: State<'_, AppState>,
    input: AcceptBankFeedItemInput,
) -> Result<BankFeedItem, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .accept_bank_feed_item(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_line_cleared_status(
    state: State<'_, AppState>,
    line_id: String,
    status: String,
) -> Result<String, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .set_line_cleared_status(&line_id, &status)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_reconciliation_workspace(
    state: State<'_, AppState>,
    account_id: String,
    statement_date: String,
) -> Result<ReconciliationWorkspace, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_reconciliation_workspace(&account_id, &statement_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn finish_reconciliation(
    state: State<'_, AppState>,
    input: FinishReconciliationInput,
) -> Result<BankReconciliationRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .finish_reconciliation(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_reconciliations(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<Vec<BankReconciliationRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let filter = account_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    storage
        .list_reconciliations(filter)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_funds_transfer(
    state: State<'_, AppState>,
    input: NewFundsTransferInput,
) -> Result<FundsTransferRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_funds_transfer(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_funds_transfers(state: State<'_, AppState>) -> Result<Vec<FundsTransferRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_funds_transfers().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_inventory_valuation_report(
    state: State<'_, AppState>,
    as_of_date: String,
) -> Result<InventoryValuationReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_inventory_valuation_report(&as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_inventory_adjustments(
    state: State<'_, AppState>,
) -> Result<Vec<InventoryAdjustmentRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_inventory_adjustments()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_inventory_adjustment(
    state: State<'_, AppState>,
    input: NewInventoryAdjustmentInput,
) -> Result<InventoryAdjustmentRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_inventory_adjustment(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_memorized_transactions(
    state: State<'_, AppState>,
) -> Result<Vec<MemorizedTransaction>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_memorized_transactions()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_memorized_transaction(
    state: State<'_, AppState>,
    input: NewMemorizedTransactionInput,
) -> Result<MemorizedTransaction, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_memorized_transaction(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_memorized_transaction(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_memorized_transaction(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn post_memorized_transaction(
    state: State<'_, AppState>,
    id: String,
    post_date: Option<String>,
) -> Result<JournalEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .post_memorized_transaction(&id, post_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_sales_tax_codes(state: State<'_, AppState>) -> Result<Vec<SalesTaxCode>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_sales_tax_codes().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_sales_tax_code(
    state: State<'_, AppState>,
    input: NewSalesTaxCodeInput,
) -> Result<SalesTaxCode, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_sales_tax_code(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_sales_tax_liability_report(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<SalesTaxLiabilityReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_sales_tax_liability_report(&start_date, &end_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn pay_sales_tax(
    state: State<'_, AppState>,
    input: PaySalesTaxInput,
) -> Result<SalesTaxRemittanceRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.pay_sales_tax(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_time_entries(
    state: State<'_, AppState>,
    customer_id: Option<String>,
) -> Result<Vec<TimeActivityEntry>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let filter = customer_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    storage
        .list_time_entries(filter)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_time_entry(
    state: State<'_, AppState>,
    input: NewTimeActivityInput,
) -> Result<TimeActivityEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_time_entry(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn convert_time_entries_to_invoice(
    state: State<'_, AppState>,
    input: ConvertTimeToInvoiceInput,
) -> Result<Invoice, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .convert_time_entries_to_invoice(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn preview_year_end_close(
    state: State<'_, AppState>,
    fiscal_year_end_date: String,
) -> Result<YearEndClosePreview, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .preview_year_end_close(&fiscal_year_end_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn execute_year_end_close(
    state: State<'_, AppState>,
    input: ExecuteYearEndCloseInput,
) -> Result<YearEndClosingRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .execute_year_end_close(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_estimates(state: State<'_, AppState>) -> Result<Vec<Estimate>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_estimates().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_estimate(
    state: State<'_, AppState>,
    input: NewEstimateInput,
) -> Result<Estimate, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_estimate(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn convert_estimate_to_invoice(
    state: State<'_, AppState>,
    estimate_id: String,
) -> Result<Invoice, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .convert_estimate_to_invoice(&estimate_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_sales_receipts(state: State<'_, AppState>) -> Result<Vec<SalesReceipt>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_sales_receipts().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_sales_receipt(
    state: State<'_, AppState>,
    input: NewSalesReceiptInput,
) -> Result<SalesReceipt, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_sales_receipt(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_credit_memos(state: State<'_, AppState>) -> Result<Vec<CreditMemo>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_credit_memos().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_credit_memo(
    state: State<'_, AppState>,
    input: NewCreditMemoInput,
) -> Result<CreditMemo, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_credit_memo(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn apply_credit_memo_to_invoice(
    state: State<'_, AppState>,
    credit_memo_id: String,
    invoice_id: String,
) -> Result<CreditMemo, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .apply_credit_memo_to_invoice(&credit_memo_id, &invoice_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_purchase_orders(state: State<'_, AppState>) -> Result<Vec<PurchaseOrder>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_purchase_orders().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_purchase_order(
    state: State<'_, AppState>,
    input: NewPurchaseOrderInput,
) -> Result<PurchaseOrder, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_purchase_order(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn receive_purchase_order_into_bill(
    state: State<'_, AppState>,
    po_id: String,
) -> Result<VendorBill, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .receive_purchase_order_into_bill(&po_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_vendor_credits(state: State<'_, AppState>) -> Result<Vec<VendorCredit>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_vendor_credits().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_vendor_credit(
    state: State<'_, AppState>,
    input: NewVendorCreditInput,
) -> Result<VendorCredit, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_vendor_credit(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn apply_vendor_credit_to_bill(
    state: State<'_, AppState>,
    vendor_credit_id: String,
    bill_id: String,
) -> Result<VendorCredit, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .apply_vendor_credit_to_bill(&vendor_credit_id, &bill_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_profit_and_loss_by_class(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    engine: String,
) -> Result<ProfitAndLossByClassReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_profit_and_loss_by_class(&start_date, &end_date, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_job_profitability_report(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    engine: String,
) -> Result<JobProfitabilityReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_job_profitability_report(&start_date, &end_date, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn global_find_transactions(
    state: State<'_, AppState>,
    query: Option<String>,
    source_type: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    min_cents: Option<i64>,
    max_cents: Option<i64>,
) -> Result<Vec<GlobalFindResultRow>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .global_find_transactions(query, source_type, start_date, end_date, min_cents, max_cents)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Phases 12–16: Employees/Payroll, Budgets, Sales Orders, BOM, Statements & Fixed Assets
// ============================================================================

#[tauri::command]
fn list_employees(state: State<'_, AppState>) -> Result<Vec<Employee>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_employees().map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_employee(
    state: State<'_, AppState>,
    input: NewEmployeeInput,
) -> Result<Employee, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.upsert_employee(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn run_employee_payroll(
    state: State<'_, AppState>,
    input: RunPayrollInput,
) -> Result<PaycheckRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .run_employee_payroll(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn pay_payroll_liabilities(
    state: State<'_, AppState>,
    input: PayPayrollLiabilitiesInput,
) -> Result<JournalEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .pay_payroll_liabilities(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_payroll_summary_report(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<PayrollSummaryReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_payroll_summary_report(&start_date, &end_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_budget_targets(
    state: State<'_, AppState>,
    fiscal_year: i32,
) -> Result<Vec<BudgetAccountTarget>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_budget_targets(fiscal_year)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_budget_target(
    state: State<'_, AppState>,
    input: UpsertBudgetTargetInput,
) -> Result<BudgetAccountTarget, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_budget_target(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn autofill_budget_from_actuals(
    state: State<'_, AppState>,
    fiscal_year: i32,
    growth_bps: i64,
) -> Result<Vec<BudgetAccountTarget>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .autofill_budget_from_actuals(fiscal_year, growth_bps)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_budget_vs_actual_report(
    state: State<'_, AppState>,
    fiscal_year: i32,
    start_date: String,
    end_date: String,
    engine: String,
) -> Result<BudgetVsActualReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_budget_vs_actual_report(fiscal_year, &start_date, &end_date, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_sales_orders(state: State<'_, AppState>) -> Result<Vec<SalesOrder>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_sales_orders().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_sales_order(
    state: State<'_, AppState>,
    input: NewSalesOrderInput,
) -> Result<SalesOrder, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_sales_order(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn fulfill_sales_order_to_invoice(
    state: State<'_, AppState>,
    input: FulfillSalesOrderInput,
) -> Result<Invoice, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .fulfill_sales_order_to_invoice(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_item_bom(
    state: State<'_, AppState>,
    assembly_item_id: String,
) -> Result<Vec<BomComponent>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_item_bom(&assembly_item_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_item_bom(
    state: State<'_, AppState>,
    input: SaveItemBomInput,
) -> Result<Vec<BomComponent>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.save_item_bom(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_assembly_builds(state: State<'_, AppState>) -> Result<Vec<AssemblyBuildRecord>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_assembly_builds().map_err(|e| e.to_string())
}

#[tauri::command]
fn build_inventory_assembly(
    state: State<'_, AppState>,
    input: BuildAssemblyInput,
) -> Result<AssemblyBuildRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .build_inventory_assembly(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn receive_purchase_order_partial(
    state: State<'_, AppState>,
    input: ReceivePurchaseOrderPartialInput,
) -> Result<VendorBill, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .receive_purchase_order_partial(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_customer_statement(
    state: State<'_, AppState>,
    customer_id: String,
    start_date: String,
    end_date: String,
) -> Result<CustomerStatementReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_customer_statement(&customer_id, &start_date, &end_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn assess_finance_charges(
    state: State<'_, AppState>,
    input: AssessFinanceChargeInput,
) -> Result<Vec<Invoice>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .assess_finance_charges(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn convert_estimate_progress_to_invoice(
    state: State<'_, AppState>,
    input: ProgressInvoiceEstimateInput,
) -> Result<Invoice, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .convert_estimate_progress_to_invoice(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_price_levels(state: State<'_, AppState>) -> Result<Vec<PriceLevel>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_price_levels().map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_price_level(
    state: State<'_, AppState>,
    input: UpsertPriceLevelInput,
) -> Result<PriceLevel, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.upsert_price_level(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_fixed_assets(state: State<'_, AppState>) -> Result<Vec<FixedAsset>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_fixed_assets().map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_fixed_asset(
    state: State<'_, AppState>,
    input: NewFixedAssetInput,
) -> Result<FixedAsset, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.upsert_fixed_asset(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn record_fixed_asset_depreciation(
    state: State<'_, AppState>,
    input: RecordDepreciationInput,
) -> Result<FixedAsset, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .record_fixed_asset_depreciation(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_currency_rates(state: State<'_, AppState>) -> Result<Vec<CurrencyExchangeRate>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_currency_rates().map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_currency_rate(
    state: State<'_, AppState>,
    input: UpsertCurrencyRateInput,
) -> Result<CurrencyExchangeRate, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_currency_rate(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_profit_and_loss_by_period(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    basis: String,
    granularity: String,
    engine: String,
) -> Result<ProfitAndLossByPeriodReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_basis = AccountingBasis::from_str(&basis).map_err(|e| e.to_string())?;
    let parsed_granularity =
        PeriodGranularity::from_str(&granularity).map_err(|e| e.to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_profit_and_loss_by_period(
            &start_date,
            &end_date,
            parsed_basis,
            parsed_granularity,
            parsed_engine,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_sales_breakdown_report(
    state: State<'_, AppState>,
    dimension: String,
    start_date: String,
    end_date: String,
    engine: String,
) -> Result<SalesBreakdownReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let parsed_engine = ReportEngine::from_str(&engine).map_err(|e| e.to_string())?;
    storage
        .get_sales_breakdown_report(&dimension, &start_date, &end_date, parsed_engine)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_open_invoices_report(
    state: State<'_, AppState>,
    as_of_date: String,
) -> Result<OpenInvoicesReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_open_invoices_report(&as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_unpaid_bills_report(
    state: State<'_, AppState>,
    as_of_date: String,
) -> Result<UnpaidBillsReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_unpaid_bills_report(&as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_inventory_stock_status_report(
    state: State<'_, AppState>,
    as_of_date: String,
) -> Result<InventoryStockStatusReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_inventory_stock_status_report(&as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_unbilled_job_costs_report(
    state: State<'_, AppState>,
    as_of_date: String,
) -> Result<UnbilledJobCostsReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_unbilled_job_costs_report(&as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_transaction_list_report(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    include_voided_only: bool,
) -> Result<TransactionListReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_transaction_list_report(&start_date, &end_date, include_voided_only)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_audit_trail_report(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<AuditTrailReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_audit_trail_report(&start_date, &end_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_memorized_reports(state: State<'_, AppState>) -> Result<Vec<MemorizedReport>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_memorized_reports().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_memorized_report(
    state: State<'_, AppState>,
    input: NewMemorizedReportInput,
) -> Result<MemorizedReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_memorized_report(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_memorized_report(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_memorized_report(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_item_receipts(state: State<'_, AppState>) -> Result<Vec<ItemReceipt>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_item_receipts().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_item_receipt(
    state: State<'_, AppState>,
    input: NewItemReceiptInput,
) -> Result<ItemReceipt, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_item_receipt(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn convert_item_receipt_to_bill(
    state: State<'_, AppState>,
    receipt_id: String,
    bill_date: String,
    due_date: String,
) -> Result<VendorBill, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .convert_item_receipt_to_bill(&receipt_id, &bill_date, &due_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_customer_refunds(state: State<'_, AppState>) -> Result<Vec<CustomerRefund>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_customer_refunds().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_customer_refund(
    state: State<'_, AppState>,
    input: NewCustomerRefundInput,
) -> Result<CustomerRefund, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_customer_refund(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_billable_costs_for_customer(
    state: State<'_, AppState>,
    customer_id: String,
) -> Result<Vec<BillableCostCandidate>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_billable_costs_for_customer(&customer_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn process_due_memorized_transactions(
    state: State<'_, AppState>,
    as_of_date: String,
) -> Result<i64, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .process_due_memorized_transactions(&as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_check_print_queue(state: State<'_, AppState>) -> Result<Vec<CheckPrintQueueItem>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_check_print_queue()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn queue_check_for_print(
    state: State<'_, AppState>,
    input: QueueCheckPrintInput,
) -> Result<CheckPrintQueueItem, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .queue_check_for_print(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn mark_checks_printed(
    state: State<'_, AppState>,
    input: MarkChecksPrintedInput,
) -> Result<Vec<CheckPrintQueueItem>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .mark_checks_printed(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_document_attachments(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
) -> Result<Vec<DocumentAttachment>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_document_attachments(&entity_type, &entity_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn add_document_attachment(
    state: State<'_, AppState>,
    input: NewDocumentAttachmentInput,
) -> Result<DocumentAttachment, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .add_document_attachment(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_document_attachment(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_document_attachment(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_form_template(
    state: State<'_, AppState>,
    form_type: String,
) -> Result<FormTemplateConfig, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_form_template(&form_type)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_form_template(
    state: State<'_, AppState>,
    input: FormTemplateConfig,
) -> Result<FormTemplateConfig, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.save_form_template(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn batch_reclassify_journal_lines(
    state: State<'_, AppState>,
    input: BatchReclassifyInput,
) -> Result<i64, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .batch_reclassify_journal_lines(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_uom_sets(state: State<'_, AppState>) -> Result<Vec<UnitOfMeasureSet>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_uom_sets().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_uom_set(
    state: State<'_, AppState>,
    input: NewUomSetInput,
) -> Result<UnitOfMeasureSet, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_uom_set(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_app_users(state: State<'_, AppState>) -> Result<Vec<AppUserProfile>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_app_users().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_app_user(
    state: State<'_, AppState>,
    username: String,
    role: String,
) -> Result<AppUserProfile, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_app_user(&username, &role)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn verify_database_integrity(state: State<'_, AppState>) -> Result<DbIntegrityReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .verify_database_integrity()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_mileage_logs(state: State<'_, AppState>) -> Result<Vec<MileageLog>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_mileage_logs().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_mileage_log(
    state: State<'_, AppState>,
    input: NewMileageLogInput,
) -> Result<MileageLog, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_mileage_log(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_inventory_lots(
    state: State<'_, AppState>,
    item_id: Option<String>,
) -> Result<Vec<InventoryLot>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_inventory_lots(item_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_inventory_lot(
    state: State<'_, AppState>,
    input: NewInventoryLotInput,
) -> Result<InventoryLot, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_inventory_lot(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_po_from_sales_order(
    state: State<'_, AppState>,
    so_id: String,
    vendor_id: String,
    po_date: String,
    expected_date: String,
    memo: String,
) -> Result<PurchaseOrder, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_po_from_sales_order(&so_id, &vendor_id, &po_date, &expected_date, &memo)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_closing_password(state: State<'_, AppState>, password: String) -> Result<(), String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .set_closing_password(&password)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn has_closing_password(state: State<'_, AppState>) -> Result<bool, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.has_closing_password().map_err(|e| e.to_string())
}

#[tauri::command]
fn verify_closing_password(state: State<'_, AppState>, password: String) -> Result<bool, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .verify_closing_password(&password)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn void_entry_with_reversal_on_date(
    state: State<'_, AppState>,
    entry_id: String,
    reversal_date: String,
    closing_password: Option<String>,
) -> Result<JournalEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .void_entry_with_reversal_on_date(&entry_id, &reversal_date, closing_password.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_accountants_copy_json(state: State<'_, AppState>) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_accountants_copy_json()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn import_accountant_adjustments_json(
    state: State<'_, AppState>,
    json_payload: String,
) -> Result<AccountantAdjustmentImportResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .import_accountant_adjustments_json(&json_payload)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_payroll_tax_forms_preview(
    state: State<'_, AppState>,
    year: i32,
    quarter: u8,
) -> Result<PayrollTaxFormsPreview, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_payroll_tax_forms_preview(year, quarter)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_fx_revaluation_preview(state: State<'_, AppState>) -> Result<FxRevaluationPreview, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_fx_revaluation_preview()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn post_fx_revaluation(
    state: State<'_, AppState>,
    input: PostFxRevaluationInput,
) -> Result<FxRevaluationResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .post_fx_revaluation(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_bank_sync_connections(
    state: State<'_, AppState>,
) -> Result<Vec<BankSyncConnectionSummary>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_bank_sync_connections()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn connect_simplefin(
    state: State<'_, AppState>,
    input: ConnectSimpleFinInput,
) -> Result<BankSyncConnectionSummary, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .connect_simplefin(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn connect_plaid(
    state: State<'_, AppState>,
    input: ConnectPlaidInput,
) -> Result<BankSyncConnectionSummary, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.connect_plaid(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn map_bank_sync_account(
    state: State<'_, AppState>,
    link_id: String,
    ledger_account_id: Option<String>,
) -> Result<BankSyncAccountLink, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .map_bank_sync_account(&link_id, ledger_account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn sync_bank_connection(
    state: State<'_, AppState>,
    connection_id: String,
    days_back: i64,
) -> Result<BankSyncRunResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .sync_bank_connection(&connection_id, days_back)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_bank_sync_connection(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_bank_sync_connection(&connection_id)
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalBackupEntry {
    pub file_name: String,
    pub path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[tauri::command]
fn list_dashboards(state: State<'_, AppState>) -> Result<Vec<CustomDashboard>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_dashboards().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_dashboard(
    state: State<'_, AppState>,
    input: NewDashboardInput,
) -> Result<CustomDashboard, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_dashboard(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_dashboard(state: State<'_, AppState>, dashboard_id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_dashboard(&dashboard_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_dashboard_widget(
    state: State<'_, AppState>,
    input: UpsertWidgetInput,
) -> Result<DashboardWidget, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_dashboard_widget(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_dashboard_widget(state: State<'_, AppState>, widget_id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_dashboard_widget(&widget_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reorder_dashboard_widgets(
    state: State<'_, AppState>,
    dashboard_id: String,
    ordered_ids: Vec<String>,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .reorder_dashboard_widgets(&dashboard_id, ordered_ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn run_readonly_widget_sql(
    state: State<'_, AppState>,
    sql: String,
) -> Result<WidgetQueryResult, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.run_readonly_widget_sql(&sql).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_dashboard_monthly_trend(
    state: State<'_, AppState>,
    months: i64,
) -> Result<Vec<MonthlyTrendPoint>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_dashboard_monthly_trend(months)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_cash_flow_forecast(
    state: State<'_, AppState>,
    days: i64,
) -> Result<CashFlowForecastReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.get_cash_flow_forecast(days).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_financial_goals(state: State<'_, AppState>) -> Result<Vec<FinancialGoal>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_financial_goals().map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_financial_goal(
    state: State<'_, AppState>,
    input: UpsertFinancialGoalInput,
) -> Result<FinancialGoal, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.upsert_financial_goal(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_financial_goal(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.delete_financial_goal(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn calculate_debt_payoff_plan(
    state: State<'_, AppState>,
    extra_monthly_cents: i64,
    strategy: String,
) -> Result<DebtPayoffSimulation, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .calculate_debt_payoff_plan(extra_monthly_cents, &strategy)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_smart_alerts(state: State<'_, AppState>) -> Result<Vec<SmartAlert>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.get_smart_alerts().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_all_tags(state: State<'_, AppState>) -> Result<Vec<TagUsageSummary>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_all_tags().map_err(|e| e.to_string())
}

#[tauri::command]
fn add_transaction_tag(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
    tag: String,
) -> Result<TransactionTag, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .add_transaction_tag(&entity_type, &entity_id, &tag)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_transaction_tag(state: State<'_, AppState>, tag_id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .remove_transaction_tag(&tag_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_entity_tags(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
) -> Result<Vec<TransactionTag>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_entity_tags(&entity_type, &entity_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn search_transactions_by_tag(
    state: State<'_, AppState>,
    tag: String,
) -> Result<Vec<TaggedEntrySummary>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .search_transactions_by_tag(&tag)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_all_attachments(state: State<'_, AppState>) -> Result<Vec<DocumentAttachment>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_all_attachments().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_attachment_base64(
    state: State<'_, AppState>,
    id: String,
) -> Result<DocumentAttachment, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.get_attachment_base64(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_app_lock_pin(state: State<'_, AppState>, pin: String) -> Result<(), String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.set_app_lock_pin(&pin).map_err(|e| e.to_string())
}

#[tauri::command]
fn has_app_lock_pin(state: State<'_, AppState>) -> Result<bool, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.has_app_lock_pin().map_err(|e| e.to_string())
}

#[tauri::command]
fn verify_app_lock_pin(state: State<'_, AppState>, pin: String) -> Result<bool, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.verify_app_lock_pin(&pin).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_local_backup(
    state: State<'_, AppState>,
    label: Option<String>,
) -> Result<LocalBackupEntry, String> {
    let backups_dir = current_companies_dir(&state)?.join("backups");
    std::fs::create_dir_all(&backups_dir).map_err(|e| e.to_string())?;

    let active_name = {
        let p = state
            .db_path
            .lock()
            .map_err(|_| "Failed to lock db_path mutex".to_string())?;
        p.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("company")
            .trim_end_matches(".ledger")
            .to_string()
    };
    let slug = label
        .as_deref()
        .map(sanitize_company_slug)
        .filter(|s| !s.is_empty() && s != "company")
        .unwrap_or(active_name);
    let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let file_name = format!("{slug}_{stamp}.ledger.db");
    let dest = backups_dir.join(&file_name);

    {
        let storage = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        storage.vacuum_backup_to(&dest).map_err(|e| e.to_string())?;
    }

    let meta = std::fs::metadata(&dest).map_err(|e| e.to_string())?;
    Ok(LocalBackupEntry {
        file_name,
        path: dest.to_string_lossy().to_string(),
        size_bytes: meta.len(),
        created_at: chrono::Utc::now().to_rfc3339(),
    })
}

#[tauri::command]
fn list_local_backups(state: State<'_, AppState>) -> Result<Vec<LocalBackupEntry>, String> {
    let backups_dir = current_companies_dir(&state)?.join("backups");
    if !backups_dir.exists() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(&backups_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if !file_name.ends_with(".ledger.db") {
            continue;
        }
        let meta = entry.metadata().map_err(|e| e.to_string())?;
        let modified: chrono::DateTime<chrono::Utc> = meta
            .modified()
            .map(chrono::DateTime::<chrono::Utc>::from)
            .unwrap_or_else(|_| chrono::Utc::now());
        entries.push(LocalBackupEntry {
            file_name,
            path: path.to_string_lossy().to_string(),
            size_bytes: meta.len(),
            created_at: modified.to_rfc3339(),
        });
    }
    entries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(entries)
}

#[tauri::command]
fn restore_local_backup(
    state: State<'_, AppState>,
    backup_path: String,
) -> Result<CompanyStatusResponse, String> {
    let backups_dir = current_companies_dir(&state)?.join("backups");
    std::fs::create_dir_all(&backups_dir).map_err(|e| e.to_string())?;
    let canon_dir = std::fs::canonicalize(&backups_dir).map_err(|e| e.to_string())?;
    let canon_src = std::fs::canonicalize(backup_path.trim()).map_err(|e| e.to_string())?;
    if !canon_src.starts_with(&canon_dir) {
        return Err("Backup path must reside inside the local backups directory".into());
    }

    let active_path = {
        let p = state
            .db_path
            .lock()
            .map_err(|_| "Failed to lock db_path mutex".to_string())?;
        p.clone()
    };

    let pre_restore = backups_dir.join(format!(
        "pre_restore_{}.ledger.db",
        chrono::Utc::now().format("%Y%m%d_%H%M%S")
    ));

    let mut storage_guard = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let _ = storage_guard.vacuum_backup_to(&pre_restore);
    // Swap to temporary in-memory storage to release the file lock cleanly before overwriting.
    *storage_guard = LedgerStorage::open_in_memory().map_err(|e| e.to_string())?;

    let wal = PathBuf::from(format!("{}-wal", active_path.to_string_lossy()));
    let shm = PathBuf::from(format!("{}-shm", active_path.to_string_lossy()));
    let _ = std::fs::remove_file(&wal);
    let _ = std::fs::remove_file(&shm);
    std::fs::copy(&canon_src, &active_path).map_err(|e| e.to_string())?;

    let mut restored = LedgerStorage::open(&active_path).map_err(|e| e.to_string())?;
    let company = ensure_default_company(&mut restored)?;
    *storage_guard = restored;

    Ok(CompanyStatusResponse {
        db_path: active_path.to_string_lossy().to_string(),
        company,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ScheduledBackupResult {
    pub ran: bool,
    pub reason: String,
    pub backup: Option<LocalBackupEntry>,
    pub pruned_count: usize,
}

#[tauri::command]
fn validate_qb_export(state: State<'_, AppState>) -> Result<QbExportValidationReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.validate_qb_export().map_err(|e| e.to_string())
}

#[tauri::command]
fn export_qbo_migration_pack_zip(state: State<'_, AppState>) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_qbo_migration_pack_zip()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_company_qbxml(state: State<'_, AppState>) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.export_company_to_qbxml().map_err(|e| e.to_string())
}

#[tauri::command]
fn export_account_to_qbo(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_account_to_qbo(&account_id)
        .map_err(|e| e.to_string())
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[tauri::command]
fn export_company_ledger_db_snapshot(state: State<'_, AppState>) -> Result<String, String> {
    let tmp_path = std::env::temp_dir().join(format!(
        "ledger_snapshot_{}_{}.ledger.db",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let backup_res = {
        let storage = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        storage
            .vacuum_backup_to(&tmp_path)
            .map_err(|e| e.to_string())
    };
    if let Err(err) = backup_res {
        remove_sqlite_file_and_sidecars(&tmp_path);
        return Err(err);
    }
    let read_res = std::fs::read(&tmp_path).map_err(|e| e.to_string());
    remove_sqlite_file_and_sidecars(&tmp_path);
    Ok(encode_base64(&read_res?))
}

#[tauri::command]
fn export_company_ledger_json(
    state: State<'_, AppState>,
    filter: Option<LedgerExportFilter>,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_company_to_ledger_json(filter)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_company_ledger_enc(
    state: State<'_, AppState>,
    password: String,
    filter: Option<LedgerExportFilter>,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_company_to_ledger_enc(&password, filter)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn preview_ledger_archive(
    state: State<'_, AppState>,
    content: String,
    password: Option<String>,
) -> Result<LedgerArchivePreview, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .preview_ledger_archive(&content, password.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn import_ledger_archive(
    state: State<'_, AppState>,
    content: String,
    password: Option<String>,
    duplicate_policy: String,
) -> Result<LedgerArchiveImportResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .import_ledger_archive(&content, password.as_deref(), &duplicate_policy)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_company_qbj(
    state: State<'_, AppState>,
    scope: Option<QbExportScope>,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_company_to_qbj(scope)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_company_iif_scoped(
    state: State<'_, AppState>,
    scope: Option<QbExportScope>,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_company_to_iif_scoped(scope)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_company_qbxml_scoped(
    state: State<'_, AppState>,
    scope: Option<QbExportScope>,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_company_to_qbxml_scoped(scope)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_qbo_workbook_xlsx(
    state: State<'_, AppState>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_qbo_workbook_xlsx(date_from.as_deref(), date_to.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_qbo_migration_pack_zip_scoped(
    state: State<'_, AppState>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_qbo_migration_pack_zip_scoped(date_from.as_deref(), date_to.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn analyze_qb_import_duplicates(
    state: State<'_, AppState>,
    preview: QbImportPreview,
) -> Result<QbDuplicateReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .analyze_qb_import_duplicates(&preview)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn commit_qb_import_with_policy(
    state: State<'_, AppState>,
    preview: QbImportPreview,
    duplicate_policy: String,
) -> Result<QbImportCommitResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .commit_qb_import_with_policy(&preview, &duplicate_policy)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn inspect_csv_headers(content: String) -> CsvHeaderInspection {
    storage_inspect_csv_headers(&content)
}

#[tauri::command]
fn preview_csv_with_mapping(
    state: State<'_, AppState>,
    file_name: String,
    content: String,
    mapping: CsvColumnMapping,
) -> Result<QbImportPreview, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .preview_csv_with_mapping(&file_name, &content, &mapping)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_qbo_api_config(state: State<'_, AppState>) -> Result<QboApiConfigSummary, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_qbo_api_config_summary()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_qbo_api_config(
    state: State<'_, AppState>,
    input: SaveQboApiConfigInput,
) -> Result<QboApiConfigSummary, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_qbo_api_config(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn build_qbo_authorize_url(
    state: State<'_, AppState>,
    redirect_uri: String,
    state_token: String,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .build_qbo_authorize_url(&redirect_uri, &state_token)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn refresh_qbo_oauth_token(state: State<'_, AppState>) -> Result<QboApiConfigSummary, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .refresh_qbo_oauth_token()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn pull_from_qbo_api(state: State<'_, AppState>) -> Result<QboSyncResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.pull_from_qbo_api().map_err(|e| e.to_string())
}

#[tauri::command]
fn push_to_qbo_api(
    state: State<'_, AppState>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<QboSyncResult, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .push_to_qbo_api(date_from.as_deref(), date_to.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_1099_filing_summary(
    state: State<'_, AppState>,
    tax_year: i32,
) -> Result<Form1099FilingSummary, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_1099_filing_summary(tax_year)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_1099_iris_csv(
    state: State<'_, AppState>,
    tax_year: i32,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_1099_iris_csv(tax_year)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_account_tax_mappings(state: State<'_, AppState>) -> Result<Vec<AccountTaxMapping>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_account_tax_mappings().map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_account_tax_mapping(
    state: State<'_, AppState>,
    input: UpsertTaxMappingInput,
) -> Result<AccountTaxMapping, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_account_tax_mapping(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn auto_map_tax_lines(
    state: State<'_, AppState>,
    tax_form: String,
) -> Result<Vec<AccountTaxMapping>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .auto_map_tax_lines(&tax_form)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_tax_line_summary(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    tax_form: String,
) -> Result<TaxLineSummaryReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_tax_line_summary(&start_date, &end_date, &tax_form)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_txf(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    tax_form: String,
) -> Result<String, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_txf(&start_date, &end_date, &tax_form)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_cpa_audit_bundle_zip(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<String, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_cpa_audit_bundle_zip(&start_date, &end_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_email_settings(state: State<'_, AppState>) -> Result<EmailSettings, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.get_email_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_email_settings(
    state: State<'_, AppState>,
    input: EmailSettings,
) -> Result<EmailSettings, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.save_email_settings(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_email_outbox_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<EmailOutboxLogEntry>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_email_outbox_logs(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn record_email_dispatch(
    state: State<'_, AppState>,
    input: RecordEmailDispatchInput,
) -> Result<EmailOutboxLogEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .record_email_dispatch(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_overdue_invoice_reminders(
    state: State<'_, AppState>,
    as_of_date: String,
) -> Result<Vec<OverdueInvoiceReminder>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_overdue_invoice_reminders(&as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_scanner_settings(state: State<'_, AppState>) -> Result<ScannerSettings, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.get_scanner_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_scanner_settings(
    state: State<'_, AppState>,
    input: SaveScannerSettingsInput,
) -> Result<ScannerSettings, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_scanner_settings(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn parse_receipt_content(
    state: State<'_, AppState>,
    input: ScanReceiptInput,
) -> Result<ScannedReceiptDraft, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .parse_receipt_content(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_split_transaction(
    state: State<'_, AppState>,
    input: CreateSplitTransactionInput,
) -> Result<JournalEntry, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_split_transaction(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_bill_calendar(
    state: State<'_, AppState>,
    year: i32,
    month: u32,
) -> Result<BillCalendarReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_bill_calendar(year, month)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_investment_holdings(state: State<'_, AppState>) -> Result<Vec<InvestmentHolding>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_investment_holdings()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_investment_holding(
    state: State<'_, AppState>,
    input: UpsertInvestmentHoldingInput,
) -> Result<InvestmentHolding, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_investment_holding(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_investment_holding(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_investment_holding(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn record_net_worth_snapshot(
    state: State<'_, AppState>,
    snapshot_date: String,
) -> Result<NetWorthSnapshot, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .record_net_worth_snapshot(&snapshot_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_net_worth_history(
    state: State<'_, AppState>,
    months: Option<usize>,
) -> Result<Vec<NetWorthSnapshot>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_net_worth_history(months.unwrap_or(6))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_backup_schedule_config(
    state: State<'_, AppState>,
) -> Result<BackupScheduleConfig, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_backup_schedule_config()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_backup_schedule_config(
    state: State<'_, AppState>,
    input: SaveBackupScheduleInput,
) -> Result<BackupScheduleConfig, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_backup_schedule_config(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn run_scheduled_backup_now(
    state: State<'_, AppState>,
    force: Option<bool>,
) -> Result<ScheduledBackupResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    let cfg = storage
        .get_backup_schedule_config()
        .map_err(|e| e.to_string())?;
    if !is_backup_due(&cfg, force.unwrap_or(false)) {
        return Ok(ScheduledBackupResult {
            ran: false,
            reason: if cfg.enabled {
                "Latest scheduled backup is still within the configured interval.".to_string()
            } else {
                "Automated scheduled backups are disabled.".to_string()
            },
            backup: None,
            pruned_count: 0,
        });
    }

    let dest_dir = if cfg.target_dir.trim().is_empty() {
        current_companies_dir(&state)?.join("backups")
    } else {
        PathBuf::from(cfg.target_dir.trim())
    };
    std::fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;

    let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let file_name = format!("auto_backup_{stamp}.ledger.db");
    let dest = dest_dir.join(&file_name);
    storage.vacuum_backup_to(&dest).map_err(|e| e.to_string())?;

    let now_rfc3339 = chrono::Utc::now().to_rfc3339();
    storage
        .mark_scheduled_backup_completed(&now_rfc3339)
        .map_err(|e| e.to_string())?;

    let meta = std::fs::metadata(&dest).map_err(|e| e.to_string())?;

    // Retention pruning for auto_backup_*.ledger.db files
    let mut auto_files: Vec<(chrono::DateTime<chrono::Utc>, PathBuf)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dest_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if name.starts_with("auto_backup_") && name.ends_with(".ledger.db") {
                if let Ok(m) = entry.metadata() {
                    let t: chrono::DateTime<chrono::Utc> = m
                        .modified()
                        .map(chrono::DateTime::<chrono::Utc>::from)
                        .unwrap_or_else(|_| chrono::Utc::now());
                    auto_files.push((t, p));
                }
            }
        }
    }
    auto_files.sort_by(|a, b| b.0.cmp(&a.0));
    let keep = cfg.retention_count.max(1) as usize;
    let mut pruned_count = 0usize;
    if auto_files.len() > keep {
        for (_, old_path) in auto_files.into_iter().skip(keep) {
            if std::fs::remove_file(old_path).is_ok() {
                pruned_count += 1;
            }
        }
    }

    Ok(ScheduledBackupResult {
        ran: true,
        reason: "Scheduled backup completed successfully.".to_string(),
        backup: Some(LocalBackupEntry {
            file_name,
            path: dest.to_string_lossy().to_string(),
            size_bytes: meta.len(),
            created_at: now_rfc3339,
        }),
        pruned_count,
    })
}

fn detect_installed_bundle_hint() -> Option<&'static str> {
    match tauri::utils::platform::bundle_type() {
        Some(BundleType::Deb) => Some("deb"),
        Some(BundleType::Rpm) => Some("rpm"),
        Some(BundleType::AppImage) => Some("appimage"),
        Some(BundleType::Msi) => Some("msi"),
        Some(BundleType::Nsis) => Some("nsis"),
        Some(BundleType::Dmg | BundleType::App) => Some("dmg"),
        _ => None,
    }
}

#[tauri::command]
async fn check_for_app_updates() -> Result<AppUpdateStatus, String> {
    let bundle_hint = detect_installed_bundle_hint();
    tauri::async_runtime::spawn_blocking(move || {
        check_github_latest_release_for_bundle(env!("CARGO_PKG_VERSION"), bundle_hint)
    })
    .await
    .map_err(|e| format!("Failed checking updates: {e}"))
}

fn emit_update_progress(
    app: &AppHandle,
    phase: &str,
    message: impl Into<String>,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
) {
    let percent = total_bytes
        .filter(|&t| t > 0)
        .map(|t| ((downloaded_bytes.saturating_mul(100)) / t).min(100) as u8);
    let _ = app.emit(
        "update-install-progress",
        UpdateInstallProgress {
            phase: phase.to_string(),
            message: message.into(),
            downloaded_bytes,
            total_bytes,
            percent,
        },
    );
}

#[tauri::command]
async fn download_and_install_update(
    app: AppHandle,
    status: AppUpdateStatus,
) -> Result<UpdateInstallResult, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<UpdateInstallResult, String> {
        if status.download_url.trim().is_empty() || status.asset_name.trim().is_empty() {
            return Err("No downloadable installer asset found for this platform on GitHub Releases.".to_string());
        }
        validate_github_release_url(&status.download_url)?;
        let safe_asset = sanitize_asset_filename(&status.asset_name)?;
        let safe_version = sanitize_asset_filename(&status.latest_version)?;

        let updates_root = std::env::temp_dir().join("ledger-updates");
        let stage_dir = updates_root.join(&safe_version);
        std::fs::create_dir_all(&stage_dir)
            .map_err(|e| format!("Failed creating staging directory: {e}"))?;

        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&updates_root, std::fs::Permissions::from_mode(0o755));
            let _ = std::fs::set_permissions(&stage_dir, std::fs::Permissions::from_mode(0o755));
        }

        let installer_path = stage_dir.join(&safe_asset);
        emit_update_progress(
            &app,
            "downloading",
            format!("Downloading {safe_asset}..."),
            0,
            None,
        );
        download_release_file(&status.download_url, &installer_path, |dl, tot| {
            emit_update_progress(
                &app,
                "downloading",
                format!("Downloading {safe_asset}..."),
                dl,
                tot,
            );
        })?;

        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            let lower = safe_asset.to_lowercase();
            if lower.ends_with(".deb") {
                std::fs::set_permissions(&installer_path, std::fs::Permissions::from_mode(0o644))
                    .map_err(|e| format!("Failed setting permissions on package: {e}"))?;
                let pkexec_bin = if Path::new("/usr/bin/pkexec").exists() {
                    "/usr/bin/pkexec"
                } else {
                    "pkexec"
                };
                emit_update_progress(
                    &app,
                    "authenticating",
                    "Requesting administrator authentication to install .deb package...",
                    1,
                    Some(1),
                );
                let use_apt = Path::new("/usr/bin/apt-get").exists();
                let mut cmd = std::process::Command::new(pkexec_bin);
                if use_apt {
                    cmd.args([
                        "/usr/bin/apt-get",
                        "install",
                        "-y",
                        "--allow-downgrades",
                        "-o",
                        "Dpkg::Options::=--force-confdef",
                        "-o",
                        "Dpkg::Options::=--force-confold",
                    ])
                    .arg(&installer_path);
                } else {
                    let dpkg_bin = if Path::new("/usr/bin/dpkg").exists() {
                        "/usr/bin/dpkg"
                    } else {
                        "dpkg"
                    };
                    cmd.args([dpkg_bin, "-i"]).arg(&installer_path);
                }
                emit_update_progress(
                    &app,
                    "installing",
                    format!("Installing {safe_asset}..."),
                    1,
                    Some(1),
                );
                let output = cmd
                    .output()
                    .map_err(|e| format!("Failed launching pkexec installer: {e}"))?;
                if !output.status.success() {
                    if matches!(output.status.code(), Some(126) | Some(127)) {
                        return Err("Administrator authentication was cancelled.".to_string());
                    }
                    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    let details = if !stderr.is_empty() { stderr } else { stdout };
                    return Err(format!(
                        "Package installation failed (exit {:?}): {}",
                        output.status.code(),
                        details
                    ));
                }
                emit_update_progress(
                    &app,
                    "completed",
                    format!("Installed Ledger v{safe_version}."),
                    1,
                    Some(1),
                );
                return Ok(UpdateInstallResult {
                    installed: true,
                    installer_launched: true,
                    cert_updated: false,
                    cert_thumbprint: None,
                    relaunch_recommended: true,
                    should_exit_now: false,
                    downloaded_path: installer_path.to_string_lossy().to_string(),
                    message: format!(
                        "Installed {safe_asset} (v{safe_version}). Restart Ledger to run the new version."
                    ),
                });
            }

            if lower.ends_with(".rpm") {
                std::fs::set_permissions(&installer_path, std::fs::Permissions::from_mode(0o644))
                    .map_err(|e| format!("Failed setting permissions on package: {e}"))?;
                let pkexec_bin = if Path::new("/usr/bin/pkexec").exists() {
                    "/usr/bin/pkexec"
                } else {
                    "pkexec"
                };
                emit_update_progress(
                    &app,
                    "authenticating",
                    "Requesting administrator authentication to install .rpm package...",
                    1,
                    Some(1),
                );
                let mut cmd = std::process::Command::new(pkexec_bin);
                if Path::new("/usr/bin/dnf").exists() {
                    cmd.args(["/usr/bin/dnf", "install", "-y"])
                        .arg(&installer_path);
                } else {
                    let rpm_bin = if Path::new("/usr/bin/rpm").exists() {
                        "/usr/bin/rpm"
                    } else {
                        "rpm"
                    };
                    cmd.args([rpm_bin, "-Uvh"]).arg(&installer_path);
                }
                emit_update_progress(
                    &app,
                    "installing",
                    format!("Installing {safe_asset}..."),
                    1,
                    Some(1),
                );
                let output = cmd
                    .output()
                    .map_err(|e| format!("Failed launching pkexec installer: {e}"))?;
                if !output.status.success() {
                    if matches!(output.status.code(), Some(126) | Some(127)) {
                        return Err("Administrator authentication was cancelled.".to_string());
                    }
                    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    let details = if !stderr.is_empty() { stderr } else { stdout };
                    return Err(format!(
                        "RPM installation failed (exit {:?}): {}",
                        output.status.code(),
                        details
                    ));
                }
                emit_update_progress(
                    &app,
                    "completed",
                    format!("Installed Ledger v{safe_version}."),
                    1,
                    Some(1),
                );
                return Ok(UpdateInstallResult {
                    installed: true,
                    installer_launched: true,
                    cert_updated: false,
                    cert_thumbprint: None,
                    relaunch_recommended: true,
                    should_exit_now: false,
                    downloaded_path: installer_path.to_string_lossy().to_string(),
                    message: format!(
                        "Installed {safe_asset} (v{safe_version}). Restart Ledger to run the new version."
                    ),
                });
            }

            if lower.ends_with(".appimage") {
                std::fs::set_permissions(&installer_path, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| format!("Failed making AppImage executable: {e}"))?;
                if let Some(current_appimage) = std::env::var_os("APPIMAGE") {
                    let target_path = PathBuf::from(&current_appimage);
                    if target_path.exists() {
                        emit_update_progress(
                            &app,
                            "installing",
                            "Replacing running AppImage...",
                            1,
                            Some(1),
                        );
                        let new_path = target_path.with_extension("AppImage.new");
                        std::fs::copy(&installer_path, &new_path)
                            .map_err(|e| format!("Failed staging AppImage update: {e}"))?;
                        std::fs::set_permissions(
                            &new_path,
                            std::fs::Permissions::from_mode(0o755),
                        )
                        .map_err(|e| format!("Failed setting AppImage permissions: {e}"))?;
                        std::fs::rename(&new_path, &target_path)
                            .map_err(|e| format!("Failed replacing AppImage: {e}"))?;
                        emit_update_progress(
                            &app,
                            "completed",
                            format!("Updated AppImage to v{safe_version}."),
                            1,
                            Some(1),
                        );
                        return Ok(UpdateInstallResult {
                            installed: true,
                            installer_launched: true,
                            cert_updated: false,
                            cert_thumbprint: None,
                            relaunch_recommended: true,
                            should_exit_now: false,
                            downloaded_path: target_path.to_string_lossy().to_string(),
                            message: format!(
                                "Updated AppImage to v{safe_version}. Restart Ledger to launch the new version."
                            ),
                        });
                    }
                }
                emit_update_progress(
                    &app,
                    "completed",
                    format!("Downloaded executable AppImage to {}", installer_path.display()),
                    1,
                    Some(1),
                );
                return Ok(UpdateInstallResult {
                    installed: false,
                    installer_launched: false,
                    cert_updated: false,
                    cert_thumbprint: None,
                    relaunch_recommended: false,
                    should_exit_now: false,
                    downloaded_path: installer_path.to_string_lossy().to_string(),
                    message: format!(
                        "Downloaded executable AppImage to {}. Launch it directly to run v{safe_version}.",
                        installer_path.display()
                    ),
                });
            }

            return Ok(UpdateInstallResult {
                installed: false,
                installer_launched: false,
                cert_updated: false,
                cert_thumbprint: None,
                relaunch_recommended: false,
                should_exit_now: false,
                downloaded_path: installer_path.to_string_lossy().to_string(),
                message: format!(
                    "Downloaded update file to {}.",
                    installer_path.display()
                ),
            });
        }

        #[cfg(target_os = "windows")]
        {
            let mut downloaded_cert_path: Option<PathBuf> = None;
            let mut cert_thumbprint: Option<String> = None;
            let mut needs_cert_install = false;

            if !status.cert_download_url.trim().is_empty()
                && validate_github_release_url(&status.cert_download_url).is_ok()
            {
                emit_update_progress(
                    &app,
                    "checking_cert",
                    "Checking publisher certificate...",
                    1,
                    Some(1),
                );
                let cert_filename = if status.cert_asset_name.trim().is_empty() {
                    "not-rocket-science-codesign.cer".to_string()
                } else {
                    sanitize_asset_filename(&status.cert_asset_name)?
                };
                let cert_path = stage_dir.join(cert_filename);
                download_release_file(&status.cert_download_url, &cert_path, |_, _| {})?;

                let check_out = std::process::Command::new("powershell.exe")
                    .env("LEDGER_CER_PATH", &cert_path)
                    .args([
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        "$cert = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($env:LEDGER_CER_PATH); $tp = $cert.Thumbprint; $inRoot = Test-Path (\"Cert:\\LocalMachine\\Root\\\" + $tp); $inPub = Test-Path (\"Cert:\\LocalMachine\\TrustedPublisher\\\" + $tp); if ($inRoot -and $inPub) { \"TRUSTED|$tp\" } else { \"NEEDS_INSTALL|$tp\" }",
                    ])
                    .output()
                    .map_err(|e| format!("Failed checking Windows certificate store: {e}"))?;

                let stdout = String::from_utf8_lossy(&check_out.stdout).trim().to_string();
                if let Some((state, tp)) = stdout.split_once('|') {
                    cert_thumbprint = Some(tp.trim().to_string());
                    if state != "TRUSTED" {
                        needs_cert_install = true;
                        downloaded_cert_path = Some(cert_path);
                    }
                } else {
                    needs_cert_install = true;
                    downloaded_cert_path = Some(cert_path);
                }
            }

            let apply_script_path = stage_dir.join("apply-update.ps1");
            let apply_script = r#"param(
    [int]$ParentPid,
    [string]$InstallerPath,
    [string]$CertPath
)
$ErrorActionPreference = 'Stop'
if (-not [string]::IsNullOrWhiteSpace($CertPath) -and (Test-Path -LiteralPath $CertPath)) {
    Import-Certificate -FilePath $CertPath -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
    Import-Certificate -FilePath $CertPath -CertStoreLocation Cert:\LocalMachine\TrustedPublisher | Out-Null
}
Unblock-File -LiteralPath $InstallerPath -ErrorAction SilentlyContinue
if ($ParentPid -gt 0) {
    Wait-Process -Id $ParentPid -Timeout 30 -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500
}
if ($InstallerPath.ToLowerInvariant().EndsWith('.msi')) {
    Start-Process -FilePath 'msiexec.exe' -ArgumentList @('/i', $InstallerPath, '/qb') -Wait
} else {
    Start-Process -FilePath $InstallerPath -Wait
}
"#;
            std::fs::write(&apply_script_path, apply_script)
                .map_err(|e| format!("Failed writing Windows update helper script: {e}"))?;

            let pid_str = std::process::id().to_string();
            let installer_str = installer_path.to_string_lossy().to_string();
            let script_str = apply_script_path.to_string_lossy().to_string();

            if needs_cert_install {
                let cert_str = downloaded_cert_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                emit_update_progress(
                    &app,
                    "authenticating",
                    "Requesting Windows administrator approval (UAC) to update certificate and launch installer...",
                    1,
                    Some(1),
                );
                let runas_out = std::process::Command::new("powershell.exe")
                    .env("LEDGER_UPD_SCRIPT", &script_str)
                    .env("LEDGER_UPD_PID", &pid_str)
                    .env("LEDGER_UPD_INSTALLER", &installer_str)
                    .env("LEDGER_UPD_CERT", &cert_str)
                    .args([
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        "Start-Process -FilePath 'powershell.exe' -Verb RunAs -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',$env:LEDGER_UPD_SCRIPT,'-ParentPid',$env:LEDGER_UPD_PID,'-InstallerPath',$env:LEDGER_UPD_INSTALLER,'-CertPath',$env:LEDGER_UPD_CERT)",
                    ])
                    .output()
                    .map_err(|e| format!("Failed requesting UAC elevation: {e}"))?;

                if !runas_out.status.success() {
                    return Err("Windows administrator approval (UAC) was cancelled.".to_string());
                }

                emit_update_progress(
                    &app,
                    "completed",
                    "Certificate installation and update installer launched.",
                    1,
                    Some(1),
                );
                return Ok(UpdateInstallResult {
                    installed: false,
                    installer_launched: true,
                    cert_updated: true,
                    cert_thumbprint,
                    relaunch_recommended: false,
                    should_exit_now: true,
                    downloaded_path: installer_str,
                    message: format!(
                        "Updated publisher certificate and launched {safe_asset}. Closing Ledger to finish installation..."
                    ),
                });
            }

            let _ = std::process::Command::new("powershell.exe")
                .env("LEDGER_UPD_INSTALLER", &installer_str)
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    "Unblock-File -LiteralPath $env:LEDGER_UPD_INSTALLER -ErrorAction SilentlyContinue",
                ])
                .output();

            emit_update_progress(
                &app,
                "installing",
                format!("Launching {safe_asset}..."),
                1,
                Some(1),
            );
            std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-WindowStyle",
                    "Hidden",
                    "-File",
                    &script_str,
                    "-ParentPid",
                    &pid_str,
                    "-InstallerPath",
                    &installer_str,
                    "-CertPath",
                    "",
                ])
                .spawn()
                .map_err(|e| format!("Failed launching Windows update installer: {e}"))?;

            emit_update_progress(
                &app,
                "completed",
                format!("Launched {safe_asset}."),
                1,
                Some(1),
            );
            return Ok(UpdateInstallResult {
                installed: false,
                installer_launched: true,
                cert_updated: false,
                cert_thumbprint,
                relaunch_recommended: false,
                should_exit_now: true,
                downloaded_path: installer_str,
                message: format!(
                    "Launched {safe_asset}. Closing Ledger to finish installation..."
                ),
            });
        }

        #[cfg(target_os = "macos")]
        {
            emit_update_progress(
                &app,
                "installing",
                format!("Opening {safe_asset}..."),
                1,
                Some(1),
            );
            std::process::Command::new("open")
                .arg(&installer_path)
                .spawn()
                .map_err(|e| format!("Failed opening installer image: {e}"))?;
            emit_update_progress(
                &app,
                "completed",
                format!("Opened {safe_asset}."),
                1,
                Some(1),
            );
            return Ok(UpdateInstallResult {
                installed: false,
                installer_launched: true,
                cert_updated: false,
                cert_thumbprint: None,
                relaunch_recommended: false,
                should_exit_now: false,
                downloaded_path: installer_path.to_string_lossy().to_string(),
                message: format!(
                    "Downloaded and opened {safe_asset}. Drag Ledger to Applications to finish updating."
                ),
            });
        }

        #[allow(unreachable_code)]
        Ok(UpdateInstallResult {
            installed: false,
            installer_launched: false,
            cert_updated: false,
            cert_thumbprint: None,
            relaunch_recommended: false,
            should_exit_now: false,
            downloaded_path: installer_path.to_string_lossy().to_string(),
            message: format!("Downloaded update to {}.", installer_path.display()),
        })
    })
    .await
    .map_err(|e| format!("Update installation task failed: {e}"))?
}

#[tauri::command]
fn relaunch_app(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let current = std::env::current_exe()
            .map_err(|e| format!("Unable to resolve executable path: {e}"))?;
        let raw = current.to_string_lossy();
        let clean = raw.strip_suffix(" (deleted)").unwrap_or(&raw);
        let exe_path = PathBuf::from(clean);
        std::process::Command::new(&exe_path)
            .spawn()
            .map_err(|e| format!("Failed relaunching {}: {e}", exe_path.display()))?;
        app.exit(0);
        #[allow(unreachable_code)]
        return Ok(());
    }
    #[cfg(not(target_os = "linux"))]
    {
        app.restart();
    }
}

#[tauri::command]
fn exit_app_for_update(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Only http:// and https:// URLs are allowed".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .spawn()
            .map_err(|e| format!("Failed opening URL: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("Failed opening URL: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("Failed opening URL: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn get_os_theme(window: tauri::Window) -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(output) = std::process::Command::new("/usr/bin/gsettings")
            .args(["get", "org.gnome.desktop.interface", "color-scheme"])
            .output()
        {
            if output.status.success() {
                let s = String::from_utf8_lossy(&output.stdout).to_lowercase();
                if s.contains("prefer-dark") || s.contains("dark") {
                    return "dark".to_string();
                }
                if s.contains("prefer-light") || s.contains("default") {
                    if let Ok(gtk_out) = std::process::Command::new("/usr/bin/gsettings")
                        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
                        .output()
                    {
                        let gtk_str = String::from_utf8_lossy(&gtk_out.stdout).to_lowercase();
                        if gtk_str.contains("dark") {
                            return "dark".to_string();
                        }
                    }
                    return "light".to_string();
                }
            }
        }
    }

    match window.theme() {
        Ok(tauri::Theme::Dark) => "dark".to_string(),
        Ok(tauri::Theme::Light) => "light".to_string(),
        _ => "light".to_string(),
    }
}

// ============================================================================
// LLM Agent Commands (16)
// ============================================================================

#[tauri::command]
fn get_llm_provider_config(
    state: State<'_, AppState>,
) -> Result<LlmProviderConfigSummary, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.get_llm_provider_config().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_llm_provider_config(
    state: State<'_, AppState>,
    input: SaveLlmProviderConfigInput,
) -> Result<LlmProviderConfigSummary, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_llm_provider_config(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn test_llm_provider_connection(
    state: State<'_, AppState>,
) -> Result<LlmConnectionTestResult, String> {
    let prepared = {
        let storage = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        storage
            .prepare_llm_connection_test()
            .map_err(|e| e.to_string())?
    };
    tauri::async_runtime::spawn_blocking(move || execute_prepared_connection_test(prepared))
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
async fn list_llm_provider_models(
    state: State<'_, AppState>,
    input: Option<ListLlmModelsInput>,
) -> Result<ListLlmModelsResult, String> {
    let prepared = {
        let storage = state.storage.lock().map_err(|e| e.to_string())?;
        storage
            .prepare_list_llm_models(input)
            .map_err(|e| e.to_string())?
    };
    tauri::async_runtime::spawn_blocking(move || execute_prepared_list_llm_models(prepared))
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
fn execute_agent_readonly_tool(
    state: State<'_, AppState>,
    tool_name: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .execute_agent_readonly_tool(&tool_name, &args)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_agent_sessions(state: State<'_, AppState>) -> Result<Vec<AgentSessionSummary>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_agent_sessions().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_agent_session_messages(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<AgentMessageRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_agent_session_messages(&session_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn run_agent_chat_turn(
    state: State<'_, AppState>,
    input: AgentChatInput,
) -> Result<AgentChatResponse, String> {
    let prepared = {
        let mut storage = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        storage
            .prepare_agent_chat_turn(input)
            .map_err(|e| e.to_string())?
    };
    let remote_result = match prepared.remote_call.clone() {
        Some(call) => {
            let res = tauri::async_runtime::spawn_blocking(move || {
                execute_prepared_llm_call(&call).map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| format!("Task join error: {e}"))?;
            Some(res)
        }
        None => None,
    };
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .finalize_agent_chat_turn(prepared, remote_result)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_agent_proposals(
    state: State<'_, AppState>,
    status_filter: Option<String>,
) -> Result<Vec<AgentProposal>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_agent_proposals(status_filter.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn approve_agent_proposal(
    state: State<'_, AppState>,
    proposal_id: String,
) -> Result<AgentProposal, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .approve_agent_proposal(&proposal_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reject_agent_proposal(
    state: State<'_, AppState>,
    proposal_id: String,
    reason: Option<String>,
) -> Result<AgentProposal, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .reject_agent_proposal(&proposal_id, reason.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn categorize_bank_feed_with_agent(
    state: State<'_, AppState>,
    max_items: usize,
) -> Result<Vec<AgentProposal>, String> {
    let prepared = {
        let storage = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        storage
            .prepare_bank_feed_categorization(max_items)
            .map_err(|e| e.to_string())?
    };
    let remote_result = match prepared.remote_call.clone() {
        Some(call) => {
            let res = tauri::async_runtime::spawn_blocking(move || {
                execute_prepared_llm_call(&call).map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| format!("Task join error: {e}"))?;
            Some(res)
        }
        None => None,
    };
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .finalize_bank_feed_categorization(prepared, remote_result)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn extract_receipt_with_vision_llm(
    state: State<'_, AppState>,
    file_name: String,
    mime_type: String,
    base64_data: String,
) -> Result<AgentProposal, String> {
    let prepared = {
        let storage = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        storage
            .prepare_receipt_vision_extraction(&file_name, &mime_type, &base64_data)
            .map_err(|e| e.to_string())?
    };
    let remote_result = match prepared.remote_call.clone() {
        Some(call) => {
            let res = tauri::async_runtime::spawn_blocking(move || {
                execute_prepared_llm_call(&call).map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| format!("Task join error: {e}"))?;
            Some(res)
        }
        None => None,
    };
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .finalize_receipt_vision_extraction(prepared, remote_result)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn run_month_end_anomaly_audit(
    state: State<'_, AppState>,
    as_of_date: String,
) -> Result<MonthEndAuditReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .run_month_end_anomaly_audit(&as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_agent_prompts(state: State<'_, AppState>) -> Result<Vec<AgentCustomPrompt>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_agent_prompts().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_agent_prompt(
    state: State<'_, AppState>,
    input: SaveAgentPromptInput,
) -> Result<AgentCustomPrompt, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.save_agent_prompt(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_agent_prompt(state: State<'_, AppState>, prompt_id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_agent_prompt(&prompt_id)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Payroll, Tax, ACH, W-9/1099 & Loans Commands (14)
// ============================================================================

#[tauri::command]
fn calculate_payroll_withholding(input: PayrollCalcInput) -> PayrollTaxBreakdown {
    ledger_storage::calculate_payroll_withholding(&input)
}

#[tauri::command]
fn run_full_payroll_v2(
    state: State<'_, AppState>,
    input: RunFullPayrollInput,
) -> Result<PayrollTaxRunRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .run_full_payroll_v2(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_payroll_tax_runs(
    state: State<'_, AppState>,
    year: Option<i32>,
) -> Result<Vec<PayrollTaxRunRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_payroll_tax_runs(year).map_err(|e| e.to_string())
}

#[tauri::command]
fn generate_form_941_summary(
    state: State<'_, AppState>,
    year: i32,
    quarter: u8,
) -> Result<Form941Summary, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .generate_form_941_summary(year, quarter)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn generate_form_940_summary(
    state: State<'_, AppState>,
    year: i32,
) -> Result<Form940Summary, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .generate_form_940_summary(year)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn generate_w2_w3_summaries(
    state: State<'_, AppState>,
    year: i32,
) -> Result<W2W3SummaryReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .generate_w2_w3_summaries(year)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_nacha_ach_file(
    state: State<'_, AppState>,
    input: NachaBatchInput,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_nacha_ach_file(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_vendor_w9(
    state: State<'_, AppState>,
    input: VendorW9Input,
) -> Result<VendorW9Record, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.upsert_vendor_w9(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_vendor_w9s(state: State<'_, AppState>) -> Result<Vec<VendorW9Record>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_vendor_w9s().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_1099_compliance_report(
    state: State<'_, AppState>,
    year: i32,
) -> Result<Compliance1099Report, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_1099_compliance_report(year)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_loan(
    state: State<'_, AppState>,
    input: NewLoanInput,
) -> Result<LoanRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.create_loan(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_loans(state: State<'_, AppState>) -> Result<Vec<LoanRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_loans().map_err(|e| e.to_string())
}

#[tauri::command]
fn generate_amortization_schedule(
    state: State<'_, AppState>,
    loan_id: String,
) -> Result<Vec<AmortizationRow>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .generate_amortization_schedule(&loan_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn record_loan_payment(
    state: State<'_, AppState>,
    input: RecordLoanPaymentInput,
) -> Result<LoanPaymentRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .record_loan_payment(input)
        .map_err(|e| e.to_string())
}

// ============================================================================
// QuickZoom, Comparative Reports, Centers, Batch Enter & CDR Commands (14)
// ============================================================================

#[tauri::command]
fn get_account_drilldown_transactions(
    state: State<'_, AppState>,
    account_id: String,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<QuickZoomDrilldownReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_account_drilldown_transactions(
            &account_id,
            date_from.as_deref(),
            date_to.as_deref(),
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_comparative_financial_report(
    state: State<'_, AppState>,
    report_type: String,
    current_from: String,
    current_to: String,
    prior_from: String,
    prior_to: String,
) -> Result<ComparativeFinancialReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_comparative_financial_report(
            &report_type,
            &current_from,
            &current_to,
            &prior_from,
            &prior_to,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_custom_report_templates(
    state: State<'_, AppState>,
) -> Result<Vec<CustomReportTemplate>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_custom_report_templates()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_custom_report_template(
    state: State<'_, AppState>,
    input: SaveCustomReportTemplateInput,
) -> Result<CustomReportTemplate, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_custom_report_template(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_custom_report_template(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_custom_report_template(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_entity_center_dossier(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
) -> Result<EntityCenterDossier, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_entity_center_dossier(&entity_type, &entity_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn add_entity_crm_note(
    state: State<'_, AppState>,
    input: NewEntityCrmNoteInput,
) -> Result<EntityCrmNote, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .add_entity_crm_note(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_entity_todo(
    state: State<'_, AppState>,
    note_id: String,
    completed: bool,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .toggle_entity_todo(&note_id, completed)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_entity_crm_note(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_entity_crm_note(&note_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn batch_enter_transactions(
    state: State<'_, AppState>,
    input: BatchEnterInput,
) -> Result<BatchEnterResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .batch_enter_transactions(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn run_client_data_review(
    state: State<'_, AppState>,
    as_of_date: String,
) -> Result<ClientDataReviewReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .run_client_data_review(&as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn bulk_write_off_small_invoices(
    state: State<'_, AppState>,
    max_balance_cents: i64,
    write_off_date: String,
    bad_debt_account_id: String,
) -> Result<BulkCleanupResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .bulk_write_off_small_invoices(max_balance_cents, &write_off_date, &bad_debt_account_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_undeposited_funds_batch(
    state: State<'_, AppState>,
    deposit_account_id: String,
    deposit_date: String,
) -> Result<BulkCleanupResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .clear_undeposited_funds_batch(&deposit_account_id, &deposit_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_voided_deleted_transactions_report(
    state: State<'_, AppState>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> Result<Vec<VoidedDeletedRow>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_voided_deleted_transactions_report(date_from.as_deref(), date_to.as_deref())
        .map_err(|e| e.to_string())
}

// ============================================================================
// Advanced Inventory & RBAC Commands (10)
// ============================================================================

#[tauri::command]
fn list_warehouses(state: State<'_, AppState>) -> Result<Vec<WarehouseRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_warehouses().map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_warehouse(
    state: State<'_, AppState>,
    input: UpsertWarehouseInput,
) -> Result<WarehouseRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.upsert_warehouse(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_warehouse_item_stock(
    state: State<'_, AppState>,
    input: SetWarehouseStockInput,
) -> Result<WarehouseStockRow, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .set_warehouse_item_stock(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_warehouse_stock_matrix(
    state: State<'_, AppState>,
    costing_method: Option<String>,
) -> Result<WarehouseStockMatrix, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_warehouse_stock_matrix(costing_method.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn transfer_inventory_between_warehouses(
    state: State<'_, AppState>,
    input: WarehouseTransferInput,
) -> Result<WarehouseTransferRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .transfer_inventory_between_warehouses(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn apply_landed_cost(
    state: State<'_, AppState>,
    input: LandedCostInput,
) -> Result<LandedCostRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.apply_landed_cost(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn generate_reorder_purchase_orders(
    state: State<'_, AppState>,
    vendor_id: String,
    po_date: String,
) -> Result<ReorderPoGenerationResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .generate_reorder_purchase_orders(&vendor_id, &po_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_role_permissions(
    state: State<'_, AppState>,
) -> Result<Vec<RoleModulePermission>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_role_permissions().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_role_permission(
    state: State<'_, AppState>,
    input: SaveRolePermissionInput,
) -> Result<RoleModulePermission, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_role_permission(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn check_role_permission(
    state: State<'_, AppState>,
    role: String,
    module: String,
    action: String,
) -> Result<bool, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .check_role_permission(&role, &module, &action)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Wave 3 — Pillar 1: LLM Provider Vault, Streaming Chat & Cancel (4)
// ============================================================================

#[derive(Debug, Clone, Serialize)]
struct LlmChatChunkEvent {
    pub request_id: String,
    pub delta: String,
    pub tool_step: Option<String>,
    pub done: bool,
    pub cancelled: bool,
}

struct ChatCancelGuard<'a> {
    map: &'a Mutex<HashMap<String, Arc<AtomicBool>>>,
    request_id: String,
}

impl Drop for ChatCancelGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.map.lock() {
            guard.remove(&self.request_id);
        }
    }
}

#[tauri::command]
fn list_llm_provider_vault(
    state: State<'_, AppState>,
) -> Result<Vec<LlmProviderVaultEntry>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_llm_provider_vault()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_llm_provider_vault_key(
    state: State<'_, AppState>,
    provider: String,
) -> Result<Vec<LlmProviderVaultEntry>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_llm_provider_vault_key(&provider)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel_agent_chat_stream(
    state: State<'_, AppState>,
    request_id: String,
) -> Result<bool, String> {
    let map = state
        .active_chat_cancels
        .lock()
        .map_err(|_| "Failed to lock active_chat_cancels mutex".to_string())?;
    if let Some(flag) = map.get(&request_id) {
        flag.store(true, Ordering::Relaxed);
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
async fn run_agent_chat_turn_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    input: AgentChatInput,
    request_id: String,
) -> Result<AgentChatResponse, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut map = state
            .active_chat_cancels
            .lock()
            .map_err(|_| "Failed to lock active_chat_cancels mutex".to_string())?;
        map.insert(request_id.clone(), cancel.clone());
    }
    let _guard = ChatCancelGuard {
        map: &state.active_chat_cancels,
        request_id: request_id.clone(),
    };

    let mut prepared = {
        let mut storage = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        storage
            .prepare_agent_chat_turn(input)
            .map_err(|e| e.to_string())?
    };

    let mut remote_result: Option<Result<String, String>> = None;
    let mut final_cancelled = false;

    for step in 0..=4usize {
        let Some(call) = prepared.remote_call.clone() else {
            remote_result = None;
            break;
        };

        let call_for_blocking = call.clone();
        let cancel_clone = cancel.clone();
        let app_clone = app.clone();
        let req_id_clone = request_id.clone();

        let stream_res = tauri::async_runtime::spawn_blocking(move || {
            execute_prepared_llm_call_streaming(&call_for_blocking, &cancel_clone, |delta| {
                let _ = app_clone.emit(
                    "llm-chat-chunk",
                    LlmChatChunkEvent {
                        request_id: req_id_clone.clone(),
                        delta: delta.to_string(),
                        tool_step: None,
                        done: false,
                        cancelled: false,
                    },
                );
            })
            .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("Task join error: {e}"))?;

        match stream_res {
            Ok((reply, was_cancelled)) => {
                final_cancelled = was_cancelled;
                if !was_cancelled && step < 4 {
                    if let Some((tool_name, args)) = extract_agent_tool_call(&reply) {
                        let _ = app.emit(
                            "llm-chat-chunk",
                            LlmChatChunkEvent {
                                request_id: request_id.clone(),
                                delta: String::new(),
                                tool_step: Some(tool_name.clone()),
                                done: false,
                                cancelled: false,
                            },
                        );
                        let tool_out = {
                            let storage = state
                                .storage
                                .lock()
                                .map_err(|_| "Failed to lock storage mutex".to_string())?;
                            storage
                                .execute_agent_readonly_tool(&tool_name, &args)
                                .unwrap_or_else(|e| serde_json::json!({ "error": e.to_string() }))
                        };
                        if !prepared.tools_used.iter().any(|t| t == &tool_name) {
                            prepared.tools_used.push(tool_name.clone());
                        }
                        prepared.remote_call = Some(build_followup_tool_call(
                            &call,
                            &reply,
                            &tool_name,
                            &tool_out,
                        ));
                        continue;
                    }
                }
                remote_result = Some(Ok(reply));
                break;
            }
            Err(e) => {
                remote_result = Some(Err(e));
                break;
            }
        }
    }

    let response = {
        let mut storage = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        storage
            .finalize_agent_chat_turn(prepared, remote_result)
            .map_err(|e| e.to_string())?
    };

    let _ = app.emit(
        "llm-chat-chunk",
        LlmChatChunkEvent {
            request_id,
            delta: String::new(),
            tool_step: None,
            done: true,
            cancelled: final_cancelled,
        },
    );

    Ok(response)
}

// ============================================================================
// Wave 3 — Pillar 2: Tax TXF by Form, CPA Close Binder & Sales Tax Nexus (8)
// ============================================================================

#[tauri::command]
fn export_tax_txf_by_form(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
    tax_form: String,
) -> Result<String, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_tax_txf_by_form(&start_date, &end_date, &tax_form)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_cpa_close_binder_zip(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<CpaCloseBinderResult, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .export_cpa_close_binder_zip(&start_date, &end_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_sales_tax_jurisdictions(
    state: State<'_, AppState>,
) -> Result<Vec<SalesTaxJurisdiction>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_sales_tax_jurisdictions()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_sales_tax_jurisdiction(
    state: State<'_, AppState>,
    input: UpsertSalesTaxJurisdictionInput,
) -> Result<SalesTaxJurisdiction, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_sales_tax_jurisdiction(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_sales_tax_jurisdiction(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_sales_tax_jurisdiction(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_sales_tax_nexus_report(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<SalesTaxNexusReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_sales_tax_nexus_report(&start_date, &end_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_sales_tax_nexus_state(
    state: State<'_, AppState>,
    input: UpsertSalesTaxNexusStateInput,
) -> Result<SalesTaxNexusStateRow, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_sales_tax_nexus_state(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_sales_tax_filing_worksheet(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<SalesTaxFilingWorksheet, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_sales_tax_filing_worksheet(&start_date, &end_date)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Wave 3 — Pillar 3: Branding, Pay-Now Links & Billing Automation (14)
// ============================================================================

#[tauri::command]
fn get_invoice_brand_template(
    state: State<'_, AppState>,
    form_type: String,
) -> Result<InvoiceBrandTemplate, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_invoice_brand_template(&form_type)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_invoice_brand_templates(
    state: State<'_, AppState>,
) -> Result<Vec<InvoiceBrandTemplate>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_invoice_brand_templates()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_invoice_brand_template(
    state: State<'_, AppState>,
    input: InvoiceBrandTemplate,
) -> Result<InvoiceBrandTemplate, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_invoice_brand_template(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_payment_link_settings(
    state: State<'_, AppState>,
) -> Result<PaymentLinkSettings, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_payment_link_settings()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_payment_link_settings(
    state: State<'_, AppState>,
    input: PaymentLinkSettings,
) -> Result<PaymentLinkSettings, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_payment_link_settings(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn build_invoice_pay_link(
    state: State<'_, AppState>,
    invoice_number: String,
    amount_cents: i64,
    customer_name: String,
    customer_email: Option<String>,
) -> Result<ResolvedInvoicePayLink, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .build_invoice_pay_link(
            &invoice_number,
            amount_cents,
            &customer_name,
            customer_email.as_deref(),
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_recurring_billing_schedules(
    state: State<'_, AppState>,
) -> Result<Vec<RecurringBillingSchedule>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_recurring_billing_schedules()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_recurring_billing_schedule(
    state: State<'_, AppState>,
    input: UpsertRecurringBillingScheduleInput,
) -> Result<RecurringBillingSchedule, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_recurring_billing_schedule(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_recurring_billing_schedule(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_recurring_billing_schedule(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_automation_runner_settings(
    state: State<'_, AppState>,
) -> Result<AutomationRunnerSettings, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_automation_runner_settings()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_automation_runner_settings(
    state: State<'_, AppState>,
    input: AutomationRunnerSettings,
) -> Result<AutomationRunnerSettings, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_automation_runner_settings(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn run_recurring_billing_batch(
    state: State<'_, AppState>,
    as_of_date: String,
    dry_run: bool,
) -> Result<AutomationBatchRunResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .run_recurring_billing_batch(&as_of_date, dry_run)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn run_overdue_reminders_batch(
    state: State<'_, AppState>,
    as_of_date: String,
    dry_run: bool,
) -> Result<AutomationBatchRunResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .run_overdue_reminders_batch(&as_of_date, dry_run)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_automation_run_history(
    state: State<'_, AppState>,
    limit: usize,
) -> Result<Vec<AutomationRunHistoryEntry>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_automation_run_history(limit)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Wave 3 — Pillar 4: Security Vault, Off-Site Backups & RBAC Auth (19)
// ============================================================================

#[tauri::command]
fn get_security_vault_status(
    state: State<'_, AppState>,
) -> Result<SecurityVaultStatus, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_security_vault_status()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn configure_master_passphrase(
    state: State<'_, AppState>,
    passphrase: String,
    idle_timeout_minutes: i64,
    encrypt_secrets_at_rest: bool,
) -> Result<SecurityVaultStatus, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .configure_master_passphrase(&passphrase, idle_timeout_minutes, encrypt_secrets_at_rest)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn unlock_security_vault(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<bool, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .unlock_security_vault(&passphrase)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn lock_security_vault(state: State<'_, AppState>) -> Result<SecurityVaultStatus, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.lock_security_vault().map_err(|e| e.to_string())
}

#[tauri::command]
fn disable_master_passphrase(
    state: State<'_, AppState>,
    current_passphrase: String,
) -> Result<SecurityVaultStatus, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .disable_master_passphrase(&current_passphrase)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn store_vault_secret(
    state: State<'_, AppState>,
    secret_key: String,
    plaintext: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .store_vault_secret(&secret_key, &plaintext)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn read_vault_secret(
    state: State<'_, AppState>,
    secret_key: String,
) -> Result<Option<String>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .read_vault_secret(&secret_key)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_offsite_backup_targets(
    state: State<'_, AppState>,
) -> Result<Vec<OffsiteBackupTargetSummary>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_offsite_backup_targets()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_offsite_backup_target(
    state: State<'_, AppState>,
    input: UpsertOffsiteBackupTargetInput,
) -> Result<OffsiteBackupTargetSummary, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_offsite_backup_target(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_offsite_backup_target(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_offsite_backup_target(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_offsite_backup_runs(
    state: State<'_, AppState>,
    limit: usize,
) -> Result<Vec<OffsiteBackupRunRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_offsite_backup_runs(limit)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn run_offsite_encrypted_backup(
    state: State<'_, AppState>,
    target_id: String,
) -> Result<OffsiteBackupRunRecord, String> {
    let prepared = {
        let storage = state
            .storage
            .lock()
            .map_err(|_| "Failed to lock storage mutex".to_string())?;
        storage
            .prepare_offsite_encrypted_backup(&target_id)
            .map_err(|e| e.to_string())?
    };
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        execute_prepared_offsite_backup(prepared)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?;
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .finalize_offsite_encrypted_backup(outcome)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn restore_from_offsite_backup_file(
    state: State<'_, AppState>,
    file_path: String,
    passphrase: String,
) -> Result<LedgerArchiveImportResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .restore_from_offsite_backup_file(&file_path, &passphrase)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_app_user_password(
    state: State<'_, AppState>,
    user_id: String,
    password: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .set_app_user_password(&user_id, &password)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn sign_in_app_user(
    state: State<'_, AppState>,
    username: String,
    password: String,
) -> Result<ActiveUserSession, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .sign_in_app_user(&username, &password)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn sign_out_app_user(state: State<'_, AppState>) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.sign_out_app_user().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_active_app_user(
    state: State<'_, AppState>,
) -> Result<Option<ActiveUserSession>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.get_active_app_user().map_err(|e| e.to_string())
}

#[tauri::command]
fn check_active_user_permission(
    state: State<'_, AppState>,
    module: String,
    action: String,
) -> Result<bool, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .check_active_user_permission(&module, &action)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_audit_log_with_actors(
    state: State<'_, AppState>,
    limit: usize,
) -> Result<Vec<AttributedAuditLogEntry>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_audit_log_with_actors(limit)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Wave 3 — Pillar 5: Global Search, Receipt Match, Envelopes, Subs & FIRE (10)
// ============================================================================

#[tauri::command]
fn global_palette_search(
    state: State<'_, AppState>,
    query: String,
    limit: usize,
) -> Result<Vec<PaletteSearchResult>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .global_palette_search(&query, limit)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn find_receipt_bank_feed_matches(
    state: State<'_, AppState>,
    date_tolerance_days: i64,
    amount_tolerance_cents: i64,
) -> Result<Vec<ReceiptBankFeedMatch>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .find_receipt_bank_feed_matches(date_tolerance_days, amount_tolerance_cents)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn confirm_receipt_bank_match(
    state: State<'_, AppState>,
    attachment_id: String,
    bank_feed_item_id: String,
) -> Result<ReceiptMatchConfirmResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .confirm_receipt_bank_match(&attachment_id, &bank_feed_item_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_envelope_budget_month(
    state: State<'_, AppState>,
    month_ym: String,
) -> Result<EnvelopeBudgetMonthReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_envelope_budget_month(&month_ym)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_budget_envelope(
    state: State<'_, AppState>,
    input: UpsertBudgetEnvelopeInput,
) -> Result<BudgetEnvelopeSummary, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_budget_envelope(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_budget_envelope(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_budget_envelope(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn assign_envelope_funds(
    state: State<'_, AppState>,
    envelope_id: String,
    month_ym: String,
    assigned_cents: i64,
) -> Result<EnvelopeBudgetMonthReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .assign_envelope_funds(&envelope_id, &month_ym, assigned_cents)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn move_envelope_funds(
    state: State<'_, AppState>,
    from_envelope_id: String,
    to_envelope_id: String,
    month_ym: String,
    amount_cents: i64,
) -> Result<EnvelopeBudgetMonthReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .move_envelope_funds(&from_envelope_id, &to_envelope_id, &month_ym, amount_cents)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn detect_recurring_subscriptions(
    state: State<'_, AppState>,
    lookback_days: i64,
) -> Result<SubscriptionAuditReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .detect_recurring_subscriptions(lookback_days)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn simulate_fire_projection(input: FireSimulationInput) -> Result<FireSimulationResult, String> {
    ledger_storage::simulate_fire_projection(input).map_err(|e| e.to_string())
}

// ============================================================================
// Wave 4 — Area 1: Accounting Workflows (11)
// ============================================================================

#[tauri::command]
fn record_credit_card_txn(
    state: State<'_, AppState>,
    input: NewCreditCardTxnInput,
) -> Result<CreditCardTxnRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .record_credit_card_txn(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_credit_card_txns(
    state: State<'_, AppState>,
    card_account_id: Option<String>,
    limit: usize,
) -> Result<Vec<CreditCardTxnRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_credit_card_txns(card_account_id.as_deref(), limit)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reconcile_credit_card_and_pay(
    state: State<'_, AppState>,
    input: ReconcileCreditCardPayInput,
) -> Result<ReconcileCreditCardResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .reconcile_credit_card_and_pay(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn record_bounced_check_nsf(
    state: State<'_, AppState>,
    input: RecordBouncedCheckNsfInput,
) -> Result<BouncedCheckNsfRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .record_bounced_check_nsf(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_bounced_checks(
    state: State<'_, AppState>,
    limit: usize,
) -> Result<Vec<BouncedCheckNsfRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_bounced_checks(limit).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_amortization_schedule(
    state: State<'_, AppState>,
    input: CreateAmortizationScheduleInput,
) -> Result<AmortizationScheduleRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_amortization_schedule(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_amortization_schedules(
    state: State<'_, AppState>,
) -> Result<Vec<AmortizationScheduleRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_amortization_schedules()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn preview_amortization_schedule(
    state: State<'_, AppState>,
    schedule_id: String,
) -> Result<Vec<AmortizationPeriodPreview>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .preview_amortization_schedule(&schedule_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn post_due_amortization_and_depreciation(
    state: State<'_, AppState>,
    as_of_date: String,
    include_fixed_assets: bool,
    dry_run: bool,
) -> Result<AmortizationBatchPostResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .post_due_amortization_and_depreciation(&as_of_date, include_fixed_assets, dry_run)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn run_batch_invoicing(
    state: State<'_, AppState>,
    input: BatchInvoicingInput,
) -> Result<BatchInvoicingResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .run_batch_invoicing(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn generate_consolidated_financials(
    state: State<'_, AppState>,
    input: ConsolidatedReportInput,
) -> Result<ConsolidatedFinancialReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .generate_consolidated_financials(input)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Wave 4 — Area 2: Job Costing, Contractors & Retainers (15)
// ============================================================================

#[tauri::command]
fn record_customer_retainer(
    state: State<'_, AppState>,
    input: NewCustomerRetainerInput,
) -> Result<CustomerRetainerRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .record_customer_retainer(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn apply_retainer_drawdown(
    state: State<'_, AppState>,
    input: RetainerDrawdownInput,
) -> Result<RetainerDrawdownRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .apply_retainer_drawdown(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_customer_retainers(
    state: State<'_, AppState>,
    customer_id: Option<String>,
) -> Result<Vec<CustomerRetainerRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_customer_retainers(customer_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_retainer_activity_statement(
    state: State<'_, AppState>,
    retainer_id: String,
) -> Result<RetainerActivityStatement, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_retainer_activity_statement(&retainer_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_job_cost_budget(
    state: State<'_, AppState>,
    input: UpsertJobCostBudgetInput,
) -> Result<JobCostBudgetRow, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_job_cost_budget(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_job_change_order(
    state: State<'_, AppState>,
    input: NewJobChangeOrderInput,
) -> Result<JobChangeOrderRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_job_change_order(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_job_change_orders(
    state: State<'_, AppState>,
    customer_job_id: Option<String>,
) -> Result<Vec<JobChangeOrderRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_job_change_orders(customer_job_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_job_estimates_vs_actuals_wip(
    state: State<'_, AppState>,
    customer_job_id: String,
    as_of_date: String,
) -> Result<JobWipReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_job_estimates_vs_actuals_wip(&customer_job_id, &as_of_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn record_billable_expense(
    state: State<'_, AppState>,
    input: NewBillableExpenseInput,
) -> Result<BillableExpenseItem, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .record_billable_expense(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_billable_expenses(
    state: State<'_, AppState>,
    customer_job_id: Option<String>,
    only_unbilled: bool,
) -> Result<Vec<BillableExpenseItem>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_billable_expenses(customer_job_id.as_deref(), only_unbilled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn invoice_billable_expenses(
    state: State<'_, AppState>,
    input: InvoiceBillableExpensesInput,
) -> Result<Invoice, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .invoice_billable_expenses(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_vendor_compliance_cert(
    state: State<'_, AppState>,
    input: UpsertVendorCertInput,
) -> Result<VendorComplianceCert, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_vendor_compliance_cert(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_vendor_compliance_cert(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_vendor_compliance_cert(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_vendor_compliance_certs(
    state: State<'_, AppState>,
    as_of_date: String,
    expiring_within_days: i64,
) -> Result<Vec<VendorComplianceCert>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_vendor_compliance_certs(&as_of_date, expiring_within_days)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn check_vendor_coi_warnings(
    state: State<'_, AppState>,
    vendor_id: String,
    as_of_date: String,
) -> Result<Vec<String>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .check_vendor_coi_warnings(&vendor_id, &as_of_date)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Wave 4 — Area 3: Inventory & Fulfillment (15)
// ============================================================================

#[tauri::command]
fn create_inventory_cycle_count(
    state: State<'_, AppState>,
    warehouse_id: Option<String>,
    count_date: String,
    notes: String,
) -> Result<InventoryCycleCountDetail, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_inventory_cycle_count(warehouse_id.as_deref(), &count_date, &notes)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_inventory_cycle_counts(
    state: State<'_, AppState>,
) -> Result<Vec<InventoryCycleCountSummary>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_inventory_cycle_counts()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_inventory_cycle_count(
    state: State<'_, AppState>,
    count_id: String,
) -> Result<InventoryCycleCountDetail, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_inventory_cycle_count(&count_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn update_cycle_count_lines(
    state: State<'_, AppState>,
    count_id: String,
    lines: Vec<UpdateCycleCountLineInput>,
) -> Result<InventoryCycleCountDetail, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .update_cycle_count_lines(&count_id, lines)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn post_inventory_cycle_count_adjustment(
    state: State<'_, AppState>,
    count_id: String,
    shrinkage_account_id: String,
) -> Result<InventoryCycleCountDetail, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .post_inventory_cycle_count_adjustment(&count_id, &shrinkage_account_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_item_barcode(
    state: State<'_, AppState>,
    item_id: String,
    barcode_value: String,
    barcode_format: String,
) -> Result<ItemBarcodeRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .set_item_barcode(&item_id, &barcode_value, &barcode_format)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn lookup_item_by_barcode(
    state: State<'_, AppState>,
    barcode_value: String,
) -> Result<Option<ItemBarcodeRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .lookup_item_by_barcode(&barcode_value)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_item_barcodes(state: State<'_, AppState>) -> Result<Vec<ItemBarcodeRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_item_barcodes().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_drop_ship_po_from_sales_order(
    state: State<'_, AppState>,
    input: CreateDropShipPoInput,
) -> Result<DropShipOrderRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .create_drop_ship_po_from_sales_order(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_drop_ship_orders(
    state: State<'_, AppState>,
) -> Result<Vec<DropShipOrderRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.list_drop_ship_orders().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_backorder_report(state: State<'_, AppState>) -> Result<BackorderReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage.get_backorder_report().map_err(|e| e.to_string())
}

#[tauri::command]
fn register_serial_numbers(
    state: State<'_, AppState>,
    input: RegisterSerialNumbersInput,
) -> Result<Vec<InventorySerialRecord>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .register_serial_numbers(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn assign_serial_to_sale(
    state: State<'_, AppState>,
    serial_id: String,
    customer_id: String,
    invoice_id: Option<String>,
    sold_date: String,
) -> Result<InventorySerialRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .assign_serial_to_sale(&serial_id, &customer_id, invoice_id.as_deref(), &sold_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_serial_numbers(
    state: State<'_, AppState>,
    item_id: Option<String>,
    status_filter: Option<String>,
) -> Result<Vec<InventorySerialRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_serial_numbers(item_id.as_deref(), status_filter.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn run_lot_serial_recall_trace(
    state: State<'_, AppState>,
    query: String,
) -> Result<RecallTraceReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .run_lot_serial_recall_trace(&query)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Wave 4 — Area 4: Payroll & Time Tracking (15)
// ============================================================================

#[tauri::command]
fn get_employee_pay_stub(
    state: State<'_, AppState>,
    payroll_run_id: String,
) -> Result<EmployeePayStub, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_employee_pay_stub(&payroll_run_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_employee_pay_stubs(
    state: State<'_, AppState>,
    employee_id: Option<String>,
    year: i32,
) -> Result<Vec<EmployeePayStub>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_employee_pay_stubs(employee_id.as_deref(), year)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_weekly_timesheet(
    state: State<'_, AppState>,
    employee_id: String,
    week_start_date: String,
) -> Result<WeeklyTimesheetReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_weekly_timesheet(&employee_id, &week_start_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_weekly_timesheet_rows(
    state: State<'_, AppState>,
    employee_id: String,
    week_start_date: String,
    rows: Vec<WeeklyTimesheetRowInput>,
) -> Result<WeeklyTimesheetReport, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .save_weekly_timesheet_rows(&employee_id, &week_start_date, rows)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn approve_and_sync_weekly_timesheet(
    state: State<'_, AppState>,
    employee_id: String,
    week_start_date: String,
) -> Result<WeeklyTimesheetSyncResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .approve_and_sync_weekly_timesheet(&employee_id, &week_start_date)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_employee_benefits(
    state: State<'_, AppState>,
    employee_id: Option<String>,
) -> Result<Vec<EmployeeBenefitDeduction>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_employee_benefits(employee_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_employee_benefit(
    state: State<'_, AppState>,
    input: UpsertEmployeeBenefitInput,
) -> Result<EmployeeBenefitDeduction, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_employee_benefit(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_employee_benefit(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_employee_benefit(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn calculate_payroll_benefits_and_state_tax(
    state: State<'_, AppState>,
    employee_id: String,
    gross_cents: i64,
    state_code: String,
) -> Result<BenefitsAndStateTaxResult, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .calculate_payroll_benefits_and_state_tax(&employee_id, gross_cents, &state_code)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_state_payroll_tax_rates(
    state: State<'_, AppState>,
) -> Result<Vec<StatePayrollTaxRate>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_state_payroll_tax_rates()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_state_payroll_tax_rate(
    state: State<'_, AppState>,
    input: UpsertStatePayrollTaxRateInput,
) -> Result<StatePayrollTaxRate, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_state_payroll_tax_rate(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_workers_comp_classes(
    state: State<'_, AppState>,
) -> Result<Vec<WorkersCompClass>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_workers_comp_classes()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_workers_comp_class(
    state: State<'_, AppState>,
    input: UpsertWorkersCompClassInput,
) -> Result<WorkersCompClass, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_workers_comp_class(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn assign_employee_workers_comp(
    state: State<'_, AppState>,
    employee_id: String,
    class_code: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .assign_employee_workers_comp(&employee_id, &class_code)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_workers_comp_report(
    state: State<'_, AppState>,
    start_date: String,
    end_date: String,
) -> Result<WorkersCompReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_workers_comp_report(&start_date, &end_date)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Wave 4 — Area 5: Enterprise Controls & List Hygiene (14)
// ============================================================================

#[tauri::command]
fn preview_merge_records(
    state: State<'_, AppState>,
    entity_type: String,
    source_id: String,
    target_id: String,
) -> Result<MergeRecordsPreview, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .preview_merge_records(&entity_type, &source_id, &target_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn execute_merge_records(
    state: State<'_, AppState>,
    entity_type: String,
    source_id: String,
    target_id: String,
) -> Result<MergeRecordsResult, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .execute_merge_records(&entity_type, &source_id, &target_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_spend_approval_rules(
    state: State<'_, AppState>,
) -> Result<Vec<SpendApprovalRule>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_spend_approval_rules()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_spend_approval_rule(
    state: State<'_, AppState>,
    input: UpsertSpendApprovalRuleInput,
) -> Result<SpendApprovalRule, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_spend_approval_rule(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_spend_approval_rule(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_spend_approval_rule(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn submit_for_spend_approval(
    state: State<'_, AppState>,
    input: SubmitSpendApprovalInput,
) -> Result<SpendApprovalRequestRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .submit_for_spend_approval(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_spend_approval_requests(
    state: State<'_, AppState>,
    status_filter: Option<String>,
) -> Result<Vec<SpendApprovalRequestRecord>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_spend_approval_requests(status_filter.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn decide_spend_approval(
    state: State<'_, AppState>,
    request_id: String,
    approve: bool,
    decision_note: Option<String>,
) -> Result<SpendApprovalRequestRecord, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .decide_spend_approval(&request_id, approve, decision_note.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_custom_field_definitions(
    state: State<'_, AppState>,
    applies_to: Option<String>,
) -> Result<Vec<CustomFieldDefinition>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .list_custom_field_definitions(applies_to.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_custom_field_definition(
    state: State<'_, AppState>,
    input: UpsertCustomFieldDefinitionInput,
) -> Result<CustomFieldDefinition, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .upsert_custom_field_definition(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_custom_field_definition(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .delete_custom_field_definition(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_entity_custom_field_values(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
) -> Result<Vec<CustomFieldValueEntry>, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .get_entity_custom_field_values(&entity_type, &entity_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_entity_custom_field_values(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
    values: Vec<SetCustomFieldValueInput>,
) -> Result<Vec<CustomFieldValueEntry>, String> {
    let mut storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .set_entity_custom_field_values(&entity_type, &entity_id, values)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn query_custom_field_report(
    state: State<'_, AppState>,
    definition_id: String,
) -> Result<CustomFieldSummaryReport, String> {
    let storage = state
        .storage
        .lock()
        .map_err(|_| "Failed to lock storage mutex".to_string())?;
    storage
        .query_custom_field_report(&definition_id)
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let preferences_dir = resolve_ledger_preferences_dir();
    let _ = std::fs::create_dir_all(&preferences_dir);
    install_panic_hook(preferences_dir.clone());

    let startup_cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "<unknown>".to_string());
    append_app_log(
        &preferences_dir,
        "INFO",
        &format!(
            "Starting Ledger v{} (pid={}, os={}, arch={}, cwd={}, prefs={})",
            env!("CARGO_PKG_VERSION"),
            std::process::id(),
            std::env::consts::OS,
            std::env::consts::ARCH,
            startup_cwd,
            preferences_dir.display()
        ),
    );

    discover_legacy_db_paths_once(&preferences_dir);
    let _ = std::env::set_current_dir(&preferences_dir);

    let mut prefs = read_storage_prefs(&preferences_dir);
    let default_companies_dir = preferences_dir.join("companies");
    let _ = std::fs::create_dir_all(&default_companies_dir);
    let mut companies_dir = prefs
        .companies_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| default_companies_dir.clone());
    if std::fs::create_dir_all(&companies_dir).is_err() {
        append_app_log(
            &preferences_dir,
            "WARN",
            &format!(
                "Could not create configured companies directory {}; falling back to {}",
                companies_dir.display(),
                default_companies_dir.display()
            ),
        );
        companies_dir = default_companies_dir.clone();
        let _ = std::fs::create_dir_all(&companies_dir);
    }

    let requested_db_path = std::env::var("LEDGER_DB_PATH")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            prefs
                .last_active_db_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .filter(|p| p.is_file())
        })
        .unwrap_or_else(|| companies_dir.join("company.ledger.db"));

    let fallback_db_path = default_companies_dir.join("company.ledger.db");
    let (db_path, mut storage) = match LedgerStorage::open(&requested_db_path) {
        Ok(s) => (requested_db_path, s),
        Err(first_err) => {
            append_app_log(
                &preferences_dir,
                "WARN",
                &format!(
                    "Failed opening {}: {}; falling back to {}",
                    requested_db_path.display(),
                    first_err,
                    fallback_db_path.display()
                ),
            );
            match LedgerStorage::open(&fallback_db_path) {
                Ok(s) => (fallback_db_path, s),
                Err(fallback_err) => {
                    let msg = format!(
                        "Failed opening Ledger database.\nRequested: {} ({})\nFallback: {} ({})",
                        requested_db_path.display(),
                        first_err,
                        fallback_db_path.display(),
                        fallback_err
                    );
                    append_app_log(&preferences_dir, "ERROR", &msg);
                    let log_path = resolve_log_file_path(&preferences_dir);
                    show_fatal_startup_dialog(
                        "Ledger Database Error",
                        &format!("{msg}\n\nDiagnostics log:\n{}", log_path.display()),
                    );
                    std::process::exit(1);
                }
            }
        }
    };

    append_app_log(
        &preferences_dir,
        "INFO",
        &format!("Opened database at {}", db_path.display()),
    );

    let _ = ensure_default_company(&mut storage);
    ensure_secondary_sample_company(&companies_dir);
    save_registry_path(&preferences_dir, &db_path);
    prefs.last_active_db_path = Some(db_path.display().to_string());
    let _ = save_storage_prefs(&preferences_dir, &prefs);

    let prefs_for_error = preferences_dir.clone();
    let app_result = tauri::Builder::default()
        .manage(AppState {
            storage: Mutex::new(storage),
            db_path: Mutex::new(db_path),
            preferences_dir,
            companies_dir: Mutex::new(companies_dir),
            active_chat_cancels: Mutex::new(HashMap::new()),
        })
        .invoke_handler(tauri::generate_handler![
            get_company_status,
            list_company_files,
            switch_company_file,
            create_new_company_file,
            delete_company_file,
            get_storage_preferences,
            move_company_file,
            set_default_companies_dir,
            pick_directory,
            open_path_in_file_manager,
            init_company,
            seed_sample_transactions,
            update_closing_date,
            list_accounts,
            create_account,
            update_account,
            next_entry_number,
            list_journal_entries,
            get_journal_entry,
            create_journal_entry,
            post_draft_entry,
            void_journal_entry,
            reverse_journal_entry,
            get_account_register,
            get_trial_balance,
            get_general_ledger_report,
            get_profit_and_loss,
            get_balance_sheet,
            get_cash_flow_statement,
            list_customers,
            list_vendors,
            list_items,
            list_classes,
            create_customer,
            create_catalog_item,
            next_invoice_number,
            create_invoice,
            list_invoices,
            receive_customer_payment,
            list_customer_payments,
            create_bank_deposit,
            list_bank_deposits,
            get_ar_aging_report,
            create_vendor,
            next_bill_number,
            next_check_number,
            create_vendor_bill,
            list_vendor_bills,
            pay_vendor_bills,
            list_vendor_bill_payments,
            create_direct_disbursement,
            list_direct_disbursements,
            get_ap_aging_report,
            get_vendor_1099_report,
            list_bank_feed_rules,
            create_bank_feed_rule,
            delete_bank_feed_rule,
            import_bank_feed,
            list_bank_feed_items,
            accept_bank_feed_item,
            set_line_cleared_status,
            get_reconciliation_workspace,
            finish_reconciliation,
            list_reconciliations,
            create_funds_transfer,
            list_funds_transfers,
            get_inventory_valuation_report,
            list_inventory_adjustments,
            create_inventory_adjustment,
            list_memorized_transactions,
            create_memorized_transaction,
            delete_memorized_transaction,
            post_memorized_transaction,
            list_sales_tax_codes,
            create_sales_tax_code,
            get_sales_tax_liability_report,
            pay_sales_tax,
            list_time_entries,
            create_time_entry,
            convert_time_entries_to_invoice,
            preview_year_end_close,
            execute_year_end_close,
            list_estimates,
            create_estimate,
            convert_estimate_to_invoice,
            list_sales_receipts,
            create_sales_receipt,
            list_credit_memos,
            create_credit_memo,
            apply_credit_memo_to_invoice,
            list_purchase_orders,
            create_purchase_order,
            receive_purchase_order_into_bill,
            list_vendor_credits,
            create_vendor_credit,
            apply_vendor_credit_to_bill,
            get_profit_and_loss_by_class,
            get_job_profitability_report,
            global_find_transactions,
            list_employees,
            upsert_employee,
            run_employee_payroll,
            pay_payroll_liabilities,
            get_payroll_summary_report,
            list_budget_targets,
            upsert_budget_target,
            autofill_budget_from_actuals,
            get_budget_vs_actual_report,
            list_sales_orders,
            create_sales_order,
            fulfill_sales_order_to_invoice,
            get_item_bom,
            save_item_bom,
            list_assembly_builds,
            build_inventory_assembly,
            receive_purchase_order_partial,
            get_customer_statement,
            assess_finance_charges,
            convert_estimate_progress_to_invoice,
            list_price_levels,
            upsert_price_level,
            list_fixed_assets,
            upsert_fixed_asset,
            record_fixed_asset_depreciation,
            list_currency_rates,
            upsert_currency_rate,
            get_profit_and_loss_by_period,
            get_sales_breakdown_report,
            get_open_invoices_report,
            get_unpaid_bills_report,
            get_inventory_stock_status_report,
            get_unbilled_job_costs_report,
            get_transaction_list_report,
            get_audit_trail_report,
            list_memorized_reports,
            save_memorized_report,
            delete_memorized_report,
            list_item_receipts,
            create_item_receipt,
            convert_item_receipt_to_bill,
            list_customer_refunds,
            create_customer_refund,
            list_billable_costs_for_customer,
            process_due_memorized_transactions,
            list_check_print_queue,
            queue_check_for_print,
            mark_checks_printed,
            list_document_attachments,
            add_document_attachment,
            delete_document_attachment,
            get_form_template,
            save_form_template,
            batch_reclassify_journal_lines,
            list_uom_sets,
            create_uom_set,
            list_app_users,
            create_app_user,
            verify_database_integrity,
            list_mileage_logs,
            create_mileage_log,
            list_inventory_lots,
            create_inventory_lot,
            create_po_from_sales_order,
            set_closing_password,
            has_closing_password,
            verify_closing_password,
            void_entry_with_reversal_on_date,
            export_accountants_copy_json,
            import_accountant_adjustments_json,
            get_payroll_tax_forms_preview,
            get_fx_revaluation_preview,
            post_fx_revaluation,
            list_bank_sync_connections,
            connect_simplefin,
            connect_plaid,
            map_bank_sync_account,
            sync_bank_connection,
            delete_bank_sync_connection,
            list_dashboards,
            create_dashboard,
            delete_dashboard,
            upsert_dashboard_widget,
            delete_dashboard_widget,
            reorder_dashboard_widgets,
            run_readonly_widget_sql,
            get_dashboard_monthly_trend,
            get_cash_flow_forecast,
            list_financial_goals,
            upsert_financial_goal,
            delete_financial_goal,
            calculate_debt_payoff_plan,
            get_smart_alerts,
            list_all_tags,
            add_transaction_tag,
            remove_transaction_tag,
            list_entity_tags,
            search_transactions_by_tag,
            list_all_attachments,
            get_attachment_base64,
            set_app_lock_pin,
            has_app_lock_pin,
            verify_app_lock_pin,
            create_local_backup,
            list_local_backups,
            restore_local_backup,
            preview_qb_import,
            commit_qb_import,
            export_company_iif,
            export_company_qbb,
            validate_qb_export,
            export_qbo_migration_pack_zip,
            export_company_qbxml,
            export_account_to_qbo,
            export_company_ledger_db_snapshot,
            export_company_ledger_json,
            export_company_ledger_enc,
            preview_ledger_archive,
            import_ledger_archive,
            export_company_qbj,
            export_company_iif_scoped,
            export_company_qbxml_scoped,
            export_qbo_workbook_xlsx,
            export_qbo_migration_pack_zip_scoped,
            analyze_qb_import_duplicates,
            commit_qb_import_with_policy,
            inspect_csv_headers,
            preview_csv_with_mapping,
            get_qbo_api_config,
            save_qbo_api_config,
            build_qbo_authorize_url,
            refresh_qbo_oauth_token,
            pull_from_qbo_api,
            push_to_qbo_api,
            get_1099_filing_summary,
            export_1099_iris_csv,
            list_account_tax_mappings,
            upsert_account_tax_mapping,
            auto_map_tax_lines,
            get_tax_line_summary,
            export_txf,
            export_cpa_audit_bundle_zip,
            get_email_settings,
            save_email_settings,
            list_email_outbox_logs,
            record_email_dispatch,
            list_overdue_invoice_reminders,
            get_scanner_settings,
            save_scanner_settings,
            parse_receipt_content,
            create_split_transaction,
            get_bill_calendar,
            list_investment_holdings,
            upsert_investment_holding,
            delete_investment_holding,
            record_net_worth_snapshot,
            get_net_worth_history,
            get_backup_schedule_config,
            save_backup_schedule_config,
            run_scheduled_backup_now,
            check_for_app_updates,
            download_and_install_update,
            relaunch_app,
            exit_app_for_update,
            open_external_url,
            generate_sample_qb_file,
            list_audit_logs,
            get_os_theme,
            get_llm_provider_config,
            save_llm_provider_config,
            test_llm_provider_connection,
            list_llm_provider_models,
            execute_agent_readonly_tool,
            list_agent_sessions,
            get_agent_session_messages,
            run_agent_chat_turn,
            list_agent_proposals,
            approve_agent_proposal,
            reject_agent_proposal,
            categorize_bank_feed_with_agent,
            extract_receipt_with_vision_llm,
            run_month_end_anomaly_audit,
            list_agent_prompts,
            save_agent_prompt,
            delete_agent_prompt,
            calculate_payroll_withholding,
            run_full_payroll_v2,
            list_payroll_tax_runs,
            generate_form_941_summary,
            generate_form_940_summary,
            generate_w2_w3_summaries,
            export_nacha_ach_file,
            upsert_vendor_w9,
            list_vendor_w9s,
            get_1099_compliance_report,
            create_loan,
            list_loans,
            generate_amortization_schedule,
            record_loan_payment,
            get_account_drilldown_transactions,
            get_comparative_financial_report,
            list_custom_report_templates,
            save_custom_report_template,
            delete_custom_report_template,
            get_entity_center_dossier,
            add_entity_crm_note,
            toggle_entity_todo,
            delete_entity_crm_note,
            batch_enter_transactions,
            run_client_data_review,
            bulk_write_off_small_invoices,
            clear_undeposited_funds_batch,
            get_voided_deleted_transactions_report,
            list_warehouses,
            upsert_warehouse,
            set_warehouse_item_stock,
            get_warehouse_stock_matrix,
            transfer_inventory_between_warehouses,
            apply_landed_cost,
            generate_reorder_purchase_orders,
            list_role_permissions,
            save_role_permission,
            check_role_permission,
            list_llm_provider_vault,
            delete_llm_provider_vault_key,
            run_agent_chat_turn_stream,
            cancel_agent_chat_stream,
            export_tax_txf_by_form,
            export_cpa_close_binder_zip,
            list_sales_tax_jurisdictions,
            upsert_sales_tax_jurisdiction,
            delete_sales_tax_jurisdiction,
            get_sales_tax_nexus_report,
            upsert_sales_tax_nexus_state,
            get_sales_tax_filing_worksheet,
            get_invoice_brand_template,
            list_invoice_brand_templates,
            save_invoice_brand_template,
            get_payment_link_settings,
            save_payment_link_settings,
            build_invoice_pay_link,
            list_recurring_billing_schedules,
            upsert_recurring_billing_schedule,
            delete_recurring_billing_schedule,
            get_automation_runner_settings,
            save_automation_runner_settings,
            run_recurring_billing_batch,
            run_overdue_reminders_batch,
            list_automation_run_history,
            get_security_vault_status,
            configure_master_passphrase,
            unlock_security_vault,
            lock_security_vault,
            disable_master_passphrase,
            store_vault_secret,
            read_vault_secret,
            list_offsite_backup_targets,
            upsert_offsite_backup_target,
            delete_offsite_backup_target,
            list_offsite_backup_runs,
            run_offsite_encrypted_backup,
            restore_from_offsite_backup_file,
            set_app_user_password,
            sign_in_app_user,
            sign_out_app_user,
            get_active_app_user,
            check_active_user_permission,
            list_audit_log_with_actors,
            global_palette_search,
            find_receipt_bank_feed_matches,
            confirm_receipt_bank_match,
            get_envelope_budget_month,
            upsert_budget_envelope,
            delete_budget_envelope,
            assign_envelope_funds,
            move_envelope_funds,
            detect_recurring_subscriptions,
            simulate_fire_projection,
            record_credit_card_txn,
            list_credit_card_txns,
            reconcile_credit_card_and_pay,
            record_bounced_check_nsf,
            list_bounced_checks,
            create_amortization_schedule,
            list_amortization_schedules,
            preview_amortization_schedule,
            post_due_amortization_and_depreciation,
            run_batch_invoicing,
            generate_consolidated_financials,
            record_customer_retainer,
            apply_retainer_drawdown,
            list_customer_retainers,
            get_retainer_activity_statement,
            upsert_job_cost_budget,
            create_job_change_order,
            list_job_change_orders,
            get_job_estimates_vs_actuals_wip,
            record_billable_expense,
            list_billable_expenses,
            invoice_billable_expenses,
            upsert_vendor_compliance_cert,
            delete_vendor_compliance_cert,
            list_vendor_compliance_certs,
            check_vendor_coi_warnings,
            create_inventory_cycle_count,
            list_inventory_cycle_counts,
            get_inventory_cycle_count,
            update_cycle_count_lines,
            post_inventory_cycle_count_adjustment,
            set_item_barcode,
            lookup_item_by_barcode,
            list_item_barcodes,
            create_drop_ship_po_from_sales_order,
            list_drop_ship_orders,
            get_backorder_report,
            register_serial_numbers,
            assign_serial_to_sale,
            list_serial_numbers,
            run_lot_serial_recall_trace,
            get_employee_pay_stub,
            list_employee_pay_stubs,
            get_weekly_timesheet,
            save_weekly_timesheet_rows,
            approve_and_sync_weekly_timesheet,
            list_employee_benefits,
            upsert_employee_benefit,
            delete_employee_benefit,
            calculate_payroll_benefits_and_state_tax,
            list_state_payroll_tax_rates,
            upsert_state_payroll_tax_rate,
            list_workers_comp_classes,
            upsert_workers_comp_class,
            assign_employee_workers_comp,
            get_workers_comp_report,
            preview_merge_records,
            execute_merge_records,
            list_spend_approval_rules,
            upsert_spend_approval_rule,
            delete_spend_approval_rule,
            submit_for_spend_approval,
            list_spend_approval_requests,
            decide_spend_approval,
            list_custom_field_definitions,
            upsert_custom_field_definition,
            delete_custom_field_definition,
            get_entity_custom_field_values,
            set_entity_custom_field_values,
            query_custom_field_report,
        ]);

    if let Err(err) = app_result.run(tauri::generate_context!()) {
        let msg = format!("Tauri application exited with error: {err}");
        append_app_log(&prefs_for_error, "ERROR", &msg);
        let log_path = resolve_log_file_path(&prefs_for_error);
        show_fatal_startup_dialog(
            "Ledger Window / Runtime Error",
            &format!("{msg}\n\nDiagnostics log:\n{}", log_path.display()),
        );
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_dir_and_move_inactive_db_file_work() {
        let pref_dir = resolve_ledger_preferences_dir();
        let tail = pref_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        assert_eq!(tail, "ledger");
        assert!(!pref_dir.to_string_lossy().to_ascii_lowercase().contains("downloads"));

        assert_eq!(sanitize_target_db_filename("acme").unwrap(), "acme.ledger.db");
        assert_eq!(sanitize_target_db_filename("acme.db").unwrap(), "acme.db");
        assert!(sanitize_target_db_filename("../acme.db").is_err());
        assert!(sanitize_target_db_filename("sub/acme.db").is_err());

        let temp_root = std::env::temp_dir().join(format!(
            "ledger_move_test_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let src = temp_root.join("source").join("demo.ledger.db");
        let dest = temp_root.join("moved").join("demo.ledger.db");

        {
            let mut s = LedgerStorage::open(&src).unwrap();
            s.init_company(InitCompanyInput {
                name: "Move Test Co".to_string(),
                legal_name: "Move Test Co LLC".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::ServiceBusiness,
                seed_sample_data: false,
            })
            .unwrap();
        }
        assert!(src.exists());

        move_inactive_db_file(&src, &dest).unwrap();
        assert!(!src.exists());
        assert!(dest.exists());

        let moved_storage = LedgerStorage::open(&dest).unwrap();
        let meta = moved_storage.get_company_metadata().unwrap().unwrap();
        assert_eq!(meta.name, "Move Test Co");

        append_app_log(&temp_root, "INFO", "Startup log test line");
        let log_file = resolve_log_file_path(&temp_root);
        assert!(log_file.is_file());
        let log_contents = std::fs::read_to_string(&log_file).unwrap();
        assert!(log_contents.contains("[INFO] Startup log test line"));

        let _ = std::fs::remove_dir_all(&temp_root);
    }
}

