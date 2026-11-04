import { invoke } from "@tauri-apps/api/core";
import {
  AcceptBankFeedItemInput,
  AccountRegisterReport,
  AccountWithBalance,
  AccountingBasis,
  AccountingClass,
  ApAgingReport,
  ArAgingReport,
  AuditLogEntry,
  BalanceSheetReport,
  BankDeposit,
  BankFeedItem,
  BankFeedRule,
  BankReconciliationRecord,
  CashFlowReport,
  CatalogItem,
  CompanyFileEntry,
  CompanyMetadata,
  CompanyStatusResponse,
  ConvertTimeToInvoiceInput,
  CreditMemo,
  Customer,
  CustomerPayment,
  DirectDisbursement,
  Estimate,
  ExecuteYearEndCloseInput,
  FinishReconciliationInput,
  FundsTransferRecord,
  GeneralLedgerReport,
  GlobalFindResultRow,
  ImportBankFeedInput,
  InitCompanyInput,
  InventoryAdjustmentRecord,
  InventoryValuationReport,
  Invoice,
  JobProfitabilityReport,
  JournalEntry,
  MemorizedTransaction,
  NewAccountInput,
  NewBankDepositInput,
  NewBankFeedRuleInput,
  NewCatalogItemInput,
  NewCreditMemoInput,
  NewCustomerInput,
  NewCustomerPaymentInput,
  NewDirectDisbursementInput,
  NewEstimateInput,
  NewFundsTransferInput,
  NewInventoryAdjustmentInput,
  NewInvoiceInput,
  NewJournalEntryInput,
  NewMemorizedTransactionInput,
  NewPurchaseOrderInput,
  NewSalesReceiptInput,
  NewSalesTaxCodeInput,
  NewTimeActivityInput,
  NewVendorBillInput,
  NewVendorBillPaymentInput,
  NewVendorCreditInput,
  NewVendorInput,
  PaySalesTaxInput,
  ProfitAndLossByClassReport,
  ProfitAndLossReport,
  PurchaseOrder,
  QbImportCommitResult,
  QbImportPreview,
  ReconciliationWorkspace,
  ReportEngine,
  SalesReceipt,
  SalesTaxCode,
  SalesTaxLiabilityReport,
  SalesTaxRemittanceRecord,
  SampleQbFileResponse,
  TimeActivityEntry,
  TrialBalanceReport,
  UpdateAccountInput,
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
    fileSlug?: string
  ): Promise<CompanyStatusResponse> {
    return invoke("create_new_company_file", {
      fileSlug: fileSlug ?? null,
      input,
    });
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
};
