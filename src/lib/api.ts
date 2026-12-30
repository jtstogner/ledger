import { invoke } from "@tauri-apps/api/core";
import {
  AcceptBankFeedItemInput,
  AccountRegisterReport,
  AccountWithBalance,
  AccountingBasis,
  AccountingClass,
  ApAgingReport,
  AppUserProfile,
  ArAgingReport,
  AssemblyBuildRecord,
  AssessFinanceChargeInput,
  AuditLogEntry,
  AuditTrailReport,
  BalanceSheetReport,
  BankDeposit,
  BankFeedItem,
  BankFeedRule,
  BankReconciliationRecord,
  BatchReclassifyInput,
  BillableCostCandidate,
  BomComponent,
  BudgetAccountTarget,
  BudgetVsActualReport,
  BuildAssemblyInput,
  CashFlowReport,
  CatalogItem,
  CheckPrintQueueItem,
  CompanyFileEntry,
  CompanyMetadata,
  CompanyStatusResponse,
  ConvertTimeToInvoiceInput,
  CreditMemo,
  CurrencyExchangeRate,
  Customer,
  CustomerPayment,
  CustomerRefund,
  CustomerStatementReport,
  DbIntegrityReport,
  DirectDisbursement,
  DocumentAttachment,
  Employee,
  Estimate,
  ExecuteYearEndCloseInput,
  FinishReconciliationInput,
  FixedAsset,
  FormTemplateConfig,
  FulfillSalesOrderInput,
  FundsTransferRecord,
  GeneralLedgerReport,
  GlobalFindResultRow,
  ImportBankFeedInput,
  InitCompanyInput,
  InventoryAdjustmentRecord,
  InventoryStockStatusReport,
  InventoryValuationReport,
  Invoice,
  ItemReceipt,
  JobProfitabilityReport,
  JournalEntry,
  ListLlmModelsInput,
  ListLlmModelsResult,
  MarkChecksPrintedInput,
  MemorizedReport,
  MemorizedTransaction,
  NewAccountInput,
  NewBankDepositInput,
  NewBankFeedRuleInput,
  NewCatalogItemInput,
  NewCreditMemoInput,
  NewCustomerInput,
  NewCustomerPaymentInput,
  NewCustomerRefundInput,
  NewDirectDisbursementInput,
  NewDocumentAttachmentInput,
  NewEmployeeInput,
  NewEstimateInput,
  NewFixedAssetInput,
  NewFundsTransferInput,
  NewInventoryAdjustmentInput,
  NewInvoiceInput,
  NewItemReceiptInput,
  NewJournalEntryInput,
  NewMemorizedReportInput,
  NewMemorizedTransactionInput,
  NewPurchaseOrderInput,
  NewSalesOrderInput,
  NewSalesReceiptInput,
  NewSalesTaxCodeInput,
  NewTimeActivityInput,
  NewUomSetInput,
  NewVendorBillInput,
  NewVendorBillPaymentInput,
  NewVendorCreditInput,
  NewVendorInput,
  OpenInvoicesReport,
  PayPayrollLiabilitiesInput,
  PaySalesTaxInput,
  PaycheckRecord,
  PayrollSummaryReport,
  PeriodGranularity,
  PriceLevel,
  ProfitAndLossByClassReport,
  ProfitAndLossByPeriodReport,
  ProfitAndLossReport,
  ProgressInvoiceEstimateInput,
  PurchaseOrder,
  QbImportCommitResult,
  QbImportPreview,
  QueueCheckPrintInput,
  ReceivePurchaseOrderPartialInput,
  ReconciliationWorkspace,
  RecordDepreciationInput,
  ReportEngine,
  RunPayrollInput,
  SalesBreakdownReport,
  SalesOrder,
  SalesReceipt,
  SalesTaxCode,
  SalesTaxLiabilityReport,
  SalesTaxRemittanceRecord,
  SampleQbFileResponse,
  SaveItemBomInput,
  TimeActivityEntry,
  TransactionListReport,
  TrialBalanceReport,
  UnbilledJobCostsReport,
  UnitOfMeasureSet,
  UnpaidBillsReport,
  UpdateAccountInput,
  UpsertBudgetTargetInput,
  UpsertCurrencyRateInput,
  UpsertPriceLevelInput,
  Vendor,
  Vendor1099Report,
  VendorBill,
  VendorBillPayment,
  VendorCredit,
  YearEndClosePreview,
  YearEndClosingRecord,
} from "../types/ledger";

export const ledgerApi = {
  getCompanyStatus(): Promise<CompanyStatusResponse> {
    return invoke("get_company_status");
  },

  listCompanyFiles(): Promise<CompanyFileEntry[]> {
    return invoke("list_company_files");
  },

  switchCompanyFile(dbPath: string): Promise<CompanyStatusResponse> {
    return invoke("switch_company_file", { dbPath });
  },

  createNewCompanyFile(
    input: InitCompanyInput,
    fileSlug?: string,
    targetDir?: string
  ): Promise<CompanyStatusResponse> {
    return invoke("create_new_company_file", {
      fileSlug: fileSlug ?? null,
      targetDir: targetDir ?? null,
      input,
    });
  },

  getStoragePreferences(): Promise<import("../types/ledger").AppStoragePreferences> {
    return invoke("get_storage_preferences");
  },

  setDefaultCompaniesDir(
    newDir: string,
    moveExistingFiles: boolean
  ): Promise<import("../types/ledger").AppStoragePreferences> {
    return invoke("set_default_companies_dir", {
      newDir,
      moveExistingFiles,
    });
  },

  moveCompanyFile(
    sourceDbPath: string,
    destinationDir: string,
    newFileName?: string
  ): Promise<import("../types/ledger").MoveCompanyFileResult> {
    return invoke("move_company_file", {
      sourceDbPath,
      destinationDir,
      newFileName: newFileName ?? null,
    });
  },

  pickDirectory(
    initialDir?: string,
    title?: string
  ): Promise<string | null> {
    return invoke("pick_directory", {
      initialDir: initialDir ?? null,
      title: title ?? null,
    });
  },

  openPathInFileManager(path: string): Promise<void> {
    return invoke("open_path_in_file_manager", { path });
  },

  deleteCompanyFile(dbPath: string): Promise<void> {
    return invoke("delete_company_file", { dbPath });
  },

  initCompany(input: InitCompanyInput): Promise<CompanyMetadata> {
    return invoke("init_company", { input });
  },

  seedSampleTransactions(): Promise<void> {
    return invoke("seed_sample_transactions");
  },

  updateClosingDate(closingDate: string | null): Promise<CompanyMetadata> {
    return invoke("update_closing_date", { closingDate });
  },

  listAccounts(
    includeInactive = true,
    asOfDate?: string
  ): Promise<AccountWithBalance[]> {
    return invoke("list_accounts", {
      includeInactive,
      asOfDate: asOfDate ?? null,
    });
  },

  createAccount(input: NewAccountInput): Promise<AccountWithBalance> {
    return invoke("create_account", { input });
  },

  updateAccount(input: UpdateAccountInput): Promise<AccountWithBalance> {
    return invoke("update_account", { input });
  },

  nextEntryNumber(): Promise<string> {
    return invoke("next_entry_number");
  },

  listJournalEntries(
    statusFilter?: string,
    search?: string
  ): Promise<JournalEntry[]> {
    return invoke("list_journal_entries", {
      statusFilter: statusFilter ?? null,
      search: search ?? null,
    });
  },

  getJournalEntry(entryId: string): Promise<JournalEntry> {
    return invoke("get_journal_entry", { entryId });
  },

  createJournalEntry(input: NewJournalEntryInput): Promise<JournalEntry> {
    return invoke("create_journal_entry", { input });
  },

  postDraftEntry(entryId: string): Promise<JournalEntry> {
    return invoke("post_draft_entry", { entryId });
  },

  voidJournalEntry(entryId: string, reason: string): Promise<JournalEntry> {
    return invoke("void_journal_entry", { entryId, reason });
  },

  reverseJournalEntry(
    entryId: string,
    reversalDate: string
  ): Promise<JournalEntry> {
    return invoke("reverse_journal_entry", { entryId, reversalDate });
  },

  getAccountRegister(
    accountId: string,
    startDate?: string,
    endDate?: string
  ): Promise<AccountRegisterReport> {
    return invoke("get_account_register", {
      accountId,
      startDate: startDate ?? null,
      endDate: endDate ?? null,
    });
  },

  getTrialBalance(
    asOfDate: string,
    engine: ReportEngine
  ): Promise<TrialBalanceReport> {
    return invoke("get_trial_balance", { asOfDate, engine });
  },

  getGeneralLedgerReport(
    startDate: string,
    endDate: string,
    engine: ReportEngine
  ): Promise<GeneralLedgerReport> {
    return invoke("get_general_ledger_report", {
      startDate,
      endDate,
      engine,
    });
  },

  getProfitAndLoss(
    startDate: string,
    endDate: string,
    basis: AccountingBasis,
    engine: ReportEngine
  ): Promise<ProfitAndLossReport> {
    return invoke("get_profit_and_loss", {
      startDate,
      endDate,
      basis,
      engine,
    });
  },

  getBalanceSheet(
    asOfDate: string,
    basis: AccountingBasis,
    engine: ReportEngine
  ): Promise<BalanceSheetReport> {
    return invoke("get_balance_sheet", {
      asOfDate,
      basis,
      engine,
    });
  },

  getCashFlowStatement(
    startDate: string,
    endDate: string,
    engine: ReportEngine
  ): Promise<CashFlowReport> {
    return invoke("get_cash_flow_statement", {
      startDate,
      endDate,
      engine,
    });
  },

  listCustomers(): Promise<Customer[]> {
    return invoke("list_customers");
  },

  listVendors(): Promise<Vendor[]> {
    return invoke("list_vendors");
  },

  listItems(): Promise<CatalogItem[]> {
    return invoke("list_items");
  },

  listClasses(): Promise<AccountingClass[]> {
    return invoke("list_classes");
  },

  createCustomer(input: NewCustomerInput): Promise<Customer> {
    return invoke("create_customer", { input });
  },

  createCatalogItem(input: NewCatalogItemInput): Promise<CatalogItem> {
    return invoke("create_catalog_item", { input });
  },

  nextInvoiceNumber(): Promise<string> {
    return invoke("next_invoice_number");
  },

  createInvoice(input: NewInvoiceInput): Promise<Invoice> {
    return invoke("create_invoice", { input });
  },

  listInvoices(
    customerId?: string,
    statusFilter?: string
  ): Promise<Invoice[]> {
    return invoke("list_invoices", {
      customerId: customerId ?? null,
      statusFilter: statusFilter ?? null,
    });
  },

  receiveCustomerPayment(
    input: NewCustomerPaymentInput
  ): Promise<CustomerPayment> {
    return invoke("receive_customer_payment", { input });
  },

  listCustomerPayments(undepositedOnly = false): Promise<CustomerPayment[]> {
    return invoke("list_customer_payments", { undepositedOnly });
  },

  createBankDeposit(input: NewBankDepositInput): Promise<BankDeposit> {
    return invoke("create_bank_deposit", { input });
  },

  listBankDeposits(): Promise<BankDeposit[]> {
    return invoke("list_bank_deposits");
  },

  getArAgingReport(
    asOfDate: string,
    engine: ReportEngine
  ): Promise<ArAgingReport> {
    return invoke("get_ar_aging_report", { asOfDate, engine });
  },

  createVendor(input: NewVendorInput): Promise<Vendor> {
    return invoke("create_vendor", { input });
  },

  nextBillNumber(): Promise<string> {
    return invoke("next_bill_number");
  },

  nextCheckNumber(): Promise<string> {
    return invoke("next_check_number");
  },

  createVendorBill(input: NewVendorBillInput): Promise<VendorBill> {
    return invoke("create_vendor_bill", { input });
  },

  listVendorBills(
    vendorId?: string,
    statusFilter?: string
  ): Promise<VendorBill[]> {
    return invoke("list_vendor_bills", {
      vendorId: vendorId ?? null,
      statusFilter: statusFilter ?? null,
    });
  },

  payVendorBills(
    input: NewVendorBillPaymentInput
  ): Promise<VendorBillPayment> {
    return invoke("pay_vendor_bills", { input });
  },

  listVendorBillPayments(): Promise<VendorBillPayment[]> {
    return invoke("list_vendor_bill_payments");
  },

  createDirectDisbursement(
    input: NewDirectDisbursementInput
  ): Promise<DirectDisbursement> {
    return invoke("create_direct_disbursement", { input });
  },

  listDirectDisbursements(
    disbursementType?: string
  ): Promise<DirectDisbursement[]> {
    return invoke("list_direct_disbursements", {
      disbursementType: disbursementType ?? null,
    });
  },

  getApAgingReport(
    asOfDate: string,
    engine: ReportEngine
  ): Promise<ApAgingReport> {
    return invoke("get_ap_aging_report", { asOfDate, engine });
  },

  getVendor1099Report(taxYear: number): Promise<Vendor1099Report> {
    return invoke("get_vendor_1099_report", { taxYear });
  },

  listBankFeedRules(): Promise<BankFeedRule[]> {
    return invoke("list_bank_feed_rules");
  },

  createBankFeedRule(input: NewBankFeedRuleInput): Promise<BankFeedRule> {
    return invoke("create_bank_feed_rule", { input });
  },

  deleteBankFeedRule(ruleId: string): Promise<void> {
    return invoke("delete_bank_feed_rule", { ruleId });
  },

  importBankFeed(input: ImportBankFeedInput): Promise<BankFeedItem[]> {
    return invoke("import_bank_feed", { input });
  },

  listBankFeedItems(bankAccountId?: string): Promise<BankFeedItem[]> {
    return invoke("list_bank_feed_items", {
      bankAccountId: bankAccountId ?? null,
    });
  },

  acceptBankFeedItem(input: AcceptBankFeedItemInput): Promise<BankFeedItem> {
    return invoke("accept_bank_feed_item", { input });
  },

  setLineClearedStatus(lineId: string, status: string): Promise<string> {
    return invoke("set_line_cleared_status", { lineId, status });
  },

  getReconciliationWorkspace(
    accountId: string,
    statementDate: string
  ): Promise<ReconciliationWorkspace> {
    return invoke("get_reconciliation_workspace", { accountId, statementDate });
  },

  finishReconciliation(
    input: FinishReconciliationInput
  ): Promise<BankReconciliationRecord> {
    return invoke("finish_reconciliation", { input });
  },

  listReconciliations(
    accountId?: string
  ): Promise<BankReconciliationRecord[]> {
    return invoke("list_reconciliations", {
      accountId: accountId ?? null,
    });
  },

  createFundsTransfer(
    input: NewFundsTransferInput
  ): Promise<FundsTransferRecord> {
    return invoke("create_funds_transfer", { input });
  },

  listFundsTransfers(): Promise<FundsTransferRecord[]> {
    return invoke("list_funds_transfers");
  },

  getInventoryValuationReport(
    asOfDate: string
  ): Promise<InventoryValuationReport> {
    return invoke("get_inventory_valuation_report", { asOfDate });
  },

  listInventoryAdjustments(): Promise<InventoryAdjustmentRecord[]> {
    return invoke("list_inventory_adjustments");
  },

  createInventoryAdjustment(
    input: NewInventoryAdjustmentInput
  ): Promise<InventoryAdjustmentRecord> {
    return invoke("create_inventory_adjustment", { input });
  },

  listMemorizedTransactions(): Promise<MemorizedTransaction[]> {
    return invoke("list_memorized_transactions");
  },

  createMemorizedTransaction(
    input: NewMemorizedTransactionInput
  ): Promise<MemorizedTransaction> {
    return invoke("create_memorized_transaction", { input });
  },

  deleteMemorizedTransaction(id: string): Promise<void> {
    return invoke("delete_memorized_transaction", { id });
  },

  postMemorizedTransaction(
    id: string,
    postDate?: string
  ): Promise<JournalEntry> {
    return invoke("post_memorized_transaction", {
      id,
      postDate: postDate ?? null,
    });
  },

  listSalesTaxCodes(): Promise<SalesTaxCode[]> {
    return invoke("list_sales_tax_codes");
  },

  createSalesTaxCode(input: NewSalesTaxCodeInput): Promise<SalesTaxCode> {
    return invoke("create_sales_tax_code", { input });
  },

  getSalesTaxLiabilityReport(
    startDate: string,
    endDate: string
  ): Promise<SalesTaxLiabilityReport> {
    return invoke("get_sales_tax_liability_report", { startDate, endDate });
  },

  paySalesTax(input: PaySalesTaxInput): Promise<SalesTaxRemittanceRecord> {
    return invoke("pay_sales_tax", { input });
  },

  listTimeEntries(customerId?: string): Promise<TimeActivityEntry[]> {
    return invoke("list_time_entries", {
      customerId: customerId ?? null,
    });
  },

  createTimeEntry(input: NewTimeActivityInput): Promise<TimeActivityEntry> {
    return invoke("create_time_entry", { input });
  },

  convertTimeEntriesToInvoice(
    input: ConvertTimeToInvoiceInput
  ): Promise<Invoice> {
    return invoke("convert_time_entries_to_invoice", { input });
  },

  previewYearEndClose(fiscalYearEndDate: string): Promise<YearEndClosePreview> {
    return invoke("preview_year_end_close", { fiscalYearEndDate });
  },

  executeYearEndClose(
    input: ExecuteYearEndCloseInput
  ): Promise<YearEndClosingRecord> {
    return invoke("execute_year_end_close", { input });
  },

  listEstimates(): Promise<Estimate[]> {
    return invoke("list_estimates");
  },

  createEstimate(input: NewEstimateInput): Promise<Estimate> {
    return invoke("create_estimate", { input });
  },

  convertEstimateToInvoice(estimateId: string): Promise<Invoice> {
    return invoke("convert_estimate_to_invoice", { estimateId });
  },

  listSalesReceipts(): Promise<SalesReceipt[]> {
    return invoke("list_sales_receipts");
  },

  createSalesReceipt(input: NewSalesReceiptInput): Promise<SalesReceipt> {
    return invoke("create_sales_receipt", { input });
  },

  listCreditMemos(): Promise<CreditMemo[]> {
    return invoke("list_credit_memos");
  },

  createCreditMemo(input: NewCreditMemoInput): Promise<CreditMemo> {
    return invoke("create_credit_memo", { input });
  },

  applyCreditMemoToInvoice(
    creditMemoId: string,
    invoiceId: string
  ): Promise<CreditMemo> {
    return invoke("apply_credit_memo_to_invoice", { creditMemoId, invoiceId });
  },

  listPurchaseOrders(): Promise<PurchaseOrder[]> {
    return invoke("list_purchase_orders");
  },

  createPurchaseOrder(input: NewPurchaseOrderInput): Promise<PurchaseOrder> {
    return invoke("create_purchase_order", { input });
  },

  receivePurchaseOrderIntoBill(poId: string): Promise<VendorBill> {
    return invoke("receive_purchase_order_into_bill", { poId });
  },

  listVendorCredits(): Promise<VendorCredit[]> {
    return invoke("list_vendor_credits");
  },

  createVendorCredit(input: NewVendorCreditInput): Promise<VendorCredit> {
    return invoke("create_vendor_credit", { input });
  },

  applyVendorCreditToBill(
    vendorCreditId: string,
    billId: string
  ): Promise<VendorCredit> {
    return invoke("apply_vendor_credit_to_bill", { vendorCreditId, billId });
  },

  getProfitAndLossByClass(
    startDate: string,
    endDate: string,
    engine: ReportEngine
  ): Promise<ProfitAndLossByClassReport> {
    return invoke("get_profit_and_loss_by_class", {
      startDate,
      endDate,
      engine,
    });
  },

  getJobProfitabilityReport(
    startDate: string,
    endDate: string,
    engine: ReportEngine
  ): Promise<JobProfitabilityReport> {
    return invoke("get_job_profitability_report", {
      startDate,
      endDate,
      engine,
    });
  },

  globalFindTransactions(params?: {
    query?: string;
    sourceType?: string;
    startDate?: string;
    endDate?: string;
    minCents?: number | null;
    maxCents?: number | null;
  }): Promise<GlobalFindResultRow[]> {
    return invoke("global_find_transactions", {
      query: params?.query ?? null,
      sourceType: params?.sourceType ?? null,
      startDate: params?.startDate ?? null,
      endDate: params?.endDate ?? null,
      minCents: params?.minCents ?? null,
      maxCents: params?.maxCents ?? null,
    });
  },

  previewQbImport(
    fileName: string,
    content: string,
    password?: string
  ): Promise<QbImportPreview> {
    return invoke("preview_qb_import", {
      fileName,
      content,
      password: password && password.trim().length > 0 ? password.trim() : null,
    });
  },

  commitQbImport(
    preview: QbImportPreview,
    createNewCompany: boolean,
    companyName?: string
  ): Promise<QbImportCommitResult> {
    return invoke("commit_qb_import", {
      preview,
      createNewCompany,
      companyName: companyName ?? null,
    });
  },

  exportCompanyIif(): Promise<string> {
    return invoke("export_company_iif");
  },

  exportCompanyQbb(password?: string): Promise<string> {
    return invoke("export_company_qbb", {
      password: password && password.trim().length > 0 ? password.trim() : null,
    });
  },

  generateSampleQbFile(format: string): Promise<SampleQbFileResponse> {
    return invoke("generate_sample_qb_file", { format });
  },

  listAuditLogs(limit = 100): Promise<AuditLogEntry[]> {
    return invoke("list_audit_logs", { limit });
  },

  getOsTheme(): Promise<"light" | "dark"> {
    return invoke("get_os_theme");
  },

  // Phases 12–16: Employees/Payroll, Budgets, Sales Orders, BOM, Statements & Fixed Assets
  listEmployees(): Promise<Employee[]> {
    return invoke("list_employees");
  },

  upsertEmployee(input: NewEmployeeInput): Promise<Employee> {
    return invoke("upsert_employee", { input });
  },

  runEmployeePayroll(input: RunPayrollInput): Promise<PaycheckRecord> {
    return invoke("run_employee_payroll", { input });
  },

  payPayrollLiabilities(
    input: PayPayrollLiabilitiesInput
  ): Promise<JournalEntry> {
    return invoke("pay_payroll_liabilities", { input });
  },

  getPayrollSummaryReport(
    startDate: string,
    endDate: string
  ): Promise<PayrollSummaryReport> {
    return invoke("get_payroll_summary_report", { startDate, endDate });
  },

  listBudgetTargets(fiscalYear: number): Promise<BudgetAccountTarget[]> {
    return invoke("list_budget_targets", { fiscalYear });
  },

  upsertBudgetTarget(
    input: UpsertBudgetTargetInput
  ): Promise<BudgetAccountTarget> {
    return invoke("upsert_budget_target", { input });
  },

  autofillBudgetFromActuals(
    fiscalYear: number,
    growthBps: number
  ): Promise<BudgetAccountTarget[]> {
    return invoke("autofill_budget_from_actuals", { fiscalYear, growthBps });
  },

  getBudgetVsActualReport(
    fiscalYear: number,
    startDate: string,
    endDate: string,
    engine: ReportEngine
  ): Promise<BudgetVsActualReport> {
    return invoke("get_budget_vs_actual_report", {
      fiscalYear,
      startDate,
      endDate,
      engine,
    });
  },

  listSalesOrders(): Promise<SalesOrder[]> {
    return invoke("list_sales_orders");
  },

  createSalesOrder(input: NewSalesOrderInput): Promise<SalesOrder> {
    return invoke("create_sales_order", { input });
  },

  fulfillSalesOrderToInvoice(input: FulfillSalesOrderInput): Promise<Invoice> {
    return invoke("fulfill_sales_order_to_invoice", { input });
  },

  getItemBom(assemblyItemId: string): Promise<BomComponent[]> {
    return invoke("get_item_bom", { assemblyItemId });
  },

  saveItemBom(input: SaveItemBomInput): Promise<BomComponent[]> {
    return invoke("save_item_bom", { input });
  },

  listAssemblyBuilds(): Promise<AssemblyBuildRecord[]> {
    return invoke("list_assembly_builds");
  },

  buildInventoryAssembly(
    input: BuildAssemblyInput
  ): Promise<AssemblyBuildRecord> {
    return invoke("build_inventory_assembly", { input });
  },

  receivePurchaseOrderPartial(
    input: ReceivePurchaseOrderPartialInput
  ): Promise<VendorBill> {
    return invoke("receive_purchase_order_partial", { input });
  },

  getCustomerStatement(
    customerId: string,
    startDate: string,
    endDate: string
  ): Promise<CustomerStatementReport> {
    return invoke("get_customer_statement", {
      customerId,
      startDate,
      endDate,
    });
  },

  assessFinanceCharges(input: AssessFinanceChargeInput): Promise<Invoice[]> {
    return invoke("assess_finance_charges", { input });
  },

  convertEstimateProgressToInvoice(
    input: ProgressInvoiceEstimateInput
  ): Promise<Invoice> {
    return invoke("convert_estimate_progress_to_invoice", { input });
  },

  listPriceLevels(): Promise<PriceLevel[]> {
    return invoke("list_price_levels");
  },

  upsertPriceLevel(input: UpsertPriceLevelInput): Promise<PriceLevel> {
    return invoke("upsert_price_level", { input });
  },

  listFixedAssets(): Promise<FixedAsset[]> {
    return invoke("list_fixed_assets");
  },

  upsertFixedAsset(input: NewFixedAssetInput): Promise<FixedAsset> {
    return invoke("upsert_fixed_asset", { input });
  },

  recordFixedAssetDepreciation(
    input: RecordDepreciationInput
  ): Promise<FixedAsset> {
    return invoke("record_fixed_asset_depreciation", { input });
  },

  listCurrencyRates(): Promise<CurrencyExchangeRate[]> {
    return invoke("list_currency_rates");
  },

  upsertCurrencyRate(
    input: UpsertCurrencyRateInput
  ): Promise<CurrencyExchangeRate> {
    return invoke("upsert_currency_rate", { input });
  },

  getProfitAndLossByPeriod(
    startDate: string,
    endDate: string,
    basis: AccountingBasis,
    granularity: PeriodGranularity,
    engine: ReportEngine
  ): Promise<ProfitAndLossByPeriodReport> {
    return invoke("get_profit_and_loss_by_period", {
      startDate,
      endDate,
      basis,
      granularity,
      engine,
    });
  },

  getSalesBreakdownReport(
    dimension: "CUSTOMER" | "ITEM",
    startDate: string,
    endDate: string,
    engine: ReportEngine
  ): Promise<SalesBreakdownReport> {
    return invoke("get_sales_breakdown_report", {
      dimension,
      startDate,
      endDate,
      engine,
    });
  },

  getOpenInvoicesReport(asOfDate: string): Promise<OpenInvoicesReport> {
    return invoke("get_open_invoices_report", { asOfDate });
  },

  getUnpaidBillsReport(asOfDate: string): Promise<UnpaidBillsReport> {
    return invoke("get_unpaid_bills_report", { asOfDate });
  },

  getInventoryStockStatusReport(
    asOfDate: string
  ): Promise<InventoryStockStatusReport> {
    return invoke("get_inventory_stock_status_report", { asOfDate });
  },

  getUnbilledJobCostsReport(
    asOfDate: string
  ): Promise<UnbilledJobCostsReport> {
    return invoke("get_unbilled_job_costs_report", { asOfDate });
  },

  getTransactionListReport(
    startDate: string,
    endDate: string,
    includeVoidedOnly: boolean
  ): Promise<TransactionListReport> {
    return invoke("get_transaction_list_report", {
      startDate,
      endDate,
      includeVoidedOnly,
    });
  },

  getAuditTrailReport(
    startDate: string,
    endDate: string
  ): Promise<AuditTrailReport> {
    return invoke("get_audit_trail_report", { startDate, endDate });
  },

  listMemorizedReports(): Promise<MemorizedReport[]> {
    return invoke("list_memorized_reports");
  },

  saveMemorizedReport(
    input: NewMemorizedReportInput
  ): Promise<MemorizedReport> {
    return invoke("save_memorized_report", { input });
  },

  deleteMemorizedReport(id: string): Promise<void> {
    return invoke("delete_memorized_report", { id });
  },

  listItemReceipts(): Promise<ItemReceipt[]> {
    return invoke("list_item_receipts");
  },

  createItemReceipt(input: NewItemReceiptInput): Promise<ItemReceipt> {
    return invoke("create_item_receipt", { input });
  },

  convertItemReceiptToBill(
    receiptId: string,
    billDate: string,
    dueDate: string
  ): Promise<VendorBill> {
    return invoke("convert_item_receipt_to_bill", {
      receiptId,
      billDate,
      dueDate,
    });
  },

  listCustomerRefunds(): Promise<CustomerRefund[]> {
    return invoke("list_customer_refunds");
  },

  createCustomerRefund(
    input: NewCustomerRefundInput
  ): Promise<CustomerRefund> {
    return invoke("create_customer_refund", { input });
  },

  listBillableCostsForCustomer(
    customerId: string
  ): Promise<BillableCostCandidate[]> {
    return invoke("list_billable_costs_for_customer", { customerId });
  },

  processDueMemorizedTransactions(asOfDate: string): Promise<number> {
    return invoke("process_due_memorized_transactions", { asOfDate });
  },

  listCheckPrintQueue(): Promise<CheckPrintQueueItem[]> {
    return invoke("list_check_print_queue");
  },

  queueCheckForPrint(
    input: QueueCheckPrintInput
  ): Promise<CheckPrintQueueItem> {
    return invoke("queue_check_for_print", { input });
  },

  markChecksPrinted(
    input: MarkChecksPrintedInput
  ): Promise<CheckPrintQueueItem[]> {
    return invoke("mark_checks_printed", { input });
  },

  listDocumentAttachments(
    entityType: string,
    entityId: string
  ): Promise<DocumentAttachment[]> {
    return invoke("list_document_attachments", { entityType, entityId });
  },

  addDocumentAttachment(
    input: NewDocumentAttachmentInput
  ): Promise<DocumentAttachment> {
    return invoke("add_document_attachment", { input });
  },

  deleteDocumentAttachment(id: string): Promise<void> {
    return invoke("delete_document_attachment", { id });
  },

  getFormTemplate(formType: string): Promise<FormTemplateConfig> {
    return invoke("get_form_template", { formType });
  },

  saveFormTemplate(input: FormTemplateConfig): Promise<FormTemplateConfig> {
    return invoke("save_form_template", { input });
  },

  batchReclassifyJournalLines(input: BatchReclassifyInput): Promise<number> {
    return invoke("batch_reclassify_journal_lines", { input });
  },

  listUomSets(): Promise<UnitOfMeasureSet[]> {
    return invoke("list_uom_sets");
  },

  createUomSet(input: NewUomSetInput): Promise<UnitOfMeasureSet> {
    return invoke("create_uom_set", { input });
  },

  listAppUsers(): Promise<AppUserProfile[]> {
    return invoke("list_app_users");
  },

  createAppUser(username: string, role: string): Promise<AppUserProfile> {
    return invoke("create_app_user", { username, role });
  },

  verifyDatabaseIntegrity(): Promise<DbIntegrityReport> {
    return invoke("verify_database_integrity");
  },

  listMileageLogs(): Promise<import("../types/ledger").MileageLog[]> {
    return invoke("list_mileage_logs");
  },

  createMileageLog(
    input: import("../types/ledger").NewMileageLogInput
  ): Promise<import("../types/ledger").MileageLog> {
    return invoke("create_mileage_log", { input });
  },

  listInventoryLots(
    itemId?: string | null
  ): Promise<import("../types/ledger").InventoryLot[]> {
    return invoke("list_inventory_lots", { itemId: itemId ?? null });
  },

  createInventoryLot(
    input: import("../types/ledger").NewInventoryLotInput
  ): Promise<import("../types/ledger").InventoryLot> {
    return invoke("create_inventory_lot", { input });
  },

  createPoFromSalesOrder(
    soId: string,
    vendorId: string,
    poDate: string,
    expectedDate: string,
    memo: string
  ): Promise<PurchaseOrder> {
    return invoke("create_po_from_sales_order", {
      soId,
      vendorId,
      poDate,
      expectedDate,
      memo,
    });
  },

  setClosingPassword(password: string): Promise<void> {
    return invoke("set_closing_password", { password });
  },

  hasClosingPassword(): Promise<boolean> {
    return invoke("has_closing_password");
  },

  verifyClosingPassword(password: string): Promise<boolean> {
    return invoke("verify_closing_password", { password });
  },

  voidEntryWithReversalOnDate(
    entryId: string,
    reversalDate: string,
    closingPassword?: string | null
  ): Promise<JournalEntry> {
    return invoke("void_entry_with_reversal_on_date", {
      entryId,
      reversalDate,
      closingPassword: closingPassword ?? null,
    });
  },

  exportAccountantsCopyJson(): Promise<string> {
    return invoke("export_accountants_copy_json");
  },

  importAccountantAdjustmentsJson(
    jsonPayload: string
  ): Promise<import("../types/ledger").AccountantAdjustmentImportResult> {
    return invoke("import_accountant_adjustments_json", { jsonPayload });
  },

  getPayrollTaxFormsPreview(
    year: number,
    quarter: number
  ): Promise<import("../types/ledger").PayrollTaxFormsPreview> {
    return invoke("get_payroll_tax_forms_preview", { year, quarter });
  },

  getFxRevaluationPreview(): Promise<
    import("../types/ledger").FxRevaluationPreview
  > {
    return invoke("get_fx_revaluation_preview");
  },

  postFxRevaluation(
    input: import("../types/ledger").PostFxRevaluationInput
  ): Promise<import("../types/ledger").FxRevaluationResult> {
    return invoke("post_fx_revaluation", { input });
  },

  listBankSyncConnections(): Promise<
    import("../types/ledger").BankSyncConnectionSummary[]
  > {
    return invoke("list_bank_sync_connections");
  },

  connectSimpleFin(
    input: import("../types/ledger").ConnectSimpleFinInput
  ): Promise<import("../types/ledger").BankSyncConnectionSummary> {
    return invoke("connect_simplefin", { input });
  },

  connectPlaid(
    input: import("../types/ledger").ConnectPlaidInput
  ): Promise<import("../types/ledger").BankSyncConnectionSummary> {
    return invoke("connect_plaid", { input });
  },

  mapBankSyncAccount(
    linkId: string,
    ledgerAccountId: string | null
  ): Promise<import("../types/ledger").BankSyncAccountLink> {
    return invoke("map_bank_sync_account", { linkId, ledgerAccountId });
  },

  syncBankConnection(
    connectionId: string,
    daysBack: number
  ): Promise<import("../types/ledger").BankSyncRunResult> {
    return invoke("sync_bank_connection", { connectionId, daysBack });
  },

  deleteBankSyncConnection(connectionId: string): Promise<void> {
    return invoke("delete_bank_sync_connection", { connectionId });
  },

  listDashboards(): Promise<import("../types/ledger").CustomDashboard[]> {
    return invoke("list_dashboards");
  },

  createDashboard(
    input: import("../types/ledger").NewDashboardInput
  ): Promise<import("../types/ledger").CustomDashboard> {
    return invoke("create_dashboard", { input });
  },

  deleteDashboard(dashboardId: string): Promise<void> {
    return invoke("delete_dashboard", { dashboardId });
  },

  upsertDashboardWidget(
    input: import("../types/ledger").UpsertWidgetInput
  ): Promise<import("../types/ledger").DashboardWidget> {
    return invoke("upsert_dashboard_widget", { input });
  },

  deleteDashboardWidget(widgetId: string): Promise<void> {
    return invoke("delete_dashboard_widget", { widgetId });
  },

  reorderDashboardWidgets(
    dashboardId: string,
    orderedIds: string[]
  ): Promise<void> {
    return invoke("reorder_dashboard_widgets", { dashboardId, orderedIds });
  },

  runReadonlyWidgetSql(
    sql: string
  ): Promise<import("../types/ledger").WidgetQueryResult> {
    return invoke("run_readonly_widget_sql", { sql });
  },

  getDashboardMonthlyTrend(
    months: number
  ): Promise<import("../types/ledger").MonthlyTrendPoint[]> {
    return invoke("get_dashboard_monthly_trend", { months });
  },

  getCashFlowForecast(
    days: number
  ): Promise<import("../types/ledger").CashFlowForecastReport> {
    return invoke("get_cash_flow_forecast", { days });
  },

  listFinancialGoals(): Promise<import("../types/ledger").FinancialGoal[]> {
    return invoke("list_financial_goals");
  },

  upsertFinancialGoal(
    input: import("../types/ledger").UpsertFinancialGoalInput
  ): Promise<import("../types/ledger").FinancialGoal> {
    return invoke("upsert_financial_goal", { input });
  },

  deleteFinancialGoal(id: string): Promise<void> {
    return invoke("delete_financial_goal", { id });
  },

  calculateDebtPayoffPlan(
    extraMonthlyCents: number,
    strategy: string
  ): Promise<import("../types/ledger").DebtPayoffSimulation> {
    return invoke("calculate_debt_payoff_plan", {
      extraMonthlyCents,
      strategy,
    });
  },

  getSmartAlerts(): Promise<import("../types/ledger").SmartAlert[]> {
    return invoke("get_smart_alerts");
  },

  listAllTags(): Promise<import("../types/ledger").TagUsageSummary[]> {
    return invoke("list_all_tags");
  },

  addTransactionTag(
    entityType: string,
    entityId: string,
    tag: string
  ): Promise<import("../types/ledger").TransactionTag> {
    return invoke("add_transaction_tag", { entityType, entityId, tag });
  },

  removeTransactionTag(tagId: string): Promise<void> {
    return invoke("remove_transaction_tag", { tagId });
  },

  listEntityTags(
    entityType: string,
    entityId: string
  ): Promise<import("../types/ledger").TransactionTag[]> {
    return invoke("list_entity_tags", { entityType, entityId });
  },

  searchTransactionsByTag(
    tag: string
  ): Promise<import("../types/ledger").TaggedEntrySummary[]> {
    return invoke("search_transactions_by_tag", { tag });
  },

  listAllAttachments(): Promise<
    import("../types/ledger").DocumentAttachment[]
  > {
    return invoke("list_all_attachments");
  },

  getAttachmentBase64(
    id: string
  ): Promise<import("../types/ledger").DocumentAttachment> {
    return invoke("get_attachment_base64", { id });
  },

  setAppLockPin(pin: string): Promise<void> {
    return invoke("set_app_lock_pin", { pin });
  },

  hasAppLockPin(): Promise<boolean> {
    return invoke("has_app_lock_pin");
  },

  verifyAppLockPin(pin: string): Promise<boolean> {
    return invoke("verify_app_lock_pin", { pin });
  },

  createLocalBackup(
    label?: string | null
  ): Promise<import("../types/ledger").LocalBackupEntry> {
    return invoke("create_local_backup", { label: label ?? null });
  },

  listLocalBackups(): Promise<import("../types/ledger").LocalBackupEntry[]> {
    return invoke("list_local_backups");
  },

  restoreLocalBackup(backupPath: string): Promise<CompanyStatusResponse> {
    return invoke("restore_local_backup", { backupPath });
  },

  // ── Full QuickBooks Compatibility Export Suite ───────────────────────────
  validateQbExport(): Promise<import("../types/ledger").QbExportValidationReport> {
    return invoke("validate_qb_export");
  },

  exportQboMigrationPackZip(): Promise<string> {
    return invoke("export_qbo_migration_pack_zip");
  },

  exportCompanyQbxml(): Promise<string> {
    return invoke("export_company_qbxml");
  },

  exportAccountToQbo(accountId: string): Promise<string> {
    return invoke("export_account_to_qbo", { accountId });
  },

  // ── Tax & CPA-Ready Filing Pack ──────────────────────────────────────────
  get1099FilingSummary(
    taxYear: number
  ): Promise<import("../types/ledger").Form1099FilingSummary> {
    return invoke("get_1099_filing_summary", { taxYear });
  },

  export1099IrisCsv(taxYear: number): Promise<string> {
    return invoke("export_1099_iris_csv", { taxYear });
  },

  listAccountTaxMappings(): Promise<
    import("../types/ledger").AccountTaxMapping[]
  > {
    return invoke("list_account_tax_mappings");
  },

  upsertAccountTaxMapping(
    input: import("../types/ledger").UpsertTaxMappingInput
  ): Promise<import("../types/ledger").AccountTaxMapping> {
    return invoke("upsert_account_tax_mapping", { input });
  },

  autoMapTaxLines(
    taxForm: string
  ): Promise<import("../types/ledger").AccountTaxMapping[]> {
    return invoke("auto_map_tax_lines", { taxForm });
  },

  getTaxLineSummary(
    startDate: string,
    endDate: string,
    taxForm: string
  ): Promise<import("../types/ledger").TaxLineSummaryReport> {
    return invoke("get_tax_line_summary", { startDate, endDate, taxForm });
  },

  exportTxf(
    startDate: string,
    endDate: string,
    taxForm: string
  ): Promise<string> {
    return invoke("export_txf", { startDate, endDate, taxForm });
  },

  exportCpaAuditBundleZip(
    startDate: string,
    endDate: string
  ): Promise<string> {
    return invoke("export_cpa_audit_bundle_zip", { startDate, endDate });
  },

  // ── Email Settings, Outbox Log & Overdue Invoice Reminders ───────────────
  getEmailSettings(): Promise<import("../types/ledger").EmailSettings> {
    return invoke("get_email_settings");
  },

  saveEmailSettings(
    input: import("../types/ledger").EmailSettings
  ): Promise<import("../types/ledger").EmailSettings> {
    return invoke("save_email_settings", { input });
  },

  listEmailOutboxLogs(
    limit = 50
  ): Promise<import("../types/ledger").EmailOutboxLogEntry[]> {
    return invoke("list_email_outbox_logs", { limit });
  },

  recordEmailDispatch(
    input: import("../types/ledger").RecordEmailDispatchInput
  ): Promise<import("../types/ledger").EmailOutboxLogEntry> {
    return invoke("record_email_dispatch", { input });
  },

  listOverdueInvoiceReminders(
    asOfDate: string
  ): Promise<import("../types/ledger").OverdueInvoiceReminder[]> {
    return invoke("list_overdue_invoice_reminders", { asOfDate });
  },

  // ── Smart Receipt & Bill Scanner ─────────────────────────────────────────
  getScannerSettings(): Promise<import("../types/ledger").ScannerSettings> {
    return invoke("get_scanner_settings");
  },

  saveScannerSettings(
    input: import("../types/ledger").SaveScannerSettingsInput
  ): Promise<import("../types/ledger").ScannerSettings> {
    return invoke("save_scanner_settings", { input });
  },

  parseReceiptContent(
    input: import("../types/ledger").ScanReceiptInput
  ): Promise<import("../types/ledger").ScannedReceiptDraft> {
    return invoke("parse_receipt_content", { input });
  },

  // ── Personal Finance Power-Ups ───────────────────────────────────────────
  createSplitTransaction(
    input: import("../types/ledger").CreateSplitTransactionInput
  ): Promise<JournalEntry> {
    return invoke("create_split_transaction", { input });
  },

  getBillCalendar(
    year: number,
    month: number
  ): Promise<import("../types/ledger").BillCalendarReport> {
    return invoke("get_bill_calendar", { year, month });
  },

  listInvestmentHoldings(): Promise<
    import("../types/ledger").InvestmentHolding[]
  > {
    return invoke("list_investment_holdings");
  },

  upsertInvestmentHolding(
    input: import("../types/ledger").UpsertInvestmentHoldingInput
  ): Promise<import("../types/ledger").InvestmentHolding> {
    return invoke("upsert_investment_holding", { input });
  },

  deleteInvestmentHolding(id: string): Promise<void> {
    return invoke("delete_investment_holding", { id });
  },

  recordNetWorthSnapshot(
    snapshotDate: string
  ): Promise<import("../types/ledger").NetWorthSnapshot> {
    return invoke("record_net_worth_snapshot", { snapshotDate });
  },

  getNetWorthHistory(
    months = 6
  ): Promise<import("../types/ledger").NetWorthSnapshot[]> {
    return invoke("get_net_worth_history", { months });
  },

  // ── Automated Scheduled Backups & App Update Checker ─────────────────────
  getBackupScheduleConfig(): Promise<
    import("../types/ledger").BackupScheduleConfig
  > {
    return invoke("get_backup_schedule_config");
  },

  saveBackupScheduleConfig(
    input: import("../types/ledger").SaveBackupScheduleInput
  ): Promise<import("../types/ledger").BackupScheduleConfig> {
    return invoke("save_backup_schedule_config", { input });
  },

  runScheduledBackupNow(
    force = false
  ): Promise<import("../types/ledger").ScheduledBackupResult> {
    return invoke("run_scheduled_backup_now", { force });
  },

  checkForAppUpdates(): Promise<import("../types/ledger").AppUpdateStatus> {
    return invoke("check_for_app_updates");
  },

  downloadAndInstallUpdate(
    status: import("../types/ledger").AppUpdateStatus
  ): Promise<import("../types/ledger").UpdateInstallResult> {
    return invoke("download_and_install_update", { status });
  },

  relaunchApp(): Promise<void> {
    return invoke("relaunch_app");
  },

  exitAppForUpdate(): Promise<void> {
    return invoke("exit_app_for_update");
  },

  openExternalUrl(url: string): Promise<void> {
    return invoke("open_external_url", { url });
  },

  // ── Unified Export & Import Center (Internal Archives, QB Roundtrip, XLSX/ZIP, QBO API) ──
  exportCompanyLedgerDbSnapshot(): Promise<string> {
    return invoke("export_company_ledger_db_snapshot");
  },

  exportCompanyLedgerJson(
    filter?: import("../types/ledger").LedgerExportFilter | null
  ): Promise<string> {
    return invoke("export_company_ledger_json", { filter: filter ?? null });
  },

  exportCompanyLedgerEnc(
    password: string,
    filter?: import("../types/ledger").LedgerExportFilter | null
  ): Promise<string> {
    return invoke("export_company_ledger_enc", {
      password,
      filter: filter ?? null,
    });
  },

  previewLedgerArchive(
    content: string,
    password?: string | null
  ): Promise<import("../types/ledger").LedgerArchivePreview> {
    return invoke("preview_ledger_archive", {
      content,
      password: password && password.trim().length > 0 ? password : null,
    });
  },

  importLedgerArchive(
    content: string,
    password: string | null | undefined,
    duplicatePolicy: string
  ): Promise<import("../types/ledger").LedgerArchiveImportResult> {
    return invoke("import_ledger_archive", {
      content,
      password: password && password.trim().length > 0 ? password : null,
      duplicatePolicy,
    });
  },

  exportCompanyQbj(
    scope?: import("../types/ledger").QbExportScope | null
  ): Promise<string> {
    return invoke("export_company_qbj", { scope: scope ?? null });
  },

  exportCompanyIifScoped(
    scope?: import("../types/ledger").QbExportScope | null
  ): Promise<string> {
    return invoke("export_company_iif_scoped", { scope: scope ?? null });
  },

  exportCompanyQbxmlScoped(
    scope?: import("../types/ledger").QbExportScope | null
  ): Promise<string> {
    return invoke("export_company_qbxml_scoped", { scope: scope ?? null });
  },

  exportQboWorkbookXlsx(
    dateFrom?: string | null,
    dateTo?: string | null
  ): Promise<string> {
    return invoke("export_qbo_workbook_xlsx", {
      dateFrom: dateFrom ?? null,
      dateTo: dateTo ?? null,
    });
  },

  exportQboMigrationPackZipScoped(
    dateFrom?: string | null,
    dateTo?: string | null
  ): Promise<string> {
    return invoke("export_qbo_migration_pack_zip_scoped", {
      dateFrom: dateFrom ?? null,
      dateTo: dateTo ?? null,
    });
  },

  analyzeQbImportDuplicates(
    preview: QbImportPreview
  ): Promise<import("../types/ledger").QbDuplicateReport> {
    return invoke("analyze_qb_import_duplicates", { preview });
  },

  commitQbImportWithPolicy(
    preview: QbImportPreview,
    duplicatePolicy: string
  ): Promise<QbImportCommitResult> {
    return invoke("commit_qb_import_with_policy", { preview, duplicatePolicy });
  },

  inspectCsvHeaders(
    content: string
  ): Promise<import("../types/ledger").CsvHeaderInspection> {
    return invoke("inspect_csv_headers", { content });
  },

  previewCsvWithMapping(
    fileName: string,
    content: string,
    mapping: import("../types/ledger").CsvColumnMapping
  ): Promise<QbImportPreview> {
    return invoke("preview_csv_with_mapping", { fileName, content, mapping });
  },

  getQboApiConfig(): Promise<import("../types/ledger").QboApiConfigSummary> {
    return invoke("get_qbo_api_config");
  },

  saveQboApiConfig(
    input: import("../types/ledger").SaveQboApiConfigInput
  ): Promise<import("../types/ledger").QboApiConfigSummary> {
    return invoke("save_qbo_api_config", { input });
  },

  buildQboAuthorizeUrl(
    redirectUri: string,
    stateToken: string
  ): Promise<string> {
    return invoke("build_qbo_authorize_url", { redirectUri, stateToken });
  },

  refreshQboOauthToken(): Promise<
    import("../types/ledger").QboApiConfigSummary
  > {
    return invoke("refresh_qbo_oauth_token");
  },

  pullFromQboApi(): Promise<import("../types/ledger").QboSyncResult> {
    return invoke("pull_from_qbo_api");
  },

  pushToQboApi(
    dateFrom?: string | null,
    dateTo?: string | null
  ): Promise<import("../types/ledger").QboSyncResult> {
    return invoke("push_to_qbo_api", {
      dateFrom: dateFrom ?? null,
      dateTo: dateTo ?? null,
    });
  },

  // ── Multi-Provider LLM Accounting Agent System ──
  getLlmProviderConfig(): Promise<
    import("../types/ledger").LlmProviderConfigSummary
  > {
    return invoke("get_llm_provider_config");
  },

  saveLlmProviderConfig(
    input: import("../types/ledger").SaveLlmProviderConfigInput
  ): Promise<import("../types/ledger").LlmProviderConfigSummary> {
    return invoke("save_llm_provider_config", { input });
  },

  testLlmProviderConnection(): Promise<
    import("../types/ledger").LlmConnectionTestResult
  > {
    return invoke("test_llm_provider_connection");
  },

  listLlmProviderModels(
    input?: ListLlmModelsInput | null
  ): Promise<ListLlmModelsResult> {
    return invoke("list_llm_provider_models", { input: input ?? null });
  },

  executeAgentReadonlyTool(
    toolName: string,
    args: unknown = {}
  ): Promise<unknown> {
    return invoke("execute_agent_readonly_tool", { toolName, args });
  },

  listAgentSessions(): Promise<
    import("../types/ledger").AgentSessionSummary[]
  > {
    return invoke("list_agent_sessions");
  },

  getAgentSessionMessages(
    sessionId: string
  ): Promise<import("../types/ledger").AgentMessageRecord[]> {
    return invoke("get_agent_session_messages", { sessionId });
  },

  runAgentChatTurn(
    input: import("../types/ledger").AgentChatInput
  ): Promise<import("../types/ledger").AgentChatResponse> {
    return invoke("run_agent_chat_turn", { input });
  },

  listAgentProposals(
    statusFilter?: string | null
  ): Promise<import("../types/ledger").AgentProposal[]> {
    return invoke("list_agent_proposals", {
      statusFilter: statusFilter ?? null,
    });
  },

  approveAgentProposal(
    proposalId: string
  ): Promise<import("../types/ledger").AgentProposal> {
    return invoke("approve_agent_proposal", { proposalId });
  },

  rejectAgentProposal(
    proposalId: string,
    reason?: string | null
  ): Promise<import("../types/ledger").AgentProposal> {
    return invoke("reject_agent_proposal", {
      proposalId,
      reason: reason ?? null,
    });
  },

  categorizeBankFeedWithAgent(
    maxItems: number
  ): Promise<import("../types/ledger").AgentProposal[]> {
    return invoke("categorize_bank_feed_with_agent", { maxItems });
  },

  extractReceiptWithVisionLlm(
    fileName: string,
    mimeType: string,
    base64Data: string
  ): Promise<import("../types/ledger").AgentProposal> {
    return invoke("extract_receipt_with_vision_llm", {
      fileName,
      mimeType,
      base64Data,
    });
  },

  runMonthEndAnomalyAudit(
    asOfDate: string
  ): Promise<import("../types/ledger").MonthEndAuditReport> {
    return invoke("run_month_end_anomaly_audit", { asOfDate });
  },

  listAgentPrompts(): Promise<import("../types/ledger").AgentCustomPrompt[]> {
    return invoke("list_agent_prompts");
  },

  saveAgentPrompt(
    input: import("../types/ledger").SaveAgentPromptInput
  ): Promise<import("../types/ledger").AgentCustomPrompt> {
    return invoke("save_agent_prompt", { input });
  },

  deleteAgentPrompt(promptId: string): Promise<void> {
    return invoke("delete_agent_prompt", { promptId });
  },

  // ── Full Payroll Tax Engine, Forms 941/940/W-2/W-3, NACHA ACH, W-9/1099 & Loans ──
  calculatePayrollWithholding(
    input: import("../types/ledger").PayrollCalcInput
  ): Promise<import("../types/ledger").PayrollTaxBreakdown> {
    return invoke("calculate_payroll_withholding", { input });
  },

  runFullPayrollV2(
    input: import("../types/ledger").RunFullPayrollInput
  ): Promise<import("../types/ledger").PayrollTaxRunRecord> {
    return invoke("run_full_payroll_v2", { input });
  },

  listPayrollTaxRuns(
    year?: number | null
  ): Promise<import("../types/ledger").PayrollTaxRunRecord[]> {
    return invoke("list_payroll_tax_runs", { year: year ?? null });
  },

  generateForm941Summary(
    year: number,
    quarter: number
  ): Promise<import("../types/ledger").Form941Summary> {
    return invoke("generate_form_941_summary", { year, quarter });
  },

  generateForm940Summary(
    year: number
  ): Promise<import("../types/ledger").Form940Summary> {
    return invoke("generate_form_940_summary", { year });
  },

  generateW2W3Summaries(
    year: number
  ): Promise<import("../types/ledger").W2W3SummaryReport> {
    return invoke("generate_w2_w3_summaries", { year });
  },

  exportNachaAchFile(
    input: import("../types/ledger").NachaBatchInput
  ): Promise<string> {
    return invoke("export_nacha_ach_file", { input });
  },

  upsertVendorW9(
    input: import("../types/ledger").VendorW9Input
  ): Promise<import("../types/ledger").VendorW9Record> {
    return invoke("upsert_vendor_w9", { input });
  },

  listVendorW9s(): Promise<import("../types/ledger").VendorW9Record[]> {
    return invoke("list_vendor_w9s");
  },

  get1099ComplianceReport(
    year: number
  ): Promise<import("../types/ledger").Compliance1099Report> {
    return invoke("get_1099_compliance_report", { year });
  },

  createLoan(
    input: import("../types/ledger").NewLoanInput
  ): Promise<import("../types/ledger").LoanRecord> {
    return invoke("create_loan", { input });
  },

  listLoans(): Promise<import("../types/ledger").LoanRecord[]> {
    return invoke("list_loans");
  },

  generateAmortizationSchedule(
    loanId: string
  ): Promise<import("../types/ledger").AmortizationRow[]> {
    return invoke("generate_amortization_schedule", { loanId });
  },

  recordLoanPayment(
    input: import("../types/ledger").RecordLoanPaymentInput
  ): Promise<import("../types/ledger").LoanPaymentRecord> {
    return invoke("record_loan_payment", { input });
  },

  // ── QuickZoom, Comparative Reports, Entity Centers, Batch Enter & Client Data Review ──
  getAccountDrilldownTransactions(
    accountId: string,
    dateFrom?: string | null,
    dateTo?: string | null
  ): Promise<import("../types/ledger").QuickZoomDrilldownReport> {
    return invoke("get_account_drilldown_transactions", {
      accountId,
      dateFrom: dateFrom ?? null,
      dateTo: dateTo ?? null,
    });
  },

  getComparativeFinancialReport(
    reportType: string,
    currentFrom: string,
    currentTo: string,
    priorFrom: string,
    priorTo: string
  ): Promise<import("../types/ledger").ComparativeFinancialReport> {
    return invoke("get_comparative_financial_report", {
      reportType,
      currentFrom,
      currentTo,
      priorFrom,
      priorTo,
    });
  },

  listCustomReportTemplates(): Promise<
    import("../types/ledger").CustomReportTemplate[]
  > {
    return invoke("list_custom_report_templates");
  },

  saveCustomReportTemplate(
    input: import("../types/ledger").SaveCustomReportTemplateInput
  ): Promise<import("../types/ledger").CustomReportTemplate> {
    return invoke("save_custom_report_template", { input });
  },

  deleteCustomReportTemplate(id: string): Promise<void> {
    return invoke("delete_custom_report_template", { id });
  },

  getEntityCenterDossier(
    entityType: string,
    entityId: string
  ): Promise<import("../types/ledger").EntityCenterDossier> {
    return invoke("get_entity_center_dossier", { entityType, entityId });
  },

  addEntityCrmNote(
    input: import("../types/ledger").NewEntityCrmNoteInput
  ): Promise<import("../types/ledger").EntityCrmNote> {
    return invoke("add_entity_crm_note", { input });
  },

  toggleEntityTodo(noteId: string, completed: boolean): Promise<void> {
    return invoke("toggle_entity_todo", { noteId, completed });
  },

  deleteEntityCrmNote(noteId: string): Promise<void> {
    return invoke("delete_entity_crm_note", { noteId });
  },

  batchEnterTransactions(
    input: import("../types/ledger").BatchEnterInput
  ): Promise<import("../types/ledger").BatchEnterResult> {
    return invoke("batch_enter_transactions", { input });
  },

  runClientDataReview(
    asOfDate: string
  ): Promise<import("../types/ledger").ClientDataReviewReport> {
    return invoke("run_client_data_review", { asOfDate });
  },

  bulkWriteOffSmallInvoices(
    maxBalanceCents: number,
    writeOffDate: string,
    badDebtAccountId: string
  ): Promise<import("../types/ledger").BulkCleanupResult> {
    return invoke("bulk_write_off_small_invoices", {
      maxBalanceCents,
      writeOffDate,
      badDebtAccountId,
    });
  },

  clearUndepositedFundsBatch(
    depositAccountId: string,
    depositDate: string
  ): Promise<import("../types/ledger").BulkCleanupResult> {
    return invoke("clear_undeposited_funds_batch", {
      depositAccountId,
      depositDate,
    });
  },

  getVoidedDeletedTransactionsReport(
    dateFrom?: string | null,
    dateTo?: string | null
  ): Promise<import("../types/ledger").VoidedDeletedRow[]> {
    return invoke("get_voided_deleted_transactions_report", {
      dateFrom: dateFrom ?? null,
      dateTo: dateTo ?? null,
    });
  },

  // ── Multi-Warehouse Advanced Inventory & Granular RBAC ──
  listWarehouses(): Promise<import("../types/ledger").WarehouseRecord[]> {
    return invoke("list_warehouses");
  },

  upsertWarehouse(
    input: import("../types/ledger").UpsertWarehouseInput
  ): Promise<import("../types/ledger").WarehouseRecord> {
    return invoke("upsert_warehouse", { input });
  },

  setWarehouseItemStock(
    input: import("../types/ledger").SetWarehouseStockInput
  ): Promise<import("../types/ledger").WarehouseStockRow> {
    return invoke("set_warehouse_item_stock", { input });
  },

  getWarehouseStockMatrix(
    costingMethod?: string | null
  ): Promise<import("../types/ledger").WarehouseStockMatrix> {
    return invoke("get_warehouse_stock_matrix", {
      costingMethod: costingMethod ?? null,
    });
  },

  transferInventoryBetweenWarehouses(
    input: import("../types/ledger").WarehouseTransferInput
  ): Promise<import("../types/ledger").WarehouseTransferRecord> {
    return invoke("transfer_inventory_between_warehouses", { input });
  },

  applyLandedCost(
    input: import("../types/ledger").LandedCostInput
  ): Promise<import("../types/ledger").LandedCostRecord> {
    return invoke("apply_landed_cost", { input });
  },

  generateReorderPurchaseOrders(
    vendorId: string,
    poDate: string
  ): Promise<import("../types/ledger").ReorderPoGenerationResult> {
    return invoke("generate_reorder_purchase_orders", { vendorId, poDate });
  },

  listRolePermissions(): Promise<
    import("../types/ledger").RoleModulePermission[]
  > {
    return invoke("list_role_permissions");
  },

  saveRolePermission(
    input: import("../types/ledger").SaveRolePermissionInput
  ): Promise<import("../types/ledger").RoleModulePermission> {
    return invoke("save_role_permission", { input });
  },

  checkRolePermission(
    role: string,
    module: string,
    action: string
  ): Promise<boolean> {
    return invoke("check_role_permission", { role, module, action });
  },

  // ── Pillar 1: LLM Vault, True Streaming & Cancel ──
  listLlmProviderVault(): Promise<
    import("../types/ledger").LlmProviderVaultEntry[]
  > {
    return invoke("list_llm_provider_vault");
  },

  deleteLlmProviderVaultKey(
    provider: string
  ): Promise<import("../types/ledger").LlmProviderVaultEntry[]> {
    return invoke("delete_llm_provider_vault_key", { provider });
  },

  runAgentChatTurnStream(
    input: import("../types/ledger").AgentChatInput,
    requestId: string
  ): Promise<import("../types/ledger").AgentChatResponse> {
    return invoke("run_agent_chat_turn_stream", { input, requestId });
  },

  cancelAgentChatStream(requestId: string): Promise<boolean> {
    return invoke("cancel_agent_chat_stream", { requestId });
  },

  // ── Pillar 2: Tax .TXF Export, CPA Close Binder & Sales Tax / Economic Nexus ──
  exportTaxTxfByForm(
    startDate: string,
    endDate: string,
    taxForm: string
  ): Promise<string> {
    return invoke("export_tax_txf_by_form", { startDate, endDate, taxForm });
  },

  exportCpaCloseBinderZip(
    startDate: string,
    endDate: string
  ): Promise<import("../types/ledger").CpaCloseBinderResult> {
    return invoke("export_cpa_close_binder_zip", { startDate, endDate });
  },

  listSalesTaxJurisdictions(): Promise<
    import("../types/ledger").SalesTaxJurisdiction[]
  > {
    return invoke("list_sales_tax_jurisdictions");
  },

  upsertSalesTaxJurisdiction(
    input: import("../types/ledger").UpsertSalesTaxJurisdictionInput
  ): Promise<import("../types/ledger").SalesTaxJurisdiction> {
    return invoke("upsert_sales_tax_jurisdiction", { input });
  },

  deleteSalesTaxJurisdiction(id: string): Promise<void> {
    return invoke("delete_sales_tax_jurisdiction", { id });
  },

  getSalesTaxNexusReport(
    startDate: string,
    endDate: string
  ): Promise<import("../types/ledger").SalesTaxNexusReport> {
    return invoke("get_sales_tax_nexus_report", { startDate, endDate });
  },

  upsertSalesTaxNexusState(
    input: import("../types/ledger").UpsertSalesTaxNexusStateInput
  ): Promise<import("../types/ledger").SalesTaxNexusStateRow> {
    return invoke("upsert_sales_tax_nexus_state", { input });
  },

  getSalesTaxFilingWorksheet(
    startDate: string,
    endDate: string
  ): Promise<import("../types/ledger").SalesTaxFilingWorksheet> {
    return invoke("get_sales_tax_filing_worksheet", { startDate, endDate });
  },

  // ── Pillar 3: Visual Invoice Designer, Pay-Now Links & Recurring Automation ──
  getInvoiceBrandTemplate(
    formType: string
  ): Promise<import("../types/ledger").InvoiceBrandTemplate> {
    return invoke("get_invoice_brand_template", { formType });
  },

  listInvoiceBrandTemplates(): Promise<
    import("../types/ledger").InvoiceBrandTemplate[]
  > {
    return invoke("list_invoice_brand_templates");
  },

  saveInvoiceBrandTemplate(
    input: import("../types/ledger").InvoiceBrandTemplate
  ): Promise<import("../types/ledger").InvoiceBrandTemplate> {
    return invoke("save_invoice_brand_template", { input });
  },

  getPaymentLinkSettings(): Promise<
    import("../types/ledger").PaymentLinkSettings
  > {
    return invoke("get_payment_link_settings");
  },

  savePaymentLinkSettings(
    input: import("../types/ledger").PaymentLinkSettings
  ): Promise<import("../types/ledger").PaymentLinkSettings> {
    return invoke("save_payment_link_settings", { input });
  },

  buildInvoicePayLink(
    invoiceNumber: string,
    amountCents: number,
    customerName: string,
    customerEmail?: string | null
  ): Promise<import("../types/ledger").ResolvedInvoicePayLink> {
    return invoke("build_invoice_pay_link", {
      invoiceNumber,
      amountCents,
      customerName,
      customerEmail: customerEmail ?? null,
    });
  },

  listRecurringBillingSchedules(): Promise<
    import("../types/ledger").RecurringBillingSchedule[]
  > {
    return invoke("list_recurring_billing_schedules");
  },

  upsertRecurringBillingSchedule(
    input: import("../types/ledger").UpsertRecurringBillingScheduleInput
  ): Promise<import("../types/ledger").RecurringBillingSchedule> {
    return invoke("upsert_recurring_billing_schedule", { input });
  },

  deleteRecurringBillingSchedule(id: string): Promise<void> {
    return invoke("delete_recurring_billing_schedule", { id });
  },

  getAutomationRunnerSettings(): Promise<
    import("../types/ledger").AutomationRunnerSettings
  > {
    return invoke("get_automation_runner_settings");
  },

  saveAutomationRunnerSettings(
    input: import("../types/ledger").AutomationRunnerSettings
  ): Promise<import("../types/ledger").AutomationRunnerSettings> {
    return invoke("save_automation_runner_settings", { input });
  },

  runRecurringBillingBatch(
    asOfDate: string,
    dryRun: boolean
  ): Promise<import("../types/ledger").AutomationBatchRunResult> {
    return invoke("run_recurring_billing_batch", { asOfDate, dryRun });
  },

  runOverdueRemindersBatch(
    asOfDate: string,
    dryRun: boolean
  ): Promise<import("../types/ledger").AutomationBatchRunResult> {
    return invoke("run_overdue_reminders_batch", { asOfDate, dryRun });
  },

  listAutomationRunHistory(
    limit: number
  ): Promise<import("../types/ledger").AutomationRunHistoryEntry[]> {
    return invoke("list_automation_run_history", { limit });
  },

  // ── Pillar 4: Security Vault, Off-Site Encrypted Backups & RBAC Auth Attribution ──
  getSecurityVaultStatus(): Promise<
    import("../types/ledger").SecurityVaultStatus
  > {
    return invoke("get_security_vault_status");
  },

  configureMasterPassphrase(
    passphrase: string,
    idleTimeoutMinutes: number,
    encryptSecretsAtRest: boolean
  ): Promise<import("../types/ledger").SecurityVaultStatus> {
    return invoke("configure_master_passphrase", {
      passphrase,
      idleTimeoutMinutes,
      encryptSecretsAtRest,
    });
  },

  unlockSecurityVault(passphrase: string): Promise<boolean> {
    return invoke("unlock_security_vault", { passphrase });
  },

  lockSecurityVault(): Promise<import("../types/ledger").SecurityVaultStatus> {
    return invoke("lock_security_vault");
  },

  disableMasterPassphrase(
    currentPassphrase: string
  ): Promise<import("../types/ledger").SecurityVaultStatus> {
    return invoke("disable_master_passphrase", { currentPassphrase });
  },

  storeVaultSecret(secretKey: string, plaintext: string): Promise<void> {
    return invoke("store_vault_secret", { secretKey, plaintext });
  },

  readVaultSecret(secretKey: string): Promise<string | null> {
    return invoke("read_vault_secret", { secretKey });
  },

  listOffsiteBackupTargets(): Promise<
    import("../types/ledger").OffsiteBackupTargetSummary[]
  > {
    return invoke("list_offsite_backup_targets");
  },

  upsertOffsiteBackupTarget(
    input: import("../types/ledger").UpsertOffsiteBackupTargetInput
  ): Promise<import("../types/ledger").OffsiteBackupTargetSummary> {
    return invoke("upsert_offsite_backup_target", { input });
  },

  deleteOffsiteBackupTarget(id: string): Promise<void> {
    return invoke("delete_offsite_backup_target", { id });
  },

  listOffsiteBackupRuns(
    limit: number
  ): Promise<import("../types/ledger").OffsiteBackupRunRecord[]> {
    return invoke("list_offsite_backup_runs", { limit });
  },

  runOffsiteEncryptedBackup(
    targetId: string
  ): Promise<import("../types/ledger").OffsiteBackupRunRecord> {
    return invoke("run_offsite_encrypted_backup", { targetId });
  },

  restoreFromOffsiteBackupFile(
    filePath: string,
    passphrase: string
  ): Promise<import("../types/ledger").LedgerArchiveImportResult> {
    return invoke("restore_from_offsite_backup_file", { filePath, passphrase });
  },

  setAppUserPassword(userId: string, password: string): Promise<void> {
    return invoke("set_app_user_password", { userId, password });
  },

  signInAppUser(
    username: string,
    password: string
  ): Promise<import("../types/ledger").ActiveUserSession> {
    return invoke("sign_in_app_user", { username, password });
  },

  signOutAppUser(): Promise<void> {
    return invoke("sign_out_app_user");
  },

  getActiveAppUser(): Promise<
    import("../types/ledger").ActiveUserSession | null
  > {
    return invoke("get_active_app_user");
  },

  checkActiveUserPermission(module: string, action: string): Promise<boolean> {
    return invoke("check_active_user_permission", { module, action });
  },

  listAuditLogWithActors(
    limit: number
  ): Promise<import("../types/ledger").AttributedAuditLogEntry[]> {
    return invoke("list_audit_log_with_actors", { limit });
  },

  // ── Pillar 5: Global Command Palette, Receipt Auto-Match, Envelopes, Subscriptions & FIRE ──
  globalPaletteSearch(
    query: string,
    limit: number
  ): Promise<import("../types/ledger").PaletteSearchResult[]> {
    return invoke("global_palette_search", { query, limit });
  },

  findReceiptBankFeedMatches(
    dateToleranceDays: number,
    amountToleranceCents: number
  ): Promise<import("../types/ledger").ReceiptBankFeedMatch[]> {
    return invoke("find_receipt_bank_feed_matches", {
      dateToleranceDays,
      amountToleranceCents,
    });
  },

  confirmReceiptBankMatch(
    attachmentId: string,
    bankFeedItemId: string
  ): Promise<import("../types/ledger").ReceiptMatchConfirmResult> {
    return invoke("confirm_receipt_bank_match", {
      attachmentId,
      bankFeedItemId,
    });
  },

  getEnvelopeBudgetMonth(
    monthYm: string
  ): Promise<import("../types/ledger").EnvelopeBudgetMonthReport> {
    return invoke("get_envelope_budget_month", { monthYm });
  },

  upsertBudgetEnvelope(
    input: import("../types/ledger").UpsertBudgetEnvelopeInput
  ): Promise<import("../types/ledger").BudgetEnvelopeSummary> {
    return invoke("upsert_budget_envelope", { input });
  },

  deleteBudgetEnvelope(id: string): Promise<void> {
    return invoke("delete_budget_envelope", { id });
  },

  assignEnvelopeFunds(
    envelopeId: string,
    monthYm: string,
    assignedCents: number
  ): Promise<import("../types/ledger").EnvelopeBudgetMonthReport> {
    return invoke("assign_envelope_funds", {
      envelopeId,
      monthYm,
      assignedCents,
    });
  },

  moveEnvelopeFunds(
    fromEnvelopeId: string,
    toEnvelopeId: string,
    monthYm: string,
    amountCents: number
  ): Promise<import("../types/ledger").EnvelopeBudgetMonthReport> {
    return invoke("move_envelope_funds", {
      fromEnvelopeId,
      toEnvelopeId,
      monthYm,
      amountCents,
    });
  },

  detectRecurringSubscriptions(
    lookbackDays: number
  ): Promise<import("../types/ledger").SubscriptionAuditReport> {
    return invoke("detect_recurring_subscriptions", { lookbackDays });
  },

  simulateFireProjection(
    input: import("../types/ledger").FireSimulationInput
  ): Promise<import("../types/ledger").FireSimulationResult> {
    return invoke("simulate_fire_projection", { input });
  },

  // ── Area 1: Accounting Workflows (Credit Cards, NSF, Amortization, Batch Invoicing, Consolidation) ──

  recordCreditCardTxn(input: import("../types/ledger").NewCreditCardTxnInput): Promise<import("../types/ledger").CreditCardTxnRecord> {
    return invoke("record_credit_card_txn", { input });
  },

  listCreditCardTxns(cardAccountId: string | null, limit: number): Promise<import("../types/ledger").CreditCardTxnRecord[]> {
    return invoke("list_credit_card_txns", { cardAccountId: cardAccountId ?? null, limit });
  },

  reconcileCreditCardAndPay(input: import("../types/ledger").ReconcileCreditCardPayInput): Promise<import("../types/ledger").ReconcileCreditCardResult> {
    return invoke("reconcile_credit_card_and_pay", { input });
  },

  recordBouncedCheckNsf(input: import("../types/ledger").RecordBouncedCheckNsfInput): Promise<import("../types/ledger").BouncedCheckNsfRecord> {
    return invoke("record_bounced_check_nsf", { input });
  },

  listBouncedChecks(limit: number): Promise<import("../types/ledger").BouncedCheckNsfRecord[]> {
    return invoke("list_bounced_checks", { limit });
  },

  createAmortizationSchedule(input: import("../types/ledger").CreateAmortizationScheduleInput): Promise<import("../types/ledger").AmortizationScheduleRecord> {
    return invoke("create_amortization_schedule", { input });
  },

  listAmortizationSchedules(): Promise<import("../types/ledger").AmortizationScheduleRecord[]> {
    return invoke("list_amortization_schedules");
  },

  previewAmortizationSchedule(scheduleId: string): Promise<import("../types/ledger").AmortizationPeriodPreview[]> {
    return invoke("preview_amortization_schedule", { scheduleId });
  },

  postDueAmortizationAndDepreciation(asOfDate: string, includeFixedAssets: boolean, dryRun: boolean): Promise<import("../types/ledger").AmortizationBatchPostResult> {
    return invoke("post_due_amortization_and_depreciation", { asOfDate, includeFixedAssets, dryRun });
  },

  runBatchInvoicing(input: import("../types/ledger").BatchInvoicingInput): Promise<import("../types/ledger").BatchInvoicingResult> {
    return invoke("run_batch_invoicing", { input });
  },

  generateConsolidatedFinancials(input: import("../types/ledger").ConsolidatedReportInput): Promise<import("../types/ledger").ConsolidatedFinancialReport> {
    return invoke("generate_consolidated_financials", { input });
  },

  // ── Area 2: Contractor Jobs, Retainers, WIP, Billable Expenses & COI Compliance ──

  recordCustomerRetainer(input: import("../types/ledger").NewCustomerRetainerInput): Promise<import("../types/ledger").CustomerRetainerRecord> {
    return invoke("record_customer_retainer", { input });
  },

  applyRetainerDrawdown(input: import("../types/ledger").RetainerDrawdownInput): Promise<import("../types/ledger").RetainerDrawdownRecord> {
    return invoke("apply_retainer_drawdown", { input });
  },

  listCustomerRetainers(customerId?: string | null): Promise<import("../types/ledger").CustomerRetainerRecord[]> {
    return invoke("list_customer_retainers", { customerId: customerId ?? null });
  },

  getRetainerActivityStatement(retainerId: string): Promise<import("../types/ledger").RetainerActivityStatement> {
    return invoke("get_retainer_activity_statement", { retainerId });
  },

  upsertJobCostBudget(input: import("../types/ledger").UpsertJobCostBudgetInput): Promise<import("../types/ledger").JobCostBudgetRow> {
    return invoke("upsert_job_cost_budget", { input });
  },

  createJobChangeOrder(input: import("../types/ledger").NewJobChangeOrderInput): Promise<import("../types/ledger").JobChangeOrderRecord> {
    return invoke("create_job_change_order", { input });
  },

  listJobChangeOrders(customerJobId?: string | null): Promise<import("../types/ledger").JobChangeOrderRecord[]> {
    return invoke("list_job_change_orders", { customerJobId: customerJobId ?? null });
  },

  getJobEstimatesVsActualsWip(customerJobId: string, asOfDate: string): Promise<import("../types/ledger").JobWipReport> {
    return invoke("get_job_estimates_vs_actuals_wip", { customerJobId, asOfDate });
  },

  recordBillableExpense(input: import("../types/ledger").NewBillableExpenseInput): Promise<import("../types/ledger").BillableExpenseItem> {
    return invoke("record_billable_expense", { input });
  },

  listBillableExpenses(customerJobId: string | null, onlyUnbilled: boolean): Promise<import("../types/ledger").BillableExpenseItem[]> {
    return invoke("list_billable_expenses", { customerJobId: customerJobId ?? null, onlyUnbilled });
  },

  invoiceBillableExpenses(input: import("../types/ledger").InvoiceBillableExpensesInput): Promise<import("../types/ledger").Invoice> {
    return invoke("invoice_billable_expenses", { input });
  },

  upsertVendorComplianceCert(input: import("../types/ledger").UpsertVendorCertInput): Promise<import("../types/ledger").VendorComplianceCert> {
    return invoke("upsert_vendor_compliance_cert", { input });
  },

  deleteVendorComplianceCert(id: string): Promise<void> {
    return invoke("delete_vendor_compliance_cert", { id });
  },

  listVendorComplianceCerts(asOfDate: string, expiringWithinDays: number): Promise<import("../types/ledger").VendorComplianceCert[]> {
    return invoke("list_vendor_compliance_certs", { asOfDate, expiringWithinDays });
  },

  checkVendorCoiWarnings(vendorId: string, asOfDate: string): Promise<string[]> {
    return invoke("check_vendor_coi_warnings", { vendorId, asOfDate });
  },

  // ── Area 3: Inventory Fulfillment (Cycle Counts, Barcodes, Drop-Ship, Backorders, Serials & Recall) ──

  createInventoryCycleCount(warehouseId: string | null, countDate: string, notes: string): Promise<import("../types/ledger").InventoryCycleCountDetail> {
    return invoke("create_inventory_cycle_count", { warehouseId: warehouseId ?? null, countDate, notes });
  },

  listInventoryCycleCounts(): Promise<import("../types/ledger").InventoryCycleCountSummary[]> {
    return invoke("list_inventory_cycle_counts");
  },

  getInventoryCycleCount(countId: string): Promise<import("../types/ledger").InventoryCycleCountDetail> {
    return invoke("get_inventory_cycle_count", { countId });
  },

  updateCycleCountLines(countId: string, lines: import("../types/ledger").UpdateCycleCountLineInput[]): Promise<import("../types/ledger").InventoryCycleCountDetail> {
    return invoke("update_cycle_count_lines", { countId, lines });
  },

  postInventoryCycleCountAdjustment(countId: string, shrinkageAccountId: string): Promise<import("../types/ledger").InventoryCycleCountDetail> {
    return invoke("post_inventory_cycle_count_adjustment", { countId, shrinkageAccountId });
  },

  setItemBarcode(itemId: string, barcodeValue: string, barcodeFormat: string): Promise<import("../types/ledger").ItemBarcodeRecord> {
    return invoke("set_item_barcode", { itemId, barcodeValue, barcodeFormat });
  },

  lookupItemByBarcode(barcodeValue: string): Promise<import("../types/ledger").ItemBarcodeRecord | null> {
    return invoke("lookup_item_by_barcode", { barcodeValue });
  },

  listItemBarcodes(): Promise<import("../types/ledger").ItemBarcodeRecord[]> {
    return invoke("list_item_barcodes");
  },

  createDropShipPoFromSalesOrder(input: import("../types/ledger").CreateDropShipPoInput): Promise<import("../types/ledger").DropShipOrderRecord> {
    return invoke("create_drop_ship_po_from_sales_order", { input });
  },

  listDropShipOrders(): Promise<import("../types/ledger").DropShipOrderRecord[]> {
    return invoke("list_drop_ship_orders");
  },

  getBackorderReport(): Promise<import("../types/ledger").BackorderReport> {
    return invoke("get_backorder_report");
  },

  registerSerialNumbers(input: import("../types/ledger").RegisterSerialNumbersInput): Promise<import("../types/ledger").InventorySerialRecord[]> {
    return invoke("register_serial_numbers", { input });
  },

  assignSerialToSale(serialId: string, customerId: string, invoiceId: string | null, soldDate: string): Promise<import("../types/ledger").InventorySerialRecord> {
    return invoke("assign_serial_to_sale", { serialId, customerId, invoiceId: invoiceId ?? null, soldDate });
  },

  listSerialNumbers(itemId?: string | null, statusFilter?: string | null): Promise<import("../types/ledger").InventorySerialRecord[]> {
    return invoke("list_serial_numbers", { itemId: itemId ?? null, statusFilter: statusFilter ?? null });
  },

  runLotSerialRecallTrace(query: string): Promise<import("../types/ledger").RecallTraceReport> {
    return invoke("run_lot_serial_recall_trace", { query });
  },

  // ── Area 4: Payroll & Time Tracking (Pay Stubs, Timesheets, Benefits, State Tax & Workers Comp) ──

  getEmployeePayStub(payrollRunId: string): Promise<import("../types/ledger").EmployeePayStub> {
    return invoke("get_employee_pay_stub", { payrollRunId });
  },

  listEmployeePayStubs(employeeId: string | null, year: number): Promise<import("../types/ledger").EmployeePayStub[]> {
    return invoke("list_employee_pay_stubs", { employeeId: employeeId ?? null, year });
  },

  getWeeklyTimesheet(employeeId: string, weekStartDate: string): Promise<import("../types/ledger").WeeklyTimesheetReport> {
    return invoke("get_weekly_timesheet", { employeeId, weekStartDate });
  },

  saveWeeklyTimesheetRows(employeeId: string, weekStartDate: string, rows: import("../types/ledger").WeeklyTimesheetRowInput[]): Promise<import("../types/ledger").WeeklyTimesheetReport> {
    return invoke("save_weekly_timesheet_rows", { employeeId, weekStartDate, rows });
  },

  approveAndSyncWeeklyTimesheet(employeeId: string, weekStartDate: string): Promise<import("../types/ledger").WeeklyTimesheetSyncResult> {
    return invoke("approve_and_sync_weekly_timesheet", { employeeId, weekStartDate });
  },

  listEmployeeBenefits(employeeId?: string | null): Promise<import("../types/ledger").EmployeeBenefitDeduction[]> {
    return invoke("list_employee_benefits", { employeeId: employeeId ?? null });
  },

  upsertEmployeeBenefit(input: import("../types/ledger").UpsertEmployeeBenefitInput): Promise<import("../types/ledger").EmployeeBenefitDeduction> {
    return invoke("upsert_employee_benefit", { input });
  },

  deleteEmployeeBenefit(id: string): Promise<void> {
    return invoke("delete_employee_benefit", { id });
  },

  listStatePayrollTaxRates(): Promise<import("../types/ledger").StatePayrollTaxRate[]> {
    return invoke("list_state_payroll_tax_rates");
  },

  upsertStatePayrollTaxRate(input: import("../types/ledger").UpsertStatePayrollTaxRateInput): Promise<import("../types/ledger").StatePayrollTaxRate> {
    return invoke("upsert_state_payroll_tax_rate", { input });
  },

  calculatePayrollBenefitsAndStateTax(employeeId: string, grossCents: number, stateCode: string): Promise<import("../types/ledger").BenefitsAndStateTaxResult> {
    return invoke("calculate_payroll_benefits_and_state_tax", { employeeId, grossCents, stateCode });
  },

  listWorkersCompClasses(): Promise<import("../types/ledger").WorkersCompClass[]> {
    return invoke("list_workers_comp_classes");
  },

  upsertWorkersCompClass(input: import("../types/ledger").UpsertWorkersCompClassInput): Promise<import("../types/ledger").WorkersCompClass> {
    return invoke("upsert_workers_comp_class", { input });
  },

  assignEmployeeWorkersComp(employeeId: string, classCode: string): Promise<void> {
    return invoke("assign_employee_workers_comp", { employeeId, classCode });
  },

  getWorkersCompReport(startDate: string, endDate: string): Promise<import("../types/ledger").WorkersCompReport> {
    return invoke("get_workers_comp_report", { startDate, endDate });
  },

  // ── Area 5: Enterprise Controls (Merge Records, Spend Approvals & Custom Fields) ──

  previewMergeRecords(entityType: string, sourceId: string, targetId: string): Promise<import("../types/ledger").MergeRecordsPreview> {
    return invoke("preview_merge_records", { entityType, sourceId, targetId });
  },

  executeMergeRecords(entityType: string, sourceId: string, targetId: string): Promise<import("../types/ledger").MergeRecordsResult> {
    return invoke("execute_merge_records", { entityType, sourceId, targetId });
  },

  listSpendApprovalRules(): Promise<import("../types/ledger").SpendApprovalRule[]> {
    return invoke("list_spend_approval_rules");
  },

  upsertSpendApprovalRule(input: import("../types/ledger").UpsertSpendApprovalRuleInput): Promise<import("../types/ledger").SpendApprovalRule> {
    return invoke("upsert_spend_approval_rule", { input });
  },

  deleteSpendApprovalRule(id: string): Promise<void> {
    return invoke("delete_spend_approval_rule", { id });
  },

  submitForSpendApproval(input: import("../types/ledger").SubmitSpendApprovalInput): Promise<import("../types/ledger").SpendApprovalRequestRecord> {
    return invoke("submit_for_spend_approval", { input });
  },

  listSpendApprovalRequests(statusFilter?: string | null): Promise<import("../types/ledger").SpendApprovalRequestRecord[]> {
    return invoke("list_spend_approval_requests", { statusFilter: statusFilter ?? null });
  },

  decideSpendApproval(requestId: string, approve: boolean, decisionNote?: string | null): Promise<import("../types/ledger").SpendApprovalRequestRecord> {
    return invoke("decide_spend_approval", { requestId, approve, decisionNote: decisionNote ?? null });
  },

  listCustomFieldDefinitions(appliesTo?: string | null): Promise<import("../types/ledger").CustomFieldDefinition[]> {
    return invoke("list_custom_field_definitions", { appliesTo: appliesTo ?? null });
  },

  upsertCustomFieldDefinition(input: import("../types/ledger").UpsertCustomFieldDefinitionInput): Promise<import("../types/ledger").CustomFieldDefinition> {
    return invoke("upsert_custom_field_definition", { input });
  },

  deleteCustomFieldDefinition(id: string): Promise<void> {
    return invoke("delete_custom_field_definition", { id });
  },

  getEntityCustomFieldValues(entityType: string, entityId: string): Promise<import("../types/ledger").CustomFieldValueEntry[]> {
    return invoke("get_entity_custom_field_values", { entityType, entityId });
  },

  setEntityCustomFieldValues(entityType: string, entityId: string, values: import("../types/ledger").SetCustomFieldValueInput[]): Promise<import("../types/ledger").CustomFieldValueEntry[]> {
    return invoke("set_entity_custom_field_values", { entityType, entityId, values });
  },

  queryCustomFieldReport(definitionId: string): Promise<import("../types/ledger").CustomFieldSummaryReport> {
    return invoke("query_custom_field_report", { definitionId });
  },
};
