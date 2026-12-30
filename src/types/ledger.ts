export type NormalBalance = "Debit" | "Credit";

export type AccountType =
  | "Asset"
  | "Liability"
  | "Equity"
  | "Revenue"
  | "Expense";

export type AccountSubtype =
  | "Bank"
  | "AccountsReceivable"
  | "OtherCurrentAsset"
  | "Inventory"
  | "FixedAsset"
  | "OtherAsset"
  | "AccountsPayable"
  | "CreditCard"
  | "OtherCurrentLiability"
  | "LongTermLiability"
  | "OwnersEquity"
  | "RetainedEarnings"
  | "OpeningBalanceEquity"
  | "Income"
  | "OtherIncome"
  | "CostOfGoodsSold"
  | "Expense"
  | "OtherExpense";

export type EntryStatus = "Draft" | "Posted" | "Voided";

export type ReportEngine = "Sqlite" | "DuckDb";

export type AccountingBasis = "Accrual" | "Cash";

export type ChartTemplate =
  | "ServiceBusiness"
  | "RetailBusiness"
  | "PersonalFinance"
  | "Blank";

export type WorkspaceViewMode = "BUSINESS" | "PERSONAL";

export interface CompanyMetadata {
  id: string;
  name: string;
  legal_name: string;
  currency_code: string;
  fiscal_year_start_month: number;
  closing_date: string | null;
  created_at: string;
}

export interface CompanyStatusResponse {
  db_path: string;
  company: CompanyMetadata;
}

export interface CompanyFileEntry {
  db_path: string;
  file_name: string;
  file_size_bytes: number;
  last_modified: string;
  company: CompanyMetadata;
  is_active: boolean;
}

export interface InitCompanyInput {
  name: string;
  legal_name: string;
  currency_code: string;
  fiscal_year_start_month: number;
  template: ChartTemplate;
  seed_sample_data: boolean;
}

export interface Account {
  id: string;
  code: string;
  name: string;
  account_type: AccountType;
  account_subtype: AccountSubtype;
  normal_balance: NormalBalance;
  parent_id: string | null;
  description: string;
  is_active: boolean;
  is_system: boolean;
  opening_balance_cents: number;
  created_at: string;
}

export interface AccountWithBalance {
  account: Account;
  total_debit_cents: number;
  total_credit_cents: number;
  balance_cents: number;
}

export interface NewAccountInput {
  code: string;
  name: string;
  account_subtype: AccountSubtype;
  parent_id: string | null;
  description: string;
  opening_balance_cents: number;
  opening_balance_date: string | null;
}

export interface UpdateAccountInput {
  id: string;
  code: string;
  name: string;
  account_subtype: AccountSubtype;
  parent_id: string | null;
  description: string;
  is_active: boolean;
}

export interface JournalLine {
  id: string;
  journal_entry_id: string;
  line_number: number;
  account_id: string;
  account_code: string;
  account_name: string;
  description: string;
  debit_cents: number;
  credit_cents: number;
}

export interface JournalEntry {
  id: string;
  entry_number: string;
  entry_date: string;
  memo: string;
  status: EntryStatus;
  source_type: string;
  source_id: string | null;
  reversed_by_id: string | null;
  created_at: string;
  posted_at: string | null;
  lines: JournalLine[];
  total_debit_cents: number;
  total_credit_cents: number;
}

export interface NewJournalLineInput {
  account_id: string;
  description: string;
  debit_cents: number;
  credit_cents: number;
}

export interface NewJournalEntryInput {
  entry_number: string | null;
  entry_date: string;
  memo: string;
  post_immediately: boolean;
  source_type: string | null;
  lines: NewJournalLineInput[];
}

export interface RegisterEntryRow {
  line_id: string;
  journal_entry_id: string;
  entry_number: string;
  entry_date: string;
  memo: string;
  line_description: string;
  split_account_summary: string;
  debit_cents: number;
  credit_cents: number;
  signed_change_cents: number;
  running_balance_cents: number;
  cleared_status?: string; // "UNCLEARED" | "CLEARED" | "RECONCILED"
}

export interface AccountRegisterReport {
  account: AccountWithBalance;
  opening_balance_cents: number;
  rows: RegisterEntryRow[];
  ending_balance_cents: number;
}

export interface TrialBalanceRow {
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: AccountType;
  account_subtype: AccountSubtype;
  normal_balance: NormalBalance;
  raw_debit_cents: number;
  raw_credit_cents: number;
  debit_balance_cents: number;
  credit_balance_cents: number;
}

export interface TrialBalanceReport {
  engine: ReportEngine;
  as_of_date: string;
  execution_time_us: number;
  rows: TrialBalanceRow[];
  total_debit_cents: number;
  total_credit_cents: number;
  is_balanced: boolean;
}

export interface GeneralLedgerAccountSection {
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: AccountType;
  normal_balance: NormalBalance;
  opening_balance_cents: number;
  lines: RegisterEntryRow[];
  total_debit_cents: number;
  total_credit_cents: number;
  ending_balance_cents: number;
}

export interface GeneralLedgerReport {
  engine: ReportEngine;
  start_date: string;
  end_date: string;
  execution_time_us: number;
  sections: GeneralLedgerAccountSection[];
  grand_total_debit_cents: number;
  grand_total_credit_cents: number;
}

export interface AuditLogEntry {
  id: string;
  event_type: string;
  entity_type: string;
  entity_id: string;
  summary: string;
  created_at: string;
}

export interface StatementAccountRow {
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: AccountType;
  account_subtype: AccountSubtype;
  parent_id: string | null;
  amount_cents: number;
  pct_of_income_bps: number;
}

export interface ProfitAndLossReport {
  engine: ReportEngine;
  basis: AccountingBasis;
  start_date: string;
  end_date: string;
  execution_time_us: number;
  income_rows: StatementAccountRow[];
  total_income_cents: number;
  cogs_rows: StatementAccountRow[];
  total_cogs_cents: number;
  gross_profit_cents: number;
  expense_rows: StatementAccountRow[];
  total_expense_cents: number;
  net_ordinary_income_cents: number;
  other_income_rows: StatementAccountRow[];
  total_other_income_cents: number;
  other_expense_rows: StatementAccountRow[];
  total_other_expense_cents: number;
  net_other_income_cents: number;
  net_income_cents: number;
}

export interface BalanceSheetReport {
  engine: ReportEngine;
  basis: AccountingBasis;
  as_of_date: string;
  execution_time_us: number;
  current_asset_rows: StatementAccountRow[];
  total_current_assets_cents: number;
  fixed_asset_rows: StatementAccountRow[];
  total_fixed_assets_cents: number;
  other_asset_rows: StatementAccountRow[];
  total_other_assets_cents: number;
  total_assets_cents: number;
  current_liability_rows: StatementAccountRow[];
  total_current_liabilities_cents: number;
  long_term_liability_rows: StatementAccountRow[];
  total_long_term_liabilities_cents: number;
  total_liabilities_cents: number;
  equity_rows: StatementAccountRow[];
  prior_retained_earnings_cents: number;
  net_income_ytd_cents: number;
  total_equity_cents: number;
  total_liabilities_and_equity_cents: number;
  is_balanced: boolean;
}

export interface CashFlowReport {
  engine: ReportEngine;
  start_date: string;
  end_date: string;
  execution_time_us: number;
  net_income_cents: number;
  operating_adjustments: StatementAccountRow[];
  net_cash_from_operating_cents: number;
  investing_activities: StatementAccountRow[];
  net_cash_from_investing_cents: number;
  financing_activities: StatementAccountRow[];
  net_cash_from_financing_cents: number;
  net_cash_change_cents: number;
  beginning_cash_cents: number;
  ending_cash_cents: number;
}

export interface Customer {
  id: string;
  name: string;
  company_name: string;
  parent_id: string | null;
  email: string;
  phone: string;
  billing_address: string;
  terms: string;
  credit_limit_cents: number;
  is_active: boolean;
  created_at: string;
}

export interface Vendor {
  id: string;
  name: string;
  company_name: string;
  email: string;
  phone: string;
  address: string;
  terms: string;
  tax_id: string;
  is_1099_eligible: boolean;
  default_expense_account_id: string | null;
  is_active: boolean;
  created_at: string;
}

export interface CatalogItem {
  id: string;
  name: string;
  item_type: string;
  description: string;
  sales_price_cents: number;
  purchase_cost_cents: number;
  income_account_id: string | null;
  expense_account_id: string | null;
  asset_account_id: string | null;
  quantity_on_hand: number;
  reorder_point: number;
  average_cost_cents: number;
  is_taxable: boolean;
  is_active: boolean;
  created_at: string;
}

export interface AccountingClass {
  id: string;
  name: string;
  parent_id: string | null;
  is_active: boolean;
  created_at: string;
}

export interface StagedQbAccount {
  code: string;
  name: string;
  subtype: AccountSubtype;
  account_type: AccountType;
  normal_balance: NormalBalance;
  description: string;
  opening_balance_cents: number;
  exists_in_ledger: boolean;
}

export interface StagedQbEntity {
  entity_kind: string;
  name: string;
  company_name: string;
  details: string;
}

export interface StagedQbLine {
  account_code: string;
  account_name: string;
  description: string;
  entity_name: string | null;
  class_name: string | null;
  debit_cents: number;
  credit_cents: number;
}

export interface StagedQbTransaction {
  entry_number: string;
  entry_date: string;
  trns_type: string;
  memo: string;
  lines: StagedQbLine[];
  total_debit_cents: number;
  total_credit_cents: number;
  is_balanced: boolean;
}

export interface QbImportPreview {
  file_name: string;
  detected_format: string;
  accounts: StagedQbAccount[];
  entities: StagedQbEntity[];
  transactions: StagedQbTransaction[];
  total_debit_cents: number;
  total_credit_cents: number;
  trial_balance_discrepancy_cents: number;
  is_balanced: boolean;
  warnings: string[];
  is_encrypted?: boolean;
  encryption_status?: string; // "NONE" | "UNLOCKED" | "PASSWORD_REQUIRED" | "INVALID_PASSWORD"
  encryption_cipher?: string | null;
}

export interface QbImportCommitResult {
  imported_accounts: number;
  imported_entities: number;
  imported_transactions: number;
  trial_balance_total_debits_cents: number;
  trial_balance_total_credits_cents: number;
  is_trial_balance_verified: boolean;
}

export interface SampleQbFileResponse {
  file_name: string;
  content: string;
}

export type InvoiceStatus = "Draft" | "Open" | "Partial" | "Paid" | "Voided";

export interface InvoiceLine {
  id: string;
  invoice_id: string;
  line_number: number;
  item_id: string | null;
  item_name: string;
  description: string;
  quantity_hundredths: number;
  unit_price_cents: number;
  amount_cents: number;
  income_account_id: string;
  income_account_code: string;
  income_account_name: string;
  class_name: string | null;
  is_taxable: boolean;
}

export interface Invoice {
  id: string;
  invoice_number: string;
  customer_id: string;
  customer_name: string;
  invoice_date: string;
  due_date: string;
  terms: string;
  status: InvoiceStatus;
  ar_account_id: string;
  memo: string;
  customer_message: string;
  subtotal_cents: number;
  tax_rate_bps: number;
  tax_cents: number;
  total_cents: number;
  amount_paid_cents: number;
  balance_due_cents: number;
  journal_entry_id: string | null;
  created_at: string;
  lines: InvoiceLine[];
}

export interface NewInvoiceLineInput {
  item_id: string | null;
  item_name: string;
  description: string;
  quantity_hundredths: number;
  unit_price_cents: number;
  amount_cents: number;
  income_account_id: string | null;
  class_name: string | null;
  is_taxable: boolean;
}

export interface NewInvoiceInput {
  invoice_number: string | null;
  customer_id: string;
  invoice_date: string;
  due_date: string;
  terms: string;
  ar_account_id: string | null;
  memo: string;
  customer_message: string;
  tax_rate_bps: number;
  post_immediately: boolean;
  lines: NewInvoiceLineInput[];
}

export interface PaymentAllocation {
  id: string;
  payment_id: string;
  invoice_id: string;
  invoice_number: string;
  amount_cents: number;
}

export interface CustomerPayment {
  id: string;
  payment_number: string;
  customer_id: string;
  customer_name: string;
  payment_date: string;
  payment_method: string;
  reference_number: string;
  deposit_to_account_id: string;
  deposit_to_account_name: string;
  total_amount_cents: number;
  memo: string;
  journal_entry_id: string;
  bank_deposit_id: string | null;
  created_at: string;
  allocations: PaymentAllocation[];
}

export interface NewPaymentAllocationInput {
  invoice_id: string;
  amount_cents: number;
}

export interface NewCustomerPaymentInput {
  customer_id: string;
  payment_date: string;
  payment_method: string;
  reference_number: string;
  deposit_to_account_id: string | null;
  memo: string;
  allocations: NewPaymentAllocationInput[];
}

export interface BankDeposit {
  id: string;
  deposit_number: string;
  deposit_date: string;
  bank_account_id: string;
  bank_account_name: string;
  memo: string;
  gross_deposit_cents: number;
  fee_account_id: string | null;
  fee_cents: number;
  net_deposit_cents: number;
  journal_entry_id: string;
  payment_ids: string[];
  created_at: string;
}

export interface NewBankDepositInput {
  deposit_date: string;
  bank_account_id: string;
  memo: string;
  payment_ids: string[];
  fee_account_id: string | null;
  fee_cents: number;
}

export interface NewCustomerInput {
  name: string;
  company_name: string;
  parent_id: string | null;
  email: string;
  phone: string;
  billing_address: string;
  terms: string;
  credit_limit_cents: number;
}

export interface NewCatalogItemInput {
  id?: string | null;
  name: string;
  item_type: string;
  description: string;
  sales_price_cents: number;
  purchase_cost_cents: number;
  income_account_id: string | null;
  expense_account_id: string | null;
  asset_account_id?: string | null;
  quantity_on_hand?: number | null;
  reorder_point?: number | null;
  is_taxable: boolean;
}

export interface ArAgingInvoiceRow {
  invoice_id: string;
  invoice_number: string;
  customer_id: string;
  customer_name: string;
  invoice_date: string;
  due_date: string;
  days_past_due: number;
  bucket: string;
  total_cents: number;
  balance_due_cents: number;
}

export interface ArAgingCustomerRow {
  customer_id: string;
  customer_name: string;
  current_cents: number;
  days_1_30_cents: number;
  days_31_60_cents: number;
  days_61_90_cents: number;
  over_90_cents: number;
  total_balance_cents: number;
}

export interface ArAgingReport {
  engine: ReportEngine;
  as_of_date: string;
  execution_time_us: number;
  customer_rows: ArAgingCustomerRow[];
  invoice_rows: ArAgingInvoiceRow[];
  total_current_cents: number;
  total_1_30_cents: number;
  total_31_60_cents: number;
  total_61_90_cents: number;
  total_over_90_cents: number;
  grand_total_cents: number;
}

export type BillStatus = "Draft" | "Open" | "Partial" | "Paid" | "Voided";

export interface VendorBillLine {
  id: string;
  bill_id: string;
  line_number: number;
  expense_account_id: string;
  expense_account_code: string;
  expense_account_name: string;
  item_id: string | null;
  item_name: string | null;
  description: string;
  amount_cents: number;
  customer_job_id: string | null;
  customer_job_name: string | null;
  is_billable: boolean;
  class_name: string | null;
}

export interface VendorBill {
  id: string;
  bill_number: string;
  vendor_id: string;
  vendor_name: string;
  ref_no: string;
  bill_date: string;
  due_date: string;
  terms: string;
  status: BillStatus;
  ap_account_id: string;
  memo: string;
  total_cents: number;
  amount_paid_cents: number;
  balance_due_cents: number;
  journal_entry_id: string | null;
  created_at: string;
  lines: VendorBillLine[];
}

export interface NewVendorBillLineInput {
  expense_account_id: string;
  item_id: string | null;
  item_name: string | null;
  description: string;
  amount_cents: number;
  customer_job_id: string | null;
  is_billable: boolean;
  class_name: string | null;
}

export interface NewVendorBillInput {
  bill_number: string | null;
  vendor_id: string;
  ref_no: string;
  bill_date: string;
  due_date: string;
  terms: string;
  ap_account_id: string | null;
  memo: string;
  lines: NewVendorBillLineInput[];
}

export interface BillPaymentAllocation {
  id: string;
  bill_payment_id: string;
  bill_id: string;
  bill_number: string;
  vendor_name: string;
  applied_cents: number;
}

export interface VendorBillPayment {
  id: string;
  payment_number: string;
  payment_date: string;
  payment_account_id: string;
  payment_account_name: string;
  payment_method: string;
  reference_number: string;
  memo: string;
  total_amount_cents: number;
  journal_entry_id: string;
  created_at: string;
  allocations: BillPaymentAllocation[];
}

export interface NewBillPaymentAllocationInput {
  bill_id: string;
  applied_cents: number;
}

export interface NewVendorBillPaymentInput {
  payment_date: string;
  payment_account_id: string;
  payment_method: string;
  reference_number: string;
  memo: string;
  allocations: NewBillPaymentAllocationInput[];
}

export interface DirectDisbursementLine {
  id: string;
  disbursement_id: string;
  line_number: number;
  expense_account_id: string;
  expense_account_code: string;
  expense_account_name: string;
  description: string;
  amount_cents: number;
  customer_job_id: string | null;
  customer_job_name: string | null;
  is_billable: boolean;
  class_name: string | null;
}

export interface DirectDisbursement {
  id: string;
  disbursement_type: string; // "CHECK" | "CREDIT_CARD"
  doc_number: string;
  disbursement_date: string;
  payment_account_id: string;
  payment_account_code: string;
  payment_account_name: string;
  vendor_id: string | null;
  payee_name: string;
  memo: string;
  total_cents: number;
  journal_entry_id: string;
  created_at: string;
  lines: DirectDisbursementLine[];
}

export interface NewDirectDisbursementLineInput {
  expense_account_id: string;
  description: string;
  amount_cents: number;
  customer_job_id: string | null;
  is_billable: boolean;
  class_name: string | null;
}

export interface NewDirectDisbursementInput {
  disbursement_type: string;
  doc_number: string | null;
  disbursement_date: string;
  payment_account_id: string;
  vendor_id: string | null;
  payee_name: string;
  memo: string;
  lines: NewDirectDisbursementLineInput[];
}

export interface NewVendorInput {
  name: string;
  company_name: string;
  email: string;
  phone: string;
  address: string;
  terms: string;
  tax_id: string;
  is_1099_eligible: boolean;
}

export interface ApAgingBillRow {
  bill_id: string;
  bill_number: string;
  vendor_id: string;
  vendor_name: string;
  ref_no: string;
  bill_date: string;
  due_date: string;
  days_past_due: number;
  bucket: string;
  total_cents: number;
  balance_due_cents: number;
}

export interface ApAgingVendorRow {
  vendor_id: string;
  vendor_name: string;
  current_cents: number;
  days_1_30_cents: number;
  days_31_60_cents: number;
  days_61_90_cents: number;
  over_90_cents: number;
  total_balance_cents: number;
}

export interface ApAgingReport {
  engine: ReportEngine;
  as_of_date: string;
  execution_time_us: number;
  vendor_rows: ApAgingVendorRow[];
  bill_rows: ApAgingBillRow[];
  total_current_cents: number;
  total_1_30_cents: number;
  total_31_60_cents: number;
  total_61_90_cents: number;
  total_over_90_cents: number;
  grand_total_cents: number;
}

export interface Vendor1099Row {
  vendor_id: string;
  vendor_name: string;
  company_name: string;
  tax_id: string;
  is_1099_eligible: boolean;
  bill_payments_cents: number;
  direct_checks_cents: number;
  total_1099_payments_cents: number;
  meets_threshold: boolean;
}

export interface Vendor1099Report {
  start_date: string;
  end_date: string;
  threshold_cents: number;
  rows: Vendor1099Row[];
  total_1099_disbursed_cents: number;
  reportable_vendor_count: number;
}

export interface BankFeedRule {
  id: string;
  rule_name: string;
  match_text: string;
  direction: string; // "ANY" | "INFLOW" | "OUTFLOW"
  assign_payee: string;
  target_account_id: string;
  target_account_code: string;
  target_account_name: string;
  class_name: string | null;
  auto_clear: boolean;
  priority: number;
  is_active: boolean;
  created_at: string;
}

export interface NewBankFeedRuleInput {
  rule_name: string;
  match_text: string;
  direction: string;
  assign_payee: string;
  target_account_id: string;
  class_name: string | null;
  auto_clear: boolean;
  priority: number;
}

export interface BankFeedItem {
  id: string;
  bank_account_id: string;
  bank_account_code: string;
  bank_account_name: string;
  fit_id: string;
  posted_date: string;
  payee_name: string;
  memo: string;
  amount_cents: number;
  trn_type: string;
  status: string; // "FOR_REVIEW" | "MATCHED" | "ADDED" | "EXCLUDED"
  matched_journal_entry_id: string | null;
  matched_entry_number: string | null;
  matched_line_id: string | null;
  suggested_rule_id: string | null;
  suggested_rule_name: string | null;
  suggested_payee: string | null;
  suggested_account_id: string | null;
  suggested_account_code: string | null;
  suggested_account_name: string | null;
  suggested_class_name: string | null;
  created_at: string;
}

export interface ImportBankFeedInput {
  bank_account_id: string;
  file_name: string;
  content: string;
}

export interface AcceptBankFeedItemInput {
  feed_item_id: string;
  action: string; // "MATCH_EXISTING" | "ADD_NEW" | "EXCLUDE"
  target_account_id: string | null;
  payee_name: string | null;
  memo: string | null;
  class_name: string | null;
  matched_journal_entry_id: string | null;
}

export interface ReconciliationCandidateLine {
  line_id: string;
  journal_entry_id: string;
  entry_number: string;
  entry_date: string;
  source_type: string;
  memo: string;
  line_description: string;
  debit_cents: number;
  credit_cents: number;
  is_outflow: boolean;
  amount_cents: number;
  cleared_status: string; // "UNCLEARED" | "CLEARED" | "RECONCILED"
}

export interface ReconciliationWorkspace {
  account_id: string;
  account_code: string;
  account_name: string;
  account_subtype: AccountSubtype;
  statement_date: string;
  beginning_balance_cents: number;
  reconciled_count: number;
  outflows: ReconciliationCandidateLine[];
  inflows: ReconciliationCandidateLine[];
  cleared_outflows_count: number;
  cleared_outflows_cents: number;
  cleared_inflows_count: number;
  cleared_inflows_cents: number;
  cleared_balance_cents: number;
  register_ending_balance_cents: number;
}

export interface FinishReconciliationInput {
  account_id: string;
  statement_date: string;
  statement_ending_balance_cents: number;
  cleared_line_ids: string[];
  service_charge_cents: number;
  service_charge_date: string | null;
  service_charge_account_id: string | null;
  interest_earned_cents: number;
  interest_earned_date: string | null;
  interest_earned_account_id: string | null;
}

export interface BankReconciliationRecord {
  id: string;
  account_id: string;
  account_code: string;
  account_name: string;
  statement_date: string;
  beginning_balance_cents: number;
  ending_balance_cents: number;
  cleared_inflows_count: number;
  cleared_inflows_cents: number;
  cleared_outflows_count: number;
  cleared_outflows_cents: number;
  service_charge_cents: number;
  interest_earned_cents: number;
  reconciled_at: string;
}

export interface FundsTransferRecord {
  id: string;
  transfer_number: string;
  transfer_date: string;
  from_account_id: string;
  from_account_code: string;
  from_account_name: string;
  to_account_id: string;
  to_account_code: string;
  to_account_name: string;
  amount_cents: number;
  memo: string;
  journal_entry_id: string;
  created_at: string;
}

export interface NewFundsTransferInput {
  transfer_date: string;
  from_account_id: string;
  to_account_id: string;
  amount_cents: number;
  memo: string;
}

export const ACCOUNT_SUBTYPE_OPTIONS: {
  subtype: AccountSubtype;
  label: string;
  type: AccountType;
  normalBalance: NormalBalance;
}[] = [
  // Assets
  { subtype: "Bank", label: "Bank / Cash", type: "Asset", normalBalance: "Debit" },
  {
    subtype: "AccountsReceivable",
    label: "Accounts Receivable (A/R)",
    type: "Asset",
    normalBalance: "Debit",
  },
  {
    subtype: "OtherCurrentAsset",
    label: "Other Current Asset",
    type: "Asset",
    normalBalance: "Debit",
  },
  { subtype: "Inventory", label: "Inventory Asset", type: "Asset", normalBalance: "Debit" },
  {
    subtype: "FixedAsset",
    label: "Fixed Asset (Property & Equipment)",
    type: "Asset",
    normalBalance: "Debit",
  },
  { subtype: "OtherAsset", label: "Other Asset", type: "Asset", normalBalance: "Debit" },
  // Liabilities
  {
    subtype: "AccountsPayable",
    label: "Accounts Payable (A/P)",
    type: "Liability",
    normalBalance: "Credit",
  },
  { subtype: "CreditCard", label: "Credit Card", type: "Liability", normalBalance: "Credit" },
  {
    subtype: "OtherCurrentLiability",
    label: "Other Current Liability",
    type: "Liability",
    normalBalance: "Credit",
  },
  {
    subtype: "LongTermLiability",
    label: "Long-Term Liability",
    type: "Liability",
    normalBalance: "Credit",
  },
  // Equity
  { subtype: "OwnersEquity", label: "Owner's Equity", type: "Equity", normalBalance: "Credit" },
  {
    subtype: "RetainedEarnings",
    label: "Retained Earnings",
    type: "Equity",
    normalBalance: "Credit",
  },
  {
    subtype: "OpeningBalanceEquity",
    label: "Opening Balance Equity",
    type: "Equity",
    normalBalance: "Credit",
  },
  // Revenue
  {
    subtype: "Income",
    label: "Primary Income / Revenue",
    type: "Revenue",
    normalBalance: "Credit",
  },
  { subtype: "OtherIncome", label: "Other Income", type: "Revenue", normalBalance: "Credit" },
  // Expense
  {
    subtype: "CostOfGoodsSold",
    label: "Cost of Goods Sold (COGS)",
    type: "Expense",
    normalBalance: "Debit",
  },
  { subtype: "Expense", label: "Operating Expense", type: "Expense", normalBalance: "Debit" },
  { subtype: "OtherExpense", label: "Other Expense", type: "Expense", normalBalance: "Debit" },
];

export function formatSubtypeLabel(subtype: AccountSubtype): string {
  const found = ACCOUNT_SUBTYPE_OPTIONS.find((o) => o.subtype === subtype);
  return found ? found.label : subtype;
}

/**
 * Formats integer cents in standard accounting style: `$1,234.56` or `($1,234.56)` when negative.
 */
export function formatCents(cents: number, showZeroAsDash = false): string {
  if (cents === 0 && showZeroAsDash) {
    return "—";
  }
  const abs = Math.abs(Math.round(cents));
  const dollars = Math.floor(abs / 100);
  const rem = abs % 100;
  const formattedDollars = dollars.toLocaleString("en-US");
  const formattedCents = rem.toString().padStart(2, "0");
  if (cents < 0) {
    return `($${formattedDollars}.${formattedCents})`;
  }
  return `$${formattedDollars}.${formattedCents}`;
}

/**
 * Parses a user-entered dollar string (e.g. "1250.50" or "1,250.50") into integer cents.
 */
export function parseDollarsToCents(input: string): number {
  const cleaned = input.replace(/[$,\s]/g, "");
  if (!cleaned || cleaned === "-" || cleaned === ".") return 0;
  const num = Number(cleaned);
  if (Number.isNaN(num)) return 0;
  return Math.round(num * 100);
}

/**
 * Converts integer cents to an editable decimal string (e.g. "1250.50" or "" if 0).
 */
export function centsToInputString(cents: number): string {
  if (!cents) return "";
  return (cents / 100).toFixed(2);
}

// ─────────────────────────────────────────────────────────────────────────────
// Phase 6: Inventory, Memorized Transactions, Sales Tax, Time & Year-End Close
// ─────────────────────────────────────────────────────────────────────────────

export interface InventoryValuationRow {
  item_id: string;
  item_name: string;
  item_type: string;
  description: string;
  quantity_on_hand: number;
  reorder_point: number;
  average_cost_cents: number;
  sales_price_cents: number;
  asset_value_cents: number;
  retail_value_cents: number;
  percent_of_total_bps: number;
  needs_reorder: boolean;
  asset_account_id: string | null;
  expense_account_id: string | null;
}

export interface InventoryValuationReport {
  as_of_date: string;
  rows: InventoryValuationRow[];
  total_quantity: number;
  total_asset_value_cents: number;
  total_retail_value_cents: number;
  reorder_alert_count: number;
}

export interface InventoryAdjustmentRecord {
  id: string;
  adjustment_date: string;
  reference_number: string;
  item_id: string;
  item_name: string;
  old_qty: number;
  new_qty: number;
  qty_change: number;
  unit_cost_cents: number;
  value_change_cents: number;
  inventory_asset_account_id: string;
  adjustment_account_id: string;
  adjustment_account_name: string;
  memo: string;
  journal_entry_id: string;
  created_at: string;
}

export interface NewInventoryAdjustmentInput {
  adjustment_date: string;
  reference_number: string;
  item_id: string;
  new_qty: number;
  unit_cost_cents: number | null;
  inventory_asset_account_id: string;
  adjustment_account_id: string;
  memo: string;
}

export interface MemorizedLineSpec {
  account_id: string;
  account_code: string;
  account_name: string;
  description: string;
  debit_cents: number;
  credit_cents: number;
}

export interface MemorizedTransaction {
  id: string;
  name: string;
  category: string;
  frequency: string;
  next_due_date: string;
  last_posted_date: string | null;
  auto_post: boolean;
  memo: string;
  source_type: string;
  total_amount_cents: number;
  lines: MemorizedLineSpec[];
  is_active: boolean;
  created_at: string;
}

export interface NewMemorizedLineInput {
  account_id: string;
  description: string;
  debit_cents: number;
  credit_cents: number;
}

export interface NewMemorizedTransactionInput {
  name: string;
  category: string;
  frequency: string;
  next_due_date: string;
  auto_post: boolean;
  memo: string;
  lines: NewMemorizedLineInput[];
}

export interface SalesTaxCode {
  id: string;
  code: string;
  name: string;
  description: string;
  rate_bps: number;
  tax_agency_vendor_id: string | null;
  tax_agency_vendor_name: string;
  tax_payable_account_id: string;
  is_active: boolean;
  created_at: string;
}

export interface NewSalesTaxCodeInput {
  code: string;
  name: string;
  description: string;
  rate_bps: number;
  tax_agency_vendor_id: string | null;
  tax_payable_account_id: string;
}

export interface SalesTaxLiabilityRow {
  code_id: string;
  code: string;
  name: string;
  tax_agency_name: string;
  rate_bps: number;
  gross_sales_cents: number;
  non_taxable_sales_cents: number;
  taxable_sales_cents: number;
  tax_collected_cents: number;
}

export interface SalesTaxRemittanceRecord {
  id: string;
  payment_date: string;
  period_end_date: string;
  reference_number: string;
  tax_agency_vendor_id: string | null;
  tax_agency_name: string;
  bank_account_id: string;
  bank_account_name: string;
  tax_payable_account_id: string;
  amount_cents: number;
  memo: string;
  journal_entry_id: string;
  created_at: string;
}

export interface SalesTaxLiabilityReport {
  start_date: string;
  end_date: string;
  rows: SalesTaxLiabilityRow[];
  total_gross_sales_cents: number;
  total_non_taxable_sales_cents: number;
  total_taxable_sales_cents: number;
  total_tax_collected_cents: number;
  current_tax_payable_balance_cents: number;
  remittances: SalesTaxRemittanceRecord[];
}

export interface PaySalesTaxInput {
  payment_date: string;
  period_end_date: string;
  reference_number: string;
  tax_agency_vendor_id: string | null;
  bank_account_id: string;
  tax_payable_account_id: string;
  amount_cents: number;
  memo: string;
}

export interface TimeActivityEntry {
  id: string;
  activity_date: string;
  worker_name: string;
  customer_id: string;
  customer_name: string;
  service_item_id: string | null;
  service_item_name: string;
  description: string;
  duration_minutes: number;
  hourly_rate_cents: number;
  billable_amount_cents: number;
  is_billable: boolean;
  billing_status: string;
  invoice_id: string | null;
  created_at: string;
}

export interface NewTimeActivityInput {
  activity_date: string;
  worker_name: string;
  customer_id: string;
  service_item_id: string | null;
  description: string;
  duration_minutes: number;
  hourly_rate_cents: number;
  is_billable: boolean;
}

export interface ConvertTimeToInvoiceInput {
  customer_id: string;
  time_entry_ids: string[];
  invoice_date: string;
  due_date: string;
  ar_account_id: string;
  default_income_account_id: string;
  memo: string;
}

export interface YearEndClosingAccountRow {
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: string;
  balance_cents: number;
}

export interface YearEndClosingRecord {
  id: string;
  fiscal_year_end_date: string;
  retained_earnings_account_id: string;
  retained_earnings_account_name: string;
  total_revenue_cents: number;
  total_expense_cents: number;
  net_income_cents: number;
  journal_entry_id: string;
  closed_at: string;
}

export interface YearEndClosePreview {
  fiscal_year_end_date: string;
  retained_earnings_account_id: string;
  retained_earnings_account_name: string;
  current_retained_earnings_cents: number;
  post_close_retained_earnings_cents: number;
  revenue_accounts: YearEndClosingAccountRow[];
  expense_accounts: YearEndClosingAccountRow[];
  total_revenue_cents: number;
  total_expense_cents: number;
  net_income_cents: number;
  past_closings: YearEndClosingRecord[];
}

export interface ExecuteYearEndCloseInput {
  fiscal_year_end_date: string;
  retained_earnings_account_id: string;
  set_period_lock_to_fiscal_end: boolean;
  memo: string;
}

// ============================================================================
// Phase 8–11: Estimates, Sales Receipts, Credit Memos, POs, Vendor Credits,
//             P&L by Class, Job Profitability & Global Find
// ============================================================================

export interface EstimateLine {
  id: string;
  estimate_id: string;
  line_number: number;
  item_id: string | null;
  item_name: string;
  description: string;
  quantity_hundredths: number;
  unit_price_cents: number;
  amount_cents: number;
  income_account_id: string;
  class_name: string | null;
  is_taxable: boolean;
}

export interface Estimate {
  id: string;
  estimate_number: string;
  customer_id: string;
  customer_name: string;
  estimate_date: string;
  expiration_date: string;
  status: string; // "ACTIVE" | "ACCEPTED" | "CONVERTED" | "DECLINED"
  memo: string;
  customer_message: string;
  subtotal_cents: number;
  tax_rate_bps: number;
  tax_cents: number;
  total_cents: number;
  converted_invoice_id: string | null;
  converted_invoice_number: string | null;
  created_at: string;
  lines: EstimateLine[];
}

export interface NewEstimateInput {
  estimate_number: string | null;
  customer_id: string;
  estimate_date: string;
  expiration_date: string;
  memo: string;
  customer_message: string;
  tax_rate_bps: number;
  lines: NewInvoiceLineInput[];
}

export interface SalesReceiptLine {
  id: string;
  receipt_id: string;
  line_number: number;
  item_id: string | null;
  item_name: string;
  description: string;
  quantity_hundredths: number;
  unit_price_cents: number;
  amount_cents: number;
  income_account_id: string;
  class_name: string | null;
  is_taxable: boolean;
}

export interface SalesReceipt {
  id: string;
  receipt_number: string;
  customer_id: string;
  customer_name: string;
  receipt_date: string;
  payment_method: string;
  reference_number: string;
  deposit_to_account_id: string;
  deposit_to_account_name: string;
  memo: string;
  subtotal_cents: number;
  tax_rate_bps: number;
  tax_cents: number;
  total_cents: number;
  journal_entry_id: string;
  created_at: string;
  lines: SalesReceiptLine[];
}

export interface NewSalesReceiptInput {
  receipt_number: string | null;
  customer_id: string;
  receipt_date: string;
  payment_method: string;
  reference_number: string;
  deposit_to_account_id: string | null;
  memo: string;
  tax_rate_bps: number;
  lines: NewInvoiceLineInput[];
}

export interface CreditMemoLine {
  id: string;
  credit_memo_id: string;
  line_number: number;
  item_id: string | null;
  item_name: string;
  description: string;
  quantity_hundredths: number;
  unit_price_cents: number;
  amount_cents: number;
  income_account_id: string;
  class_name: string | null;
  is_taxable: boolean;
}

export interface CreditMemo {
  id: string;
  credit_memo_number: string;
  customer_id: string;
  customer_name: string;
  credit_date: string;
  ar_account_id: string;
  memo: string;
  subtotal_cents: number;
  tax_rate_bps: number;
  tax_cents: number;
  total_cents: number;
  remaining_credit_cents: number;
  status: string; // "OPEN" | "APPLIED"
  applied_invoice_id: string | null;
  applied_invoice_number: string | null;
  journal_entry_id: string;
  created_at: string;
  lines: CreditMemoLine[];
}

export interface NewCreditMemoInput {
  credit_memo_number: string | null;
  customer_id: string;
  credit_date: string;
  ar_account_id: string | null;
  memo: string;
  tax_rate_bps: number;
  apply_to_invoice_id: string | null;
  lines: NewInvoiceLineInput[];
}

export interface PurchaseOrderLine {
  id: string;
  po_id: string;
  line_number: number;
  expense_account_id: string;
  item_id: string | null;
  item_name: string | null;
  description: string;
  quantity: number;
  quantity_received?: number;
  unit_cost_cents: number;
  amount_cents: number;
  customer_job_id: string | null;
  customer_job_name: string | null;
  class_name: string | null;
}

export interface ReceivePurchaseOrderLineSpec {
  line_number: number;
  quantity_to_receive: number;
}

export interface ReceivePurchaseOrderPartialInput {
  po_id: string;
  bill_date: string;
  due_date: string;
  ap_account_id: string | null;
  line_specs: ReceivePurchaseOrderLineSpec[];
}

export interface PurchaseOrder {
  id: string;
  po_number: string;
  vendor_id: string;
  vendor_name: string;
  po_date: string;
  expected_date: string;
  status: string; // "OPEN" | "RECEIVED" | "CLOSED"
  memo: string;
  total_cents: number;
  converted_bill_id: string | null;
  converted_bill_number: string | null;
  created_at: string;
  lines: PurchaseOrderLine[];
}

export interface NewPurchaseOrderLineInput {
  expense_account_id: string;
  item_id: string | null;
  item_name: string | null;
  description: string;
  quantity: number;
  unit_cost_cents: number;
  amount_cents: number;
  customer_job_id: string | null;
  class_name: string | null;
}

export interface NewPurchaseOrderInput {
  po_number: string | null;
  vendor_id: string;
  po_date: string;
  expected_date: string;
  memo: string;
  lines: NewPurchaseOrderLineInput[];
}

export interface VendorCreditLine {
  id: string;
  vendor_credit_id: string;
  line_number: number;
  expense_account_id: string;
  expense_account_code: string;
  expense_account_name: string;
  description: string;
  amount_cents: number;
  class_name: string | null;
}

export interface VendorCredit {
  id: string;
  credit_number: string;
  vendor_id: string;
  vendor_name: string;
  ref_no: string;
  credit_date: string;
  ap_account_id: string;
  memo: string;
  total_cents: number;
  remaining_credit_cents: number;
  status: string; // "OPEN" | "APPLIED"
  applied_bill_id: string | null;
  applied_bill_number: string | null;
  journal_entry_id: string;
  created_at: string;
  lines: VendorCreditLine[];
}

export interface NewVendorCreditInput {
  credit_number: string | null;
  vendor_id: string;
  ref_no: string;
  credit_date: string;
  ap_account_id: string | null;
  memo: string;
  apply_to_bill_id: string | null;
  lines: NewVendorBillLineInput[];
}

export interface PnlByClassAccountRow {
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: AccountType;
  account_subtype: AccountSubtype;
  class_amounts_cents: number[];
  unclassified_cents: number;
  total_cents: number;
}

export interface ProfitAndLossByClassReport {
  engine: ReportEngine;
  start_date: string;
  end_date: string;
  execution_time_us: number;
  class_names: string[];
  income_rows: PnlByClassAccountRow[];
  expense_rows: PnlByClassAccountRow[];
  class_income_totals_cents: number[];
  unclassified_income_cents: number;
  total_income_cents: number;
  class_expense_totals_cents: number[];
  unclassified_expense_cents: number;
  total_expense_cents: number;
  class_net_income_cents: number[];
  unclassified_net_income_cents: number;
  total_net_income_cents: number;
}

export interface JobProfitabilityRow {
  customer_id: string;
  customer_name: string;
  company_name: string;
  billed_revenue_cents: number;
  direct_cost_cents: number;
  billable_time_cents: number;
  gross_profit_cents: number;
  margin_bps: number;
}

export interface JobProfitabilityReport {
  engine: ReportEngine;
  start_date: string;
  end_date: string;
  execution_time_us: number;
  rows: JobProfitabilityRow[];
  total_revenue_cents: number;
  total_cost_cents: number;
  total_profit_cents: number;
}

export interface GlobalFindResultRow {
  journal_entry_id: string;
  entry_number: string;
  entry_date: string;
  source_type: string;
  payee_or_entity: string;
  account_id: string;
  account_code: string;
  account_name: string;
  memo: string;
  amount_cents: number;
  cleared_status: string;
}

// ============================================================================
// Phases 12–16: Employees/Payroll, Budgets, Sales Orders, BOM, Statements & Fixed Assets
// ============================================================================

export interface Employee {
  id: string;
  name: string;
  email: string;
  phone: string;
  role_title: string;
  compensation_type: string; // "HOURLY" | "SALARY"
  hourly_rate_cents: number;
  annual_salary_cents: number;
  filing_status: string; // "SINGLE" | "MARRIED" | "HEAD_OF_HOUSEHOLD"
  allowances: number;
  bank_routing_masked: string;
  is_active: boolean;
  created_at: string;
}

export interface NewEmployeeInput {
  id: string | null;
  name: string;
  email: string;
  phone: string;
  role_title: string;
  compensation_type: string;
  hourly_rate_cents: number;
  annual_salary_cents: number;
  filing_status: string;
  allowances: number;
  bank_routing_masked: string;
}

export interface PaycheckRecord {
  id: string;
  check_number: string;
  employee_id: string;
  employee_name: string;
  pay_period_start: string;
  pay_period_end: string;
  pay_date: string;
  hours_worked_hundredths: number;
  gross_pay_cents: number;
  federal_withholding_cents: number;
  state_withholding_cents: number;
  employee_ss_cents: number;
  employee_medicare_cents: number;
  employer_taxes_cents: number;
  net_pay_cents: number;
  bank_account_id: string;
  expense_account_id: string;
  liability_account_id: string;
  journal_entry_id: string;
  created_at: string;
}

export interface RunPayrollInput {
  employee_id: string;
  pay_period_start: string;
  pay_period_end: string;
  pay_date: string;
  hours_worked_hundredths: number;
  bank_account_id: string;
  expense_account_id: string | null;
  liability_account_id: string | null;
  memo: string;
}

export interface PayPayrollLiabilitiesInput {
  payment_date: string;
  reference_number: string;
  bank_account_id: string;
  liability_account_id: string;
  amount_cents: number;
  memo: string;
}

export interface PayrollSummaryReport {
  start_date: string;
  end_date: string;
  paychecks: PaycheckRecord[];
  total_gross_pay_cents: number;
  total_employee_withholdings_cents: number;
  total_employer_taxes_cents: number;
  total_net_pay_cents: number;
  current_payroll_liability_balance_cents: number;
}

export interface BudgetAccountTarget {
  fiscal_year: number;
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: AccountType;
  account_subtype: AccountSubtype;
  monthly_cents: number[];
  annual_cents: number;
}

export interface UpsertBudgetTargetInput {
  fiscal_year: number;
  account_id: string;
  monthly_cents: number[];
}

export interface BudgetVsActualRow {
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: AccountType;
  actual_cents: number;
  budget_cents: number;
  variance_cents: number;
  pct_of_budget_bps: number;
}

export interface BudgetVsActualReport {
  engine: ReportEngine;
  fiscal_year: number;
  start_date: string;
  end_date: string;
  execution_time_us: number;
  income_rows: BudgetVsActualRow[];
  expense_rows: BudgetVsActualRow[];
  total_actual_income_cents: number;
  total_budget_income_cents: number;
  total_actual_expense_cents: number;
  total_budget_expense_cents: number;
  actual_net_income_cents: number;
  budget_net_income_cents: number;
  variance_net_income_cents: number;
  pct_of_budget_net_bps: number;
}

export interface SalesOrderLine {
  id: string;
  so_id: string;
  line_number: number;
  item_id: string | null;
  item_name: string;
  description: string;
  quantity_ordered_hundredths: number;
  quantity_fulfilled_hundredths: number;
  unit_price_cents: number;
  amount_cents: number;
  income_account_id: string;
  class_name: string | null;
  is_taxable: boolean;
}

export interface SalesOrder {
  id: string;
  so_number: string;
  customer_id: string;
  customer_name: string;
  so_date: string;
  ship_date: string;
  status: string; // "OPEN" | "PARTIAL" | "FULFILLED" | "CLOSED"
  memo: string;
  customer_message: string;
  subtotal_cents: number;
  tax_rate_bps: number;
  tax_cents: number;
  total_cents: number;
  converted_invoice_id: string | null;
  converted_invoice_number: string | null;
  created_at: string;
  lines: SalesOrderLine[];
}

export interface NewSalesOrderInput {
  so_number: string | null;
  customer_id: string;
  so_date: string;
  ship_date: string;
  memo: string;
  customer_message: string;
  tax_rate_bps: number;
  lines: NewInvoiceLineInput[];
}

export interface FulfillSalesOrderLineSpec {
  line_number: number;
  quantity_to_fulfill_hundredths: number;
}

export interface FulfillSalesOrderInput {
  sales_order_id: string;
  invoice_date: string;
  due_date: string;
  ar_account_id: string | null;
  line_specs: FulfillSalesOrderLineSpec[] | null;
}

export interface BomComponent {
  id: string;
  assembly_item_id: string;
  component_item_id: string;
  component_item_name: string;
  quantity_per_assembly: number;
  unit_cost_cents: number;
  extended_cost_cents: number;
  available_on_hand: number;
}

export interface BomComponentInput {
  component_item_id: string;
  quantity_per_assembly: number;
}

export interface SaveItemBomInput {
  assembly_item_id: string;
  components: BomComponentInput[];
}

export interface AssemblyBuildRecord {
  id: string;
  build_number: string;
  build_date: string;
  assembly_item_id: string;
  assembly_item_name: string;
  quantity_built: number;
  unit_build_cost_cents: number;
  total_build_cost_cents: number;
  memo: string;
  created_at: string;
}

export interface BuildAssemblyInput {
  assembly_item_id: string;
  quantity_to_build: number;
  build_date: string;
  memo: string;
}

export interface ProgressInvoiceEstimateInput {
  estimate_id: string;
  percentage_bps: number;
  invoice_date: string;
  due_date: string;
  ar_account_id: string | null;
}

export interface CustomerStatementLine {
  date: string;
  doc_type: string;
  doc_number: string;
  description: string;
  charge_cents: number;
  credit_cents: number;
  running_balance_cents: number;
}

export interface CustomerStatementReport {
  customer_id: string;
  customer_name: string;
  company_name: string;
  billing_address: string;
  start_date: string;
  end_date: string;
  opening_balance_cents: number;
  lines: CustomerStatementLine[];
  total_charges_cents: number;
  total_credits_cents: number;
  ending_balance_cents: number;
  current_cents: number;
  days_1_30_cents: number;
  days_31_60_cents: number;
  days_61_90_cents: number;
  over_90_cents: number;
}

export interface AssessFinanceChargeInput {
  as_of_date: string;
  annual_rate_bps: number;
  min_charge_cents: number;
  grace_days: number;
  ar_account_id: string | null;
  income_account_id: string | null;
}

export interface PriceLevel {
  id: string;
  name: string;
  level_type: string;
  adjustment_bps: number;
  is_active: boolean;
  created_at: string;
}

export interface UpsertPriceLevelInput {
  id: string | null;
  name: string;
  adjustment_bps: number;
}

export interface FixedAsset {
  id: string;
  asset_number: string;
  name: string;
  category: string;
  purchase_date: string;
  purchase_cost_cents: number;
  salvage_value_cents: number;
  useful_life_months: number;
  depreciation_method: string;
  accumulated_depreciation_cents: number;
  net_book_value_cents: number;
  asset_account_id: string;
  accum_depr_account_id: string;
  depr_expense_account_id: string;
  last_depreciation_date: string | null;
  created_at: string;
}

export interface NewFixedAssetInput {
  id: string | null;
  asset_number: string | null;
  name: string;
  category: string;
  purchase_date: string;
  purchase_cost_cents: number;
  salvage_value_cents: number;
  useful_life_months: number;
  depreciation_method: string;
  asset_account_id: string | null;
  accum_depr_account_id: string | null;
  depr_expense_account_id: string | null;
}

export interface RecordDepreciationInput {
  asset_id: string;
  depreciation_date: string;
  months_to_depreciate: number;
  memo: string;
}

export interface CurrencyExchangeRate {
  currency_code: string;
  currency_name: string;
  symbol: string;
  rate_to_usd_micros: number;
  updated_at: string;
}

export interface UpsertCurrencyRateInput {
  currency_code: string;
  currency_name: string;
  symbol: string;
  rate_to_usd_micros: number;
}

export type PeriodGranularity = "Monthly" | "Quarterly";

export interface PnlByPeriodAccountRow {
  account_id: string;
  account_code: string;
  account_name: string;
  account_type: AccountType;
  account_subtype: AccountSubtype;
  period_amounts_cents: number[];
  total_cents: number;
}

export interface ProfitAndLossByPeriodReport {
  engine: ReportEngine;
  basis: AccountingBasis;
  granularity: PeriodGranularity;
  start_date: string;
  end_date: string;
  execution_time_us: number;
  period_labels: string[];
  income_rows: PnlByPeriodAccountRow[];
  cogs_rows: PnlByPeriodAccountRow[];
  expense_rows: PnlByPeriodAccountRow[];
  period_income_totals_cents: number[];
  total_income_cents: number;
  period_cogs_totals_cents: number[];
  total_cogs_cents: number;
  period_gross_profit_cents: number[];
  total_gross_profit_cents: number;
  period_expense_totals_cents: number[];
  total_expense_cents: number;
  period_net_income_cents: number[];
  total_net_income_cents: number;
}

export interface SalesBreakdownRow {
  key_id: string;
  name: string;
  secondary_label: string;
  transaction_count: number;
  quantity_sold: number;
  total_cents: number;
  pct_of_total_bps: number;
  average_cents: number;
}

export interface SalesBreakdownReport {
  engine: ReportEngine;
  dimension: string;
  start_date: string;
  end_date: string;
  execution_time_us: number;
  rows: SalesBreakdownRow[];
  total_transactions: number;
  total_amount_cents: number;
}

export interface OpenInvoiceRow {
  invoice_id: string;
  invoice_number: string;
  customer_id: string;
  customer_name: string;
  invoice_date: string;
  due_date: string;
  terms: string;
  days_past_due: number;
  total_cents: number;
  balance_due_cents: number;
  status: string;
}

export interface OpenInvoicesReport {
  as_of_date: string;
  execution_time_us: number;
  rows: OpenInvoiceRow[];
  total_open_balance_cents: number;
  overdue_balance_cents: number;
}

export interface UnpaidBillRow {
  bill_id: string;
  bill_number: string;
  ref_no: string;
  vendor_id: string;
  vendor_name: string;
  bill_date: string;
  due_date: string;
  days_past_due: number;
  total_cents: number;
  balance_due_cents: number;
  status: string;
}

export interface UnpaidBillsReport {
  as_of_date: string;
  execution_time_us: number;
  rows: UnpaidBillRow[];
  total_unpaid_cents: number;
  overdue_balance_cents: number;
}

export interface InventoryStockStatusRow {
  item_id: string;
  sku: string;
  name: string;
  item_type: string;
  qty_on_hand: number;
  reorder_point: number;
  qty_on_po: number;
  qty_on_so: number;
  avg_cost_cents: number;
  sales_price_cents: number;
  asset_value_cents: number;
  needs_reorder: boolean;
}

export interface InventoryStockStatusReport {
  as_of_date: string;
  execution_time_us: number;
  rows: InventoryStockStatusRow[];
  total_asset_value_cents: number;
  reorder_alert_count: number;
}

export interface UnbilledJobCostRow {
  source_type: string;
  source_id: string;
  doc_number: string;
  tx_date: string;
  customer_id: string;
  customer_name: string;
  vendor_or_worker: string;
  description: string;
  amount_cents: number;
}

export interface UnbilledJobCostsReport {
  as_of_date: string;
  execution_time_us: number;
  rows: UnbilledJobCostRow[];
  total_unbilled_cents: number;
}

export interface TransactionListRow {
  journal_entry_id: string;
  entry_number: string;
  entry_date: string;
  source_type: string;
  status: string;
  memo: string;
  account_summary: string;
  total_debit_cents: number;
  total_credit_cents: number;
  created_at: string;
}

export interface TransactionListReport {
  start_date: string;
  end_date: string;
  include_voided_only: boolean;
  execution_time_us: number;
  rows: TransactionListRow[];
  total_amount_cents: number;
}

export interface AuditTrailRow {
  id: string;
  event_type: string;
  entity_type: string;
  entity_id: string;
  summary: string;
  created_at: string;
}

export interface AuditTrailReport {
  start_date: string;
  end_date: string;
  execution_time_us: number;
  rows: AuditTrailRow[];
}

export interface MemorizedReport {
  id: string;
  name: string;
  group_name: string;
  report_type: string;
  basis: string;
  engine: string;
  start_date: string;
  end_date: string;
  as_of_date: string;
  notes: string;
  created_at: string;
}

export interface NewMemorizedReportInput {
  name: string;
  group_name: string;
  report_type: string;
  basis: string;
  engine: string;
  start_date: string;
  end_date: string;
  as_of_date: string;
  notes: string;
}

export interface ItemReceiptLine {
  id: string;
  receipt_id: string;
  line_number: number;
  po_line_id: string | null;
  item_id: string | null;
  item_name: string | null;
  expense_account_id: string;
  description: string;
  quantity: number;
  unit_cost_cents: number;
  amount_cents: number;
}

export interface ItemReceipt {
  id: string;
  receipt_number: string;
  vendor_id: string;
  vendor_name: string;
  po_id: string | null;
  receipt_date: string;
  ref_no: string;
  memo: string;
  status: string;
  total_cents: number;
  converted_bill_id: string | null;
  journal_entry_id: string;
  created_at: string;
  lines: ItemReceiptLine[];
}

export interface NewItemReceiptLineInput {
  po_line_id: string | null;
  item_id: string | null;
  expense_account_id: string;
  description: string;
  quantity: number;
  unit_cost_cents: number;
}

export interface NewItemReceiptInput {
  receipt_number: string | null;
  vendor_id: string;
  po_id: string | null;
  receipt_date: string;
  ref_no: string;
  memo: string;
  lines: NewItemReceiptLineInput[];
}

export interface CustomerRefund {
  id: string;
  refund_number: string;
  customer_id: string;
  customer_name: string;
  refund_date: string;
  payment_account_id: string;
  payment_method: string;
  credit_memo_id: string | null;
  memo: string;
  amount_cents: number;
  journal_entry_id: string;
  created_at: string;
}

export interface NewCustomerRefundInput {
  refund_number: string | null;
  customer_id: string;
  refund_date: string;
  payment_account_id: string;
  payment_method: string;
  credit_memo_id: string | null;
  memo: string;
  amount_cents: number;
}

export interface BillableCostCandidate {
  source_type: string;
  source_id: string;
  line_id: string;
  doc_number: string;
  tx_date: string;
  vendor_or_worker: string;
  description: string;
  amount_cents: number;
}

export interface CheckPrintQueueItem {
  id: string;
  source_type: string;
  source_id: string;
  bank_account_id: string;
  payee_name: string;
  payment_date: string;
  amount_cents: number;
  memo: string;
  check_number: string | null;
  status: string;
  created_at: string;
}

export interface QueueCheckPrintInput {
  source_type: string;
  source_id: string;
  bank_account_id: string;
  payee_name: string;
  payment_date: string;
  amount_cents: number;
  memo: string;
}

export interface MarkChecksPrintedInput {
  ids: string[];
  starting_check_number: number;
}

export interface DocumentAttachment {
  id: string;
  entity_type: string;
  entity_id: string;
  file_name: string;
  mime_type: string;
  size_bytes: number;
  content_base64: string;
  notes: string;
  created_at: string;
}

export interface NewDocumentAttachmentInput {
  entity_type: string;
  entity_id: string;
  file_name: string;
  mime_type: string;
  content_base64: string;
  notes: string;
}

export interface FormTemplateConfig {
  form_type: string;
  company_display_name: string;
  header_note: string;
  footer_note: string;
  accent_color: string;
  show_class_col: boolean;
  show_tax_col: boolean;
  show_balance_due: boolean;
  logo_data_url: string;
  updated_at: string;
}

export interface UnitOfMeasureSet {
  id: string;
  name: string;
  base_unit: string;
  related_unit: string;
  conversion_factor: number;
  created_at: string;
}

export interface NewUomSetInput {
  name: string;
  base_unit: string;
  related_unit: string;
  conversion_factor: number;
}

export interface AppUserProfile {
  id: string;
  username: string;
  role: string;
  is_active: boolean;
  created_at: string;
}

export interface BatchReclassifyInput {
  line_ids: string[];
  new_account_id: string;
  reason: string;
}

export interface DbIntegrityReport {
  status: string;
  checked_at: string;
  journal_entry_count: number;
  account_count: number;
}

export interface MileageLog {
  id: string;
  trip_date: string;
  vehicle_name: string;
  odometer_start: number;
  odometer_end: number;
  total_miles_hundredths: number;
  rate_cents_per_mile: number;
  deductible_cents: number;
  customer_id: string | null;
  customer_name: string | null;
  is_billable: boolean;
  notes: string;
  created_at: string;
}

export interface NewMileageLogInput {
  trip_date: string;
  vehicle_name: string;
  odometer_start: number;
  odometer_end: number;
  total_miles_hundredths?: number | null;
  rate_cents_per_mile: number;
  customer_id?: string | null;
  is_billable: boolean;
  notes: string;
}

export interface InventoryLot {
  id: string;
  item_id: string;
  item_name: string;
  lot_or_serial: string;
  warehouse_bin: string;
  quantity_hundredths: number;
  expiration_date: string;
  notes: string;
  created_at: string;
}

export interface NewInventoryLotInput {
  item_id: string;
  lot_or_serial: string;
  warehouse_bin: string;
  quantity_hundredths: number;
  expiration_date: string;
  notes: string;
}

export interface AccountantAdjustmentImportResult {
  imported_count: number;
  entry_ids: string[];
}

export interface Payroll941Preview {
  year: number;
  quarter: number;
  paycheck_count: number;
  total_wages_cents: number;
  federal_income_tax_withheld_cents: number;
  taxable_ss_wages_cents: number;
  ss_tax_cents: number;
  taxable_medicare_wages_cents: number;
  medicare_tax_cents: number;
  total_taxes_before_adjustments_cents: number;
}

export interface PayrollW2Row {
  employee_id: string;
  employee_name: string;
  box1_wages_cents: number;
  box2_fed_tax_cents: number;
  box3_ss_wages_cents: number;
  box4_ss_tax_cents: number;
  box5_medicare_wages_cents: number;
  box6_medicare_tax_cents: number;
  box17_state_tax_cents: number;
}

export interface PayrollTaxFormsPreview {
  year: number;
  quarter: number;
  form_941: Payroll941Preview;
  w2_rows: PayrollW2Row[];
}

export interface FxRevaluationRow {
  currency_code: string;
  currency_name: string;
  symbol: string;
  rate_to_usd_micros: number;
  updated_at: string;
  foreign_exposure_cents: number;
  usd_equivalent_cents: number;
}

export interface FxRevaluationPreview {
  base_currency: string;
  rates: FxRevaluationRow[];
  total_usd_equivalent_cents: number;
}

export interface PostFxRevaluationInput {
  revaluation_date: string;
  currency_code: string;
  foreign_amount_cents: number;
  original_rate_micros: number;
  current_rate_micros: number;
  fx_account_id: string;
  gain_loss_account_id: string;
  memo: string;
}

export interface FxRevaluationResult {
  journal_entry: JournalEntry;
  gain_loss_cents: number;
  original_usd_cents: number;
  revalued_usd_cents: number;
}

export interface BankSyncAccountLink {
  id: string;
  connection_id: string;
  remote_account_id: string;
  remote_account_name: string;
  remote_institution: string;
  remote_mask: string;
  remote_balance_cents: number;
  ledger_account_id: string | null;
  ledger_account_name: string | null;
  updated_at: string;
}

export interface BankSyncConnectionSummary {
  id: string;
  provider: "SIMPLEFIN" | "PLAID";
  label: string;
  environment: string;
  masked_credential: string;
  last_synced_at: string | null;
  last_error: string | null;
  created_at: string;
  links: BankSyncAccountLink[];
}

export interface ConnectSimpleFinInput {
  label: string;
  setup_token: string;
}

export interface ConnectPlaidInput {
  label: string;
  environment: string;
  client_id: string;
  client_secret: string;
  access_token?: string | null;
  public_token?: string | null;
}

export interface BankSyncRunResult {
  connection_id: string;
  provider: string;
  accounts_discovered: number;
  accounts_linked: number;
  transactions_fetched: number;
  transactions_inserted: number;
  warnings: string[];
  synced_at: string;
}

export interface DashboardWidget {
  id: string;
  dashboard_id: string;
  title: string;
  widget_type: string;
  size: "SMALL" | "WIDE" | "FULL" | string;
  sort_order: number;
  config_json: string;
  created_at: string;
}

export interface CustomDashboard {
  id: string;
  name: string;
  view_mode: WorkspaceViewMode;
  description: string;
  is_default: boolean;
  created_at: string;
  widgets: DashboardWidget[];
}

export interface NewDashboardInput {
  name: string;
  view_mode: WorkspaceViewMode;
  description: string;
}

export interface UpsertWidgetInput {
  id?: string | null;
  dashboard_id: string;
  title: string;
  widget_type: string;
  size: string;
  sort_order: number;
  config_json: string;
}

export interface WidgetQueryResult {
  columns: string[];
  rows: string[][];
  row_count: number;
  elapsed_us: number;
}

export interface MonthlyTrendPoint {
  month: string;
  income_cents: number;
  expense_cents: number;
  net_cents: number;
}

export interface CashFlowEvent {
  date: string;
  label: string;
  source_type: string;
  amount_cents: number;
}

export interface CashFlowForecastPoint {
  date: string;
  balance_cents: number;
  inflow_cents: number;
  outflow_cents: number;
  event_count: number;
}

export interface CashFlowForecastReport {
  horizon_days: number;
  starting_cash_cents: number;
  ending_cash_cents: number;
  lowest_balance_cents: number;
  lowest_balance_date: string;
  total_inflows_cents: number;
  total_outflows_cents: number;
  cash_dip_warning: boolean;
  points: CashFlowForecastPoint[];
  events: CashFlowEvent[];
}

export interface FinancialGoal {
  id: string;
  name: string;
  goal_type: "SAVINGS" | "DEBT" | string;
  target_cents: number;
  current_cents: number;
  linked_account_id: string | null;
  linked_account_name: string | null;
  monthly_contribution_cents: number;
  interest_rate_bps: number;
  target_date: string;
  notes: string;
  created_at: string;
}

export interface UpsertFinancialGoalInput {
  id?: string | null;
  name: string;
  goal_type: string;
  target_cents: number;
  current_cents: number;
  linked_account_id?: string | null;
  monthly_contribution_cents: number;
  interest_rate_bps: number;
  target_date: string;
  notes: string;
}

export interface DebtAccountPlanItem {
  name: string;
  balance_cents: number;
  apr_bps: number;
  min_payment_cents: number;
  payoff_month: number;
  interest_paid_cents: number;
}

export interface DebtPayoffSimulation {
  strategy: "SNOWBALL" | "AVALANCHE" | string;
  extra_monthly_cents: number;
  total_debt_cents: number;
  months_to_debt_free: number;
  total_interest_cents: number;
  alternate_strategy_interest_cents: number;
  interest_saved_cents: number;
  items: DebtAccountPlanItem[];
}

export interface SmartAlert {
  id: string;
  severity: "INFO" | "WARNING" | "ALERT" | string;
  category: string;
  title: string;
  detail: string;
  action_tab: string;
}

export interface TransactionTag {
  id: string;
  entity_type: string;
  entity_id: string;
  tag: string;
  created_at: string;
}

export interface TagUsageSummary {
  tag: string;
  count: number;
}

export interface TaggedEntrySummary {
  entity_type: string;
  entity_id: string;
  entry_number: string;
  entry_date: string;
  memo: string;
  amount_cents: number;
  tags: string[];
}

export interface LocalBackupEntry {
  file_name: string;
  path: string;
  size_bytes: number;
  created_at: string;
}

// ─────────────────────────────────────────────────────────────────────────────
// Suites 1–6: QB Export Suite, Tax/CPA Pack, Email, Scanner, Personal Power, Automation
// ─────────────────────────────────────────────────────────────────────────────

export interface QbExportValidationReport {
  accounts_count: number;
  customers_count: number;
  vendors_count: number;
  employees_count: number;
  items_count: number;
  classes_count: number;
  journal_entries_count: number;
  invoices_count: number;
  bills_count: number;
  estimates_count: number;
  purchase_orders_count: number;
  is_balanced: boolean;
  trial_balance_diff_cents: number;
  errors: string[];
  warnings: string[];
}

export interface Form1099VendorRow {
  vendor_id: string;
  vendor_name: string;
  company_name: string;
  email: string;
  address: string;
  tax_id: string;
  total_paid_cents: number;
  meets_threshold: boolean;
  missing_tax_id: boolean;
  missing_address: boolean;
}

export interface Form1099FilingSummary {
  tax_year: number;
  threshold_cents: number;
  eligible_vendors: Form1099VendorRow[];
  reportable_count: number;
  total_reportable_cents: number;
  warning_count: number;
}

export interface AccountTaxMapping {
  account_id: string;
  account_code: string;
  account_name: string;
  account_subtype: string;
  tax_form: string;
  tax_line_code: string;
  tax_line_label: string;
  txf_code: number;
}

export interface UpsertTaxMappingInput {
  account_id: string;
  tax_form: string;
  tax_line_code: string;
  tax_line_label: string;
  txf_code: number;
}

export interface TaxLineSummaryRow {
  tax_form: string;
  tax_line_code: string;
  tax_line_label: string;
  txf_code: number;
  account_count: number;
  total_cents: number;
}

export interface TaxLineSummaryReport {
  start_date: string;
  end_date: string;
  tax_form: string;
  rows: TaxLineSummaryRow[];
  total_income_cents: number;
  total_deductions_cents: number;
  estimated_taxable_cents: number;
}

export interface EmailSettings {
  sender_name: string;
  sender_email: string;
  reply_to: string;
  default_invoice_subject: string;
  default_invoice_body: string;
  default_reminder_subject: string;
  default_reminder_body: string;
}

export interface EmailOutboxLogEntry {
  id: string;
  doc_type: string;
  doc_number: string;
  recipient_email: string;
  subject: string;
  delivery_method: string;
  status: string;
  sent_at: string;
}

export interface RecordEmailDispatchInput {
  doc_type: string;
  doc_number: string;
  recipient_email: string;
  subject: string;
  delivery_method: string;
}

export interface OverdueInvoiceReminder {
  invoice_id: string;
  invoice_number: string;
  customer_id: string;
  customer_name: string;
  customer_email: string;
  invoice_date: string;
  due_date: string;
  days_overdue: number;
  balance_due_cents: number;
  suggested_subject: string;
  suggested_body: string;
}

export interface ScannerSettings {
  ai_provider: string;
  model_name: string;
  has_api_key: boolean;
  api_key_masked: string;
}

export interface SaveScannerSettingsInput {
  ai_provider: string;
  api_key: string;
  clear_api_key: boolean;
  model_name: string;
}

export interface ScanReceiptInput {
  file_name: string;
  mime_type: string;
  content_base64: string;
  use_ai_if_configured: boolean;
}

export interface ScannedReceiptDraft {
  file_name: string;
  extraction_method: string;
  confidence: string;
  vendor_or_payee: string;
  transaction_date: string;
  doc_number: string;
  subtotal_cents: number;
  tax_cents: number;
  total_cents: number;
  suggested_account_id: string | null;
  suggested_account_name: string | null;
  memo: string;
  raw_text_excerpt: string;
  warnings: string[];
}

export interface SplitLineInput {
  category_account_id: string;
  description: string;
  amount_cents: number;
}

export interface CreateSplitTransactionInput {
  entry_date: string;
  payee: string;
  memo: string;
  direction: string;
  payment_account_id: string;
  splits: SplitLineInput[];
}

export interface CalendarScheduledItem {
  day: number;
  date: string;
  item_kind: string;
  title: string;
  direction: string;
  amount_cents: number;
}

export interface BillCalendarDay {
  day: number;
  date: string;
  inflow_cents: number;
  outflow_cents: number;
  net_change_cents: number;
  projected_cash_cents: number;
  items: CalendarScheduledItem[];
}

export interface BillCalendarReport {
  year: number;
  month: number;
  month_label: string;
  starting_cash_cents: number;
  total_scheduled_inflow_cents: number;
  total_scheduled_outflow_cents: number;
  projected_ending_cash_cents: number;
  days: BillCalendarDay[];
}

export interface InvestmentHolding {
  id: string;
  account_id: string | null;
  account_name: string | null;
  symbol: string;
  name: string;
  asset_class: string;
  shares_micros: number;
  cost_basis_cents: number;
  current_price_cents: number;
  manual_value_cents: number;
  market_value_cents: number;
  unrealized_gain_cents: number;
  last_updated_date: string;
  notes: string;
  created_at: string;
}

export interface UpsertInvestmentHoldingInput {
  id?: string | null;
  account_id?: string | null;
  symbol: string;
  name: string;
  asset_class: string;
  shares_micros: number;
  cost_basis_cents: number;
  current_price_cents: number;
  manual_value_cents: number;
  notes: string;
}

export interface NetWorthSnapshot {
  snapshot_date: string;
  total_assets_cents: number;
  total_liabilities_cents: number;
  investment_value_cents: number;
  net_worth_cents: number;
}

export interface BackupScheduleConfig {
  enabled: boolean;
  frequency: string;
  target_dir: string;
  retention_count: number;
  last_backup_at: string | null;
}

export interface SaveBackupScheduleInput {
  enabled: boolean;
  frequency: string;
  target_dir: string;
  retention_count: number;
}

export interface ScheduledBackupResult {
  ran: boolean;
  reason: string;
  backup: LocalBackupEntry | null;
  pruned_count: number;
}

export interface AppUpdateStatus {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_url: string;
  release_notes: string;
  download_url: string;
  asset_name: string;
  published_at: string;
  checked_offline: boolean;
  error_message: string | null;
  cert_asset_name: string;
  cert_download_url: string;
  installer_kind: string;
  installed_bundle_type: string;
  can_auto_install: boolean;
}

export interface UpdateInstallProgress {
  phase: string;
  message: string;
  downloaded_bytes: number;
  total_bytes: number | null;
  percent: number | null;
}

export interface UpdateInstallResult {
  installed: boolean;
  installer_launched: boolean;
  cert_updated: boolean;
  cert_thumbprint: string | null;
  relaunch_recommended: boolean;
  should_exit_now: boolean;
  downloaded_path: string;
  message: string;
}

export interface AppStoragePreferences {
  preferences_dir: string;
  companies_dir: string;
  default_companies_dir: string;
  active_db_path: string;
  log_file_path: string;
}

export interface MoveCompanyFileResult {
  old_path: string;
  new_path: string;
  was_active: boolean;
  message: string;
}

/**
 * Returns the user's current local date formatted as YYYY-MM-DD for HTML date inputs.
 */
export function todayIsoDate(): string {
  const now = new Date();
  const yyyy = now.getFullYear();
  const mm = String(now.getMonth() + 1).padStart(2, "0");
  const dd = String(now.getDate()).padStart(2, "0");
  return `${yyyy}-${mm}-${dd}`;
}

// ── Unified Export & Import Center (Internal Archives, QB Roundtrip, XLSX/ZIP, QBO API) ──

export interface LedgerExportFilter {
  date_from: string | null;
  date_to: string | null;
  adjusting_only: boolean;
  include_inactive: boolean;
}

export interface LedgerArchivePreview {
  schema_version: number;
  company_name: string;
  exported_at: string;
  encrypted: boolean;
  checksum_valid: boolean;
  accounts_count: number;
  customers_count: number;
  vendors_count: number;
  employees_count: number;
  items_count: number;
  journal_entries_count: number;
  invoices_count: number;
  bills_count: number;
  warnings: string[];
}

export interface LedgerArchiveImportResult {
  imported_accounts: number;
  imported_customers: number;
  imported_vendors: number;
  imported_items: number;
  imported_journal_entries: number;
  skipped_duplicates: number;
  warnings: string[];
}

export interface QbExportScope {
  date_from: string | null;
  date_to: string | null;
  adjusting_only: boolean;
  enforce_qb_name_limits: boolean;
}

export interface QbDuplicateMatch {
  staged_index: number;
  doc_number: string;
  entry_date: string;
  amount_cents: number;
  existing_entry_id: string;
  reason: string;
}

export interface QbDuplicateReport {
  total_staged: number;
  duplicate_count: number;
  matches: QbDuplicateMatch[];
}

export interface CsvColumnMapping {
  preset_name: string;
  has_header: boolean;
  delimiter: string;
  date_col: number | null;
  description_col: number | null;
  amount_col: number | null;
  debit_col: number | null;
  credit_col: number | null;
  account_col: number | null;
  offset_account_col: number | null;
  counterparty_col: number | null;
  doc_number_col: number | null;
  class_col: number | null;
  memo_col: number | null;
}

export interface CsvHeaderInspection {
  delimiter: string;
  headers: string[];
  sample_rows: string[][];
  suggested_preset: string;
  suggested_mapping: CsvColumnMapping;
}

export interface QboApiConfigSummary {
  environment: string;
  realm_id: string;
  client_id: string;
  client_secret_masked: string;
  access_token_masked: string;
  refresh_token_masked: string;
  has_credentials: boolean;
  has_tokens: boolean;
  token_expires_at: string | null;
  last_sync_at: string | null;
}

export interface SaveQboApiConfigInput {
  environment: string;
  realm_id: string;
  client_id: string;
  client_secret: string | null;
  access_token: string | null;
  refresh_token: string | null;
}

export interface QboSyncResult {
  direction: string;
  accounts_synced: number;
  customers_synced: number;
  vendors_synced: number;
  items_synced: number;
  journal_entries_synced: number;
  warnings: string[];
  synced_at: string;
}

// ── Multi-Provider LLM Accounting Agent System ──

export interface LlmProviderConfigSummary {
  provider: string;
  base_url: string;
  model: string;
  api_key_masked: string;
  has_api_key: boolean;
  temperature: number;
  privacy_redact_pii: boolean;
  local_only_lock: boolean;
  offline_mode: boolean;
  default_persona: string;
}

export interface SaveLlmProviderConfigInput {
  provider: string;
  base_url: string;
  model: string;
  api_key?: string | null;
  temperature: number;
  privacy_redact_pii: boolean;
  local_only_lock: boolean;
  offline_mode: boolean;
  default_persona: string;
}

export interface LlmConnectionTestResult {
  ok: boolean;
  provider: string;
  model: string;
  message: string;
  latency_ms: number;
}

export interface LlmModelOption {
  id: string;
  display_name: string;
  provider: string;
  detail: string;
}

export interface ListLlmModelsInput {
  provider?: string | null;
  base_url?: string | null;
  api_key?: string | null;
  local_only_lock?: boolean | null;
  offline_mode?: boolean | null;
}

export interface ListLlmModelsResult {
  provider: string;
  endpoint: string;
  models: LlmModelOption[];
  error: string | null;
}

export interface AgentSessionSummary {
  id: string;
  title: string;
  persona: string;
  message_count: number;
  updated_at: string;
}

export interface AgentMessageRecord {
  id: string;
  session_id: string;
  role: string;
  content: string;
  tool_calls_json: string | null;
  created_at: string;
}

export interface AgentProposal {
  id: string;
  session_id: string | null;
  proposal_type: string;
  title: string;
  summary: string;
  confidence: number;
  payload_json: string;
  status: string;
  review_note: string | null;
  created_at: string;
  reviewed_at: string | null;
}

export interface LlmProviderVaultEntry {
  provider: string;
  base_url: string;
  model: string;
  api_key_masked: string;
  has_api_key: boolean;
  updated_at: string;
}

export interface AgentChatAttachment {
  file_name: string;
  mime_type: string;
  text_content?: string | null;
  base64_data?: string | null;
}

export interface LlmChatChunkEvent {
  request_id: string;
  delta: string;
  tool_step: string | null;
  done: boolean;
  cancelled: boolean;
}

export interface AgentChatInput {
  session_id?: string | null;
  persona?: string | null;
  message: string;
  include_live_context: boolean;
  enable_tool_loop?: boolean | null;
  attachments?: AgentChatAttachment[] | null;
}

export interface AgentChatResponse {
  session_id: string;
  assistant_message: AgentMessageRecord;
  tools_used: string[];
  proposals_created: AgentProposal[];
  used_offline_fallback: boolean;
}

export interface MonthEndAuditFinding {
  severity: string;
  category: string;
  title: string;
  detail: string;
  suggested_action: string;
}

export interface MonthEndAuditReport {
  as_of_date: string;
  health_score: number;
  findings: MonthEndAuditFinding[];
  summary: string;
}

export interface AgentCustomPrompt {
  id: string;
  title: string;
  persona: string;
  prompt_text: string;
  created_at: string;
}

export interface SaveAgentPromptInput {
  id?: string | null;
  title: string;
  persona: string;
  prompt_text: string;
}

// ── Full Payroll Tax Engine, Forms 941/940/W-2/W-3, NACHA ACH, W-9/1099 & Loans ──

export interface PayrollCalcInput {
  gross_pay_cents: number;
  ytd_gross_before_cents: number;
  pay_periods_per_year: number;
  filing_status: string;
  allowances: number;
  pre_tax_401k_cents: number;
  pre_tax_health_cents: number;
  suta_rate_bps: number;
}

export interface PayrollTaxBreakdown {
  gross_pay_cents: number;
  federal_taxable_cents: number;
  federal_withholding_cents: number;
  social_security_employee_cents: number;
  medicare_employee_cents: number;
  additional_medicare_cents: number;
  pre_tax_deductions_cents: number;
  net_pay_cents: number;
  social_security_employer_cents: number;
  medicare_employer_cents: number;
  futa_cents: number;
  suta_cents: number;
  total_employer_tax_cents: number;
}

export interface RunFullPayrollInput {
  employee_id: string;
  pay_date: string;
  period_start: string;
  period_end: string;
  gross_pay_cents: number;
  pay_periods_per_year: number;
  filing_status: string;
  pre_tax_401k_cents: number;
  pre_tax_health_cents: number;
  suta_rate_bps: number;
  pto_accrued_hours: number;
  pto_used_hours: number;
  bank_account_id: string;
  payroll_expense_account_id: string;
  tax_liability_account_id: string;
}

export interface PayrollTaxRunRecord {
  id: string;
  employee_id: string;
  employee_name: string;
  pay_date: string;
  period_start: string;
  period_end: string;
  pay_periods_per_year: number;
  filing_status: string;
  pre_tax_401k_cents: number;
  pre_tax_health_cents: number;
  suta_rate_bps: number;
  ytd_gross_before_cents: number;
  breakdown: PayrollTaxBreakdown;
  pto_accrued_hours: number;
  pto_used_hours: number;
  pto_balance_after_hours: number;
  bank_account_id: string;
  payroll_expense_account_id: string;
  tax_liability_account_id: string;
  journal_entry_id: string;
  created_at: string;
}

export interface Form941Summary {
  year: number;
  quarter: number;
  employee_count: number;
  total_wages_cents: number;
  federal_tax_withheld_cents: number;
  ss_taxable_wages_cents: number;
  ss_tax_cents: number;
  medicare_taxable_wages_cents: number;
  medicare_tax_cents: number;
  total_taxes_cents: number;
}

export interface Form940Summary {
  year: number;
  total_payments_cents: number;
  exempt_payments_cents: number;
  excess_over_7k_cents: number;
  futa_taxable_wages_cents: number;
  futa_tax_cents: number;
}

export interface W2EmployeeSummary {
  employee_id: string;
  employee_name: string;
  wages_box1_cents: number;
  federal_withheld_box2_cents: number;
  ss_wages_box3_cents: number;
  ss_tax_box4_cents: number;
  medicare_wages_box5_cents: number;
  medicare_tax_box6_cents: number;
  pre_tax_401k_box12d_cents: number;
}

export interface W2W3SummaryReport {
  year: number;
  employee_forms: W2EmployeeSummary[];
  w3_total_wages_cents: number;
  w3_total_fed_withheld_cents: number;
  w3_total_ss_wages_cents: number;
  w3_total_ss_tax_cents: number;
  w3_total_medicare_wages_cents: number;
  w3_total_medicare_tax_cents: number;
}

export interface NachaEntryInput {
  recipient_name: string;
  routing_number: string;
  account_number: string;
  account_type: string;
  amount_cents: number;
  id_number: string;
}

export interface NachaBatchInput {
  company_name: string;
  company_ein: string;
  bank_name: string;
  originating_routing: string;
  effective_entry_date: string;
  sec_code: string;
  entries: NachaEntryInput[];
}

export interface VendorW9Input {
  vendor_id: string;
  tin_type: string;
  tin_masked_or_value: string;
  legal_name: string;
  tax_classification: string;
  w9_received_date?: string | null;
  is_1099_eligible: boolean;
  notes: string;
}

export interface VendorW9Record {
  vendor_id: string;
  vendor_name: string;
  tin_type: string;
  tin_masked_or_value: string;
  legal_name: string;
  tax_classification: string;
  w9_received_date: string | null;
  is_1099_eligible: boolean;
  notes: string;
  updated_at: string;
}

export interface Compliance1099VendorRow {
  vendor_id: string;
  vendor_name: string;
  total_payments_cents: number;
  excluded_card_or_tpso_cents: number;
  reportable_1099_cents: number;
  has_w9: boolean;
  meets_threshold: boolean;
  action_needed: string;
}

export interface Compliance1099Report {
  year: number;
  threshold_cents: number;
  missing_w9_count: number;
  rows: Compliance1099VendorRow[];
}

export interface NewLoanInput {
  name: string;
  lender: string;
  principal_cents: number;
  annual_rate_bps: number;
  term_months: number;
  start_date: string;
  escrow_monthly_cents: number;
  liability_account_id: string;
  interest_expense_account_id: string;
  escrow_account_id?: string | null;
}

export interface LoanRecord {
  id: string;
  name: string;
  lender: string;
  original_principal_cents: number;
  remaining_principal_cents: number;
  annual_rate_bps: number;
  term_months: number;
  monthly_payment_cents: number;
  escrow_monthly_cents: number;
  start_date: string;
  liability_account_id: string;
  interest_expense_account_id: string;
  escrow_account_id: string | null;
  active: boolean;
}

export interface AmortizationRow {
  payment_number: number;
  due_date: string;
  payment_cents: number;
  principal_cents: number;
  interest_cents: number;
  escrow_cents: number;
  remaining_balance_cents: number;
}

export interface RecordLoanPaymentInput {
  loan_id: string;
  payment_date: string;
  bank_account_id: string;
  principal_cents: number;
  interest_cents: number;
  escrow_cents: number;
  memo: string;
}

export interface LoanPaymentRecord {
  id: string;
  loan_id: string;
  payment_date: string;
  bank_account_id: string;
  principal_cents: number;
  interest_cents: number;
  escrow_cents: number;
  total_payment_cents: number;
  remaining_principal_after_cents: number;
  memo: string;
  journal_entry_id: string;
  created_at: string;
}

// ── QuickZoom, Comparative Reports, Entity Centers, Batch Enter & Client Data Review ──

export interface QuickZoomLine {
  entry_id: string;
  entry_number: string;
  entry_date: string;
  source_type: string;
  status: string;
  memo: string;
  debit_cents: number;
  credit_cents: number;
  running_balance_cents: number;
}

export interface QuickZoomDrilldownReport {
  account_id: string;
  account_code: string;
  account_name: string;
  total_debit_cents: number;
  total_credit_cents: number;
  ending_balance_cents: number;
  rows: QuickZoomLine[];
}

export interface ComparativeReportRow {
  account_id: string;
  account_code: string;
  account_name: string;
  section: string;
  current_cents: number;
  prior_cents: number;
  change_cents: number;
  change_pct: number | null;
  pct_of_income: number | null;
}

export interface ComparativeFinancialReport {
  report_type: string;
  current_label: string;
  prior_label: string;
  current_total_cents: number;
  prior_total_cents: number;
  rows: ComparativeReportRow[];
}

export interface CustomReportTemplate {
  id: string;
  name: string;
  report_type: string;
  config_json: string;
  created_at: string;
  updated_at: string;
}

export interface SaveCustomReportTemplateInput {
  id?: string | null;
  name: string;
  report_type: string;
  config_json: string;
}

export interface EntityCrmNote {
  id: string;
  entity_type: string;
  entity_id: string;
  note_type: string;
  body: string;
  due_date: string | null;
  completed: boolean;
  created_at: string;
}

export interface NewEntityCrmNoteInput {
  entity_type: string;
  entity_id: string;
  note_type: string;
  body: string;
  due_date?: string | null;
}

export interface EntityCenterTxnRow {
  id: string;
  doc_type: string;
  doc_number: string;
  txn_date: string;
  amount_cents: number;
  open_balance_cents: number;
  status: string;
  memo: string;
}

export interface EntityCenterDossier {
  entity_type: string;
  entity_id: string;
  display_name: string;
  subtitle: string;
  email: string;
  phone: string;
  address: string;
  open_balance_cents: number;
  transactions: EntityCenterTxnRow[];
  notes: EntityCrmNote[];
  attachments_count: number;
}

export interface BatchEnterRow {
  txn_date: string;
  doc_number: string;
  counterparty: string;
  primary_account_id: string;
  offset_account_id: string;
  amount_cents: number;
  memo: string;
}

export interface BatchEnterInput {
  txn_type: string;
  rows: BatchEnterRow[];
}

export interface BatchEnterResult {
  created_count: number;
  created_entry_ids: string[];
  errors: string[];
}

export interface CdrCheckItem {
  code: string;
  severity: string;
  title: string;
  count: number;
  amount_cents: number;
  detail: string;
}

export interface ClientDataReviewReport {
  as_of_date: string;
  checks: CdrCheckItem[];
  total_issues: number;
}

export interface BulkCleanupResult {
  affected_count: number;
  total_amount_cents: number;
  journal_entry_ids: string[];
  summary: string;
}

export interface VoidedDeletedRow {
  id: string;
  action: string;
  entity_type: string;
  entity_id: string;
  summary: string;
  actor: string;
  timestamp: string;
  diff_json: string | null;
}

// ── Multi-Warehouse Advanced Inventory & Granular RBAC ──

export interface WarehouseRecord {
  id: string;
  code: string;
  name: string;
  address: string;
  is_default: boolean;
  active: boolean;
}

export interface UpsertWarehouseInput {
  id?: string | null;
  code: string;
  name: string;
  address: string;
  is_default: boolean;
  active: boolean;
}

export interface SetWarehouseStockInput {
  warehouse_id: string;
  item_id: string;
  bin_location: string;
  qty_on_hand: number;
  reorder_point: number;
  unit_cost_cents: number;
}

export interface WarehouseStockRow {
  warehouse_id: string;
  warehouse_name: string;
  item_id: string;
  item_name: string;
  sku: string;
  bin_location: string;
  qty_on_hand: number;
  reorder_point: number;
  unit_cost_cents: number;
  valuation_cents: number;
  below_reorder: boolean;
}

export interface WarehouseStockMatrix {
  costing_method: string;
  total_qty: number;
  total_valuation_cents: number;
  shortage_count: number;
  rows: WarehouseStockRow[];
}

export interface WarehouseTransferInput {
  transfer_date: string;
  from_warehouse_id: string;
  to_warehouse_id: string;
  item_id: string;
  qty: number;
  memo: string;
}

export interface WarehouseTransferRecord {
  id: string;
  transfer_date: string;
  from_warehouse_id: string;
  to_warehouse_id: string;
  item_id: string;
  qty: number;
  unit_cost_cents: number;
  memo: string;
}

export interface LandedCostAllocationLine {
  item_id: string;
  warehouse_id: string;
  weight_or_value: number;
}

export interface LandedCostInput {
  applied_date: string;
  bill_ref: string;
  cost_category: string;
  total_cost_cents: number;
  inventory_asset_account_id: string;
  offset_account_id: string;
  allocations: LandedCostAllocationLine[];
}

export interface LandedCostRecord {
  id: string;
  applied_date: string;
  bill_ref: string;
  cost_category: string;
  total_cost_cents: number;
  journal_entry_id: string;
  allocated_items_json: string;
}

export interface ReorderPoLineSummary {
  item_id: string;
  item_name: string;
  warehouse_name: string;
  order_qty: number;
  unit_cost_cents: number;
  line_total_cents: number;
}

export interface ReorderPoGenerationResult {
  po_id: string;
  po_number: string;
  vendor_id: string;
  total_cents: number;
  lines: ReorderPoLineSummary[];
}

export interface RoleModulePermission {
  role: string;
  module: string;
  can_view: boolean;
  can_create: boolean;
  can_edit: boolean;
  can_delete: boolean;
  can_approve: boolean;
}

export interface SaveRolePermissionInput {
  role: string;
  module: string;
  can_view: boolean;
  can_create: boolean;
  can_edit: boolean;
  can_delete: boolean;
  can_approve: boolean;
}

// ── Pillar 2: Tax .TXF Export, CPA Close Binder & Multi-Jurisdiction Sales Tax / Nexus ──

export interface CpaCloseBinderResult {
  file_name: string;
  zip_base64: string;
  size_bytes: number;
  sha256: string;
  included_files: string[];
  generated_at: string;
}

export interface SalesTaxJurisdiction {
  id: string;
  state_code: string;
  county: string;
  city: string;
  jurisdiction_name: string;
  state_rate_bps: number;
  county_rate_bps: number;
  city_rate_bps: number;
  special_rate_bps: number;
  combined_rate_bps: number;
  filing_frequency: string;
  active: boolean;
  created_at: string;
}

export interface UpsertSalesTaxJurisdictionInput {
  id?: string | null;
  state_code: string;
  county?: string | null;
  city?: string | null;
  jurisdiction_name: string;
  state_rate_bps: number;
  county_rate_bps: number;
  city_rate_bps: number;
  special_rate_bps: number;
  filing_frequency?: string | null;
  active?: boolean | null;
}

export interface SalesTaxNexusStateRow {
  state_code: string;
  state_name: string;
  sales_threshold_cents: number;
  txn_threshold: number;
  period_rule: string;
  registered: boolean;
  registration_id: string;
  sales_cents: number;
  txn_count: number;
  pct_sales_threshold: number;
  pct_txn_threshold: number;
  status: string;
  updated_at: string;
}

export interface SalesTaxNexusReport {
  start_date: string;
  end_date: string;
  total_sales_cents: number;
  total_txn_count: number;
  unmapped_sales_cents: number;
  unmapped_txn_count: number;
  exceeded_count: number;
  approaching_count: number;
  registered_count: number;
  states: SalesTaxNexusStateRow[];
}

export interface UpsertSalesTaxNexusStateInput {
  state_code: string;
  state_name: string;
  sales_threshold_cents: number;
  txn_threshold: number;
  period_rule?: string | null;
  registered: boolean;
  registration_id?: string | null;
}

export interface SalesTaxFilingWorksheetRow {
  state_code: string;
  jurisdiction_id: string | null;
  jurisdiction_name: string;
  filing_frequency: string;
  combined_rate_bps: number;
  invoice_count: number;
  gross_sales_cents: number;
  taxable_sales_cents: number;
  exempt_sales_cents: number;
  tax_collected_cents: number;
  estimated_tax_due_cents: number;
  variance_cents: number;
}

export interface SalesTaxFilingWorksheet {
  start_date: string;
  end_date: string;
  total_gross_sales_cents: number;
  total_taxable_sales_cents: number;
  total_exempt_sales_cents: number;
  total_tax_collected_cents: number;
  total_estimated_tax_due_cents: number;
  total_variance_cents: number;
  rows: SalesTaxFilingWorksheetRow[];
}

// ── Pillar 3: Visual Invoice Designer, Pay-Now Links & Recurring Automation ──

export interface InvoiceBrandTemplate {
  form_type: string;
  logo_data_url: string;
  primary_color: string;
  accent_color: string;
  font_family: string;
  show_logo: boolean;
  show_item_col: boolean;
  show_qty_col: boolean;
  show_rate_col: boolean;
  show_tax_col: boolean;
  show_memo: boolean;
  show_qr_payment: boolean;
  header_title: string;
  footer_note: string;
  payment_instructions: string;
  updated_at: string;
}

export interface PaymentLinkSettings {
  id: string;
  provider: string;
  stripe_payment_link_base: string;
  paypal_me_handle: string;
  ach_bank_name: string;
  ach_routing_masked: string;
  ach_account_masked: string;
  ach_instructions: string;
  custom_pay_url_template: string;
  enabled: boolean;
  updated_at: string;
}

export interface ResolvedInvoicePayLink {
  invoice_number: string;
  amount_cents: number;
  pay_url: string | null;
  provider: string;
  ach_summary: string | null;
}

export interface RecurringBillingSchedule {
  id: string;
  customer_id: string;
  customer_name: string;
  template_name: string;
  frequency: string;
  next_run_date: string;
  days_until_due: number;
  auto_send_email: boolean;
  active: boolean;
  lines_json: string;
  memo: string;
  last_run_at: string | null;
  total_runs: number;
  created_at: string;
}

export interface UpsertRecurringBillingScheduleInput {
  id?: string | null;
  customer_id: string;
  customer_name: string;
  template_name: string;
  frequency: string;
  next_run_date: string;
  days_until_due: number;
  auto_send_email: boolean;
  active: boolean;
  lines_json: string;
  memo: string;
}

export interface AutomationRunnerSettings {
  id: string;
  recurring_enabled: boolean;
  reminders_enabled: boolean;
  reminder_buckets_csv: string;
  auto_send_smtp: boolean;
  last_recurring_run_at: string | null;
  last_reminder_run_at: string | null;
  updated_at: string;
}

export interface AutomationRunHistoryEntry {
  id: string;
  job_type: string;
  dry_run: boolean;
  items_processed: number;
  items_emailed: number;
  summary: string;
  details_json: string;
  created_at: string;
}

export interface AutomationBatchItemPreview {
  entity_id: string;
  label: string;
  customer_name: string;
  customer_email: string;
  amount_cents: number;
  due_date: string;
  bucket_days: number | null;
  pay_url: string | null;
  would_email: boolean;
  created_doc_number: string | null;
  next_run_date: string | null;
  status: string;
  note: string;
}

export interface AutomationBatchRunResult {
  job_type: string;
  dry_run: boolean;
  as_of_date: string;
  items_processed: number;
  items_emailed: number;
  summary: string;
  history_id: string | null;
  items: AutomationBatchItemPreview[];
}

// ── Pillar 4: Security Vault, Off-Site Encrypted Backups & RBAC Auth Attribution ──

export interface SecurityVaultStatus {
  configured: boolean;
  unlocked: boolean;
  idle_timeout_minutes: number;
  encrypt_secrets_at_rest: boolean;
  encrypted_secret_count: number;
}

export interface OffsiteBackupTargetSummary {
  id: string;
  name: string;
  target_type: string;
  endpoint_url: string;
  bucket_or_path: string;
  region: string;
  access_key: string;
  secret_key_masked: string;
  backup_passphrase_masked: string;
  has_secret_key: boolean;
  has_backup_passphrase: boolean;
  retention_count: number;
  schedule_frequency: string;
  enabled: boolean;
  last_backup_at: string | null;
  last_status: string | null;
  updated_at: string;
}

export interface UpsertOffsiteBackupTargetInput {
  id?: string | null;
  name: string;
  target_type: string;
  endpoint_url?: string | null;
  bucket_or_path: string;
  region?: string | null;
  access_key?: string | null;
  secret_key?: string | null;
  backup_passphrase?: string | null;
  retention_count?: number | null;
  schedule_frequency?: string | null;
  enabled?: boolean | null;
}

export interface OffsiteBackupRunRecord {
  id: string;
  target_id: string;
  target_name: string;
  file_name: string;
  size_bytes: number;
  sha256: string;
  status: string;
  message: string;
  created_at: string;
}

export interface ActiveUserSession {
  user_id: string;
  username: string;
  display_name: string;
  role: string;
  signed_in_at: string;
}

export interface AttributedAuditLogEntry {
  id: string;
  event_type: string;
  entity_type: string;
  entity_id: string;
  summary: string;
  created_at: string;
  actor_user_id: string | null;
  actor_username: string | null;
  actor_role: string | null;
}

// ── Pillar 5: Global Command Palette, Receipt Auto-Match, Envelopes, Subscriptions & FIRE ──

export interface PaletteSearchResult {
  entity_type: string;
  id: string;
  title: string;
  subtitle: string;
  amount_cents: number | null;
  target_tab: string;
}

export interface ReceiptBankFeedMatch {
  attachment_id: string;
  attachment_file_name: string;
  attachment_entity_type: string;
  attachment_entity_id: string;
  attachment_created_at: string;
  extracted_date: string | null;
  extracted_amount_cents: number | null;
  bank_feed_item_id: string;
  bank_posted_date: string;
  bank_payee_name: string;
  bank_memo: string;
  bank_amount_cents: number;
  bank_status: string;
  matched_journal_entry_id: string | null;
  date_diff_days: number | null;
  amount_diff_cents: number | null;
  confidence: number;
  match_reason: string;
}

export interface ReceiptMatchConfirmResult {
  match_id: string;
  attachment_id: string;
  bank_feed_item_id: string;
  journal_entry_id: string | null;
  linked_entity_type: string;
  linked_entity_id: string;
  confidence: number;
  matched_at: string;
}

export interface UpsertBudgetEnvelopeInput {
  id?: string | null;
  name: string;
  category_account_id?: string | null;
  monthly_target_cents: number;
  rollover_enabled: boolean;
  color?: string | null;
  sort_order?: number | null;
}

export interface BudgetEnvelopeSummary {
  id: string;
  name: string;
  category_account_id: string | null;
  category_account_name: string | null;
  monthly_target_cents: number;
  rollover_enabled: boolean;
  color: string;
  sort_order: number;
  rollover_cents: number;
  assigned_cents: number;
  spent_cents: number;
  available_cents: number;
  created_at: string;
}

export interface EnvelopeBudgetMonthReport {
  month_ym: string;
  inflow_cents: number;
  total_assigned_cents: number;
  total_spent_cents: number;
  total_rollover_cents: number;
  total_available_cents: number;
  ready_to_assign_cents: number;
  envelopes: BudgetEnvelopeSummary[];
}

export interface DetectedSubscription {
  merchant_key: string;
  merchant_name: string;
  source_kind: string;
  cadence: string;
  avg_interval_days: number;
  occurrence_count: number;
  first_date: string;
  last_date: string;
  next_expected_date: string;
  previous_amount_cents: number;
  latest_amount_cents: number;
  monthly_equivalent_cents: number;
  annual_cost_cents: number;
  price_hike_detected: boolean;
  price_hike_pct: number;
  extra_annual_cost_cents: number;
}

export interface SubscriptionAuditReport {
  lookback_days: number;
  cutoff_date: string;
  total_subscriptions: number;
  price_hike_count: number;
  total_monthly_equivalent_cents: number;
  total_annual_cost_cents: number;
  total_extra_annual_cost_cents: number;
  subscriptions: DetectedSubscription[];
}

export interface FireSimulationInput {
  current_age: number;
  target_retirement_age: number;
  current_portfolio_cents: number;
  annual_contribution_cents: number;
  annual_expenses_cents: number;
  expected_annual_return_pct: number;
  inflation_rate_pct: number;
  safe_withdrawal_rate_pct: number;
}

export interface FireProjectionYear {
  year_index: number;
  age: number;
  starting_balance_cents: number;
  contribution_cents: number;
  investment_growth_cents: number;
  ending_balance_cents: number;
  fire_target_cents: number;
  funded_pct: number;
  reached_fire: boolean;
}

export interface FireSimulationResult {
  fire_number_cents: number;
  lean_fire_cents: number;
  fat_fire_cents: number;
  coast_fire_cents: number;
  real_annual_return_pct: number;
  projected_fire_age: number | null;
  years_to_fire: number | null;
  safe_monthly_withdrawal_at_target_cents: number;
  projections: FireProjectionYear[];
}

// ── Area 1: Accounting Workflows (Credit Cards, NSF, Amortization, Batch Invoicing, Consolidation) ──

export interface CreditCardTxnRecord {
  id: string;
  card_account_id: string;
  card_account_name: string;
  txn_type: string;
  txn_date: string;
  vendor_id: string | null;
  payee_name: string;
  ref_no: string;
  expense_account_id: string;
  expense_account_name: string;
  amount_cents: number;
  memo: string;
  customer_job_id: string | null;
  is_billable: boolean;
  markup_pct: number;
  journal_entry_id: string | null;
  reconciled: boolean;
  created_at: string;
}

export interface NewCreditCardTxnInput {
  card_account_id: string;
  txn_type: string;
  txn_date: string;
  vendor_id?: string | null;
  payee_name: string;
  ref_no: string;
  expense_account_id: string;
  amount_cents: number;
  memo: string;
  customer_job_id?: string | null;
  is_billable: boolean;
  markup_pct: number;
}

export interface ReconcileCreditCardPayInput {
  card_account_id: string;
  statement_date: string;
  statement_ending_balance_cents: number;
  txn_ids: string[];
  payment_action: string;
  payment_amount_cents: number;
  bank_account_id?: string | null;
  vendor_id?: string | null;
  payment_date?: string | null;
  due_date?: string | null;
  ref_no: string;
  memo: string;
}

export interface ReconcileCreditCardResult {
  card_account_id: string;
  statement_date: string;
  reconciled_txn_count: number;
  net_reconciled_cents: number;
  payment_action: string;
  payment_amount_cents: number;
  payment_je_id: string | null;
  vendor_bill_id: string | null;
  vendor_bill_number: string | null;
}

export interface BouncedCheckNsfRecord {
  id: string;
  customer_payment_id: string;
  customer_id: string;
  customer_name: string;
  invoice_id: string | null;
  check_amount_cents: number;
  bank_nsf_fee_cents: number;
  customer_nsf_fee_cents: number;
  nsf_date: string;
  reversal_je_id: string | null;
  fee_invoice_id: string | null;
  memo: string;
  created_at: string;
}

export interface RecordBouncedCheckNsfInput {
  customer_payment_id: string;
  nsf_date: string;
  bank_account_id?: string | null;
  ar_account_id?: string | null;
  bank_fee_expense_account_id?: string | null;
  fee_income_account_id?: string | null;
  bank_nsf_fee_cents: number;
  customer_nsf_fee_cents: number;
  memo: string;
}

export interface CreateAmortizationScheduleInput {
  name: string;
  schedule_type: string;
  source_account_id: string;
  target_account_id: string;
  total_amount_cents: number;
  start_date: string;
  months: number;
  memo: string;
}

export interface AmortizationScheduleRecord {
  id: string;
  name: string;
  schedule_type: string;
  source_account_id: string;
  source_account_name: string;
  target_account_id: string;
  target_account_name: string;
  total_amount_cents: number;
  start_date: string;
  months: number;
  posted_months: number;
  posted_amount_cents: number;
  remaining_amount_cents: number;
  status: string;
  memo: string;
  created_at: string;
}

export interface AmortizationPeriodPreview {
  period_number: number;
  period_date: string;
  amount_cents: number;
  cumulative_cents: number;
  remaining_cents: number;
  posted: boolean;
  journal_entry_id: string | null;
}

export interface AmortizationBatchPostedItem {
  kind: string;
  reference_id: string;
  name: string;
  period_date: string;
  amount_cents: number;
  journal_entry_id: string | null;
}

export interface AmortizationBatchPostResult {
  as_of_date: string;
  dry_run: boolean;
  amortization_posted_count: number;
  amortization_total_cents: number;
  depreciation_posted_count: number;
  depreciation_total_cents: number;
  items: AmortizationBatchPostedItem[];
}

export interface BatchInvoiceTemplateLine {
  item_id: string | null;
  item_name: string;
  description: string;
  quantity_hundredths: number;
  unit_price_cents: number;
  income_account_id: string | null;
  class_name: string | null;
  is_taxable: boolean;
}

export interface BatchInvoicingInput {
  mode: string;
  invoice_date: string;
  due_date: string;
  terms: string;
  ar_account_id?: string | null;
  tax_rate_bps: number;
  memo: string;
  customer_message: string;
  post_immediately: boolean;
  dry_run: boolean;
  customer_ids: string[];
  template_lines: BatchInvoiceTemplateLine[];
  default_income_account_id?: string | null;
}

export interface BatchInvoiceCreatedRow {
  customer_id: string;
  customer_name: string;
  invoice_id: string | null;
  invoice_number: string | null;
  line_count: number;
  subtotal_cents: number;
  tax_cents: number;
  total_cents: number;
  time_entry_ids: string[];
}

export interface BatchInvoicingResult {
  mode: string;
  dry_run: boolean;
  invoice_count: number;
  total_billed_cents: number;
  invoices: BatchInvoiceCreatedRow[];
}

export interface ConsolidatedEliminationInput {
  account_code: string;
  description: string;
  amount_cents: number;
}

export interface ConsolidatedReportInput {
  company_db_paths: string[];
  start_date: string;
  end_date: string;
  as_of_date: string;
  basis: string;
  eliminations: ConsolidatedEliminationInput[];
}

export interface ConsolidatedCompanyColumn {
  company_id: string;
  company_name: string;
  source_path: string | null;
  is_primary: boolean;
}

export interface ConsolidatedLineRow {
  account_code: string;
  account_name: string;
  account_type: string;
  account_subtype: string;
  company_amounts_cents: number[];
  combined_cents: number;
  elimination_cents: number;
  consolidated_cents: number;
}

export interface ConsolidatedEliminationApplied {
  account_code: string;
  description: string;
  elimination_cents: number;
  section: string;
}

export interface ConsolidatedFinancialReport {
  start_date: string;
  end_date: string;
  as_of_date: string;
  basis: string;
  companies: ConsolidatedCompanyColumn[];
  pl_rows: ConsolidatedLineRow[];
  pl_total_income_cents: number;
  pl_total_expense_cents: number;
  pl_net_income_cents: number;
  bs_rows: ConsolidatedLineRow[];
  bs_total_assets_cents: number;
  bs_total_liabilities_cents: number;
  bs_total_equity_cents: number;
  bs_total_liabilities_and_equity_cents: number;
  bs_balanced: boolean;
  total_eliminations_count: number;
  eliminations_applied: ConsolidatedEliminationApplied[];
}

// ── Area 2: Contractor Jobs, Retainers, WIP, Billable Expenses & COI Compliance ──

export interface NewCustomerRetainerInput {
  customer_id: string;
  received_date: string;
  amount_cents: number;
  bank_account_id?: string | null;
  liability_account_id?: string | null;
  reference_number: string;
  memo: string;
}

export interface CustomerRetainerRecord {
  id: string;
  retainer_number: string;
  customer_id: string;
  customer_name: string;
  received_date: string;
  bank_account_id: string;
  liability_account_id: string;
  original_amount_cents: number;
  drawn_amount_cents: number;
  remaining_cents: number;
  status: string;
  reference_number: string;
  memo: string;
  journal_entry_id: string;
  created_at: string;
}

export interface RetainerDrawdownInput {
  retainer_id: string;
  drawdown_date: string;
  amount_cents: number;
  offset_account_id?: string | null;
  invoice_id?: string | null;
  memo: string;
}

export interface RetainerDrawdownRecord {
  id: string;
  retainer_id: string;
  drawdown_date: string;
  amount_cents: number;
  offset_account_id: string;
  invoice_id: string | null;
  invoice_number: string | null;
  memo: string;
  journal_entry_id: string;
  created_at: string;
}

export interface RetainerStatementLine {
  entry_date: string;
  entry_type: string;
  reference: string;
  description: string;
  deposit_cents: number;
  drawdown_cents: number;
  running_balance_cents: number;
  journal_entry_id: string;
}

export interface RetainerActivityStatement {
  retainer: CustomerRetainerRecord;
  drawdowns: RetainerDrawdownRecord[];
  total_deposited_cents: number;
  total_drawn_cents: number;
  ending_balance_cents: number;
  lines: RetainerStatementLine[];
}

export interface UpsertJobCostBudgetInput {
  customer_job_id: string;
  estimated_revenue_cents: number;
  estimated_cost_cents: number;
  estimated_labor_cents: number;
  estimated_materials_cents: number;
  estimated_subcontractor_cents: number;
  notes: string;
}

export interface JobCostBudgetRow {
  customer_job_id: string;
  customer_job_name: string;
  estimated_revenue_cents: number;
  estimated_cost_cents: number;
  estimated_labor_cents: number;
  estimated_materials_cents: number;
  estimated_subcontractor_cents: number;
  notes: string;
  updated_at: string;
}

export interface NewJobChangeOrderInput {
  customer_job_id: string;
  co_number?: string | null;
  order_date: string;
  description: string;
  revenue_delta_cents: number;
  cost_delta_cents: number;
  status: string;
  approved_by: string;
}

export interface JobChangeOrderRecord {
  id: string;
  co_number: string;
  customer_job_id: string;
  customer_job_name: string;
  order_date: string;
  description: string;
  revenue_delta_cents: number;
  cost_delta_cents: number;
  status: string;
  approved_by: string;
  created_at: string;
}

export interface JobWipReport {
  customer_job_id: string;
  customer_job_name: string;
  as_of_date: string;
  original_estimated_revenue_cents: number;
  original_estimated_cost_cents: number;
  approved_co_revenue_cents: number;
  approved_co_cost_cents: number;
  approved_co_count: number;
  pending_co_count: number;
  revised_estimated_revenue_cents: number;
  revised_estimated_cost_cents: number;
  actual_bill_cost_cents: number;
  actual_disbursement_cost_cents: number;
  actual_billable_expense_cost_cents: number;
  actual_je_cost_cents: number;
  actual_total_cost_cents: number;
  actual_billed_revenue_cents: number;
  unbilled_billable_expense_cents: number;
  percent_complete: number;
  earned_revenue_wip_cents: number;
  over_under_billing_cents: number;
  billing_status: string;
  estimated_gross_margin_cents: number;
  actual_gross_margin_cents: number;
  earned_gross_margin_cents: number;
  cost_variance_cents: number;
  margin_variance_cents: number;
  estimated_remaining_cost_cents: number;
}

export interface NewBillableExpenseInput {
  customer_job_id: string;
  vendor_id?: string | null;
  expense_date: string;
  expense_account_id?: string | null;
  income_account_id?: string | null;
  description: string;
  cost_cents: number;
  markup_pct: number;
  source_ref: string;
}

export interface BillableExpenseItem {
  id: string;
  customer_job_id: string;
  customer_job_name: string;
  vendor_id: string | null;
  vendor_name: string | null;
  expense_date: string;
  expense_account_id: string;
  income_account_id: string;
  description: string;
  cost_cents: number;
  markup_pct: number;
  billable_amount_cents: number;
  billing_status: string;
  invoice_id: string | null;
  source_ref: string;
  created_at: string;
}

export interface InvoiceBillableExpensesInput {
  customer_job_id: string;
  item_ids: string[];
  invoice_date: string;
  due_date: string;
  terms: string;
  tax_rate_bps: number;
  memo: string;
  customer_message: string;
  post_immediately: boolean;
}

export interface UpsertVendorCertInput {
  id?: string | null;
  vendor_id: string;
  cert_type: string;
  policy_or_license_number: string;
  carrier_or_issuer: string;
  coverage_limit_cents: number;
  effective_date: string;
  expiration_date: string;
  notes: string;
}

export interface VendorComplianceCert {
  id: string;
  vendor_id: string;
  vendor_name: string;
  cert_type: string;
  policy_or_license_number: string;
  carrier_or_issuer: string;
  coverage_limit_cents: number;
  effective_date: string;
  expiration_date: string;
  status: string;
  days_until_expiry: number;
  notes: string;
  updated_at: string;
}

// ── Area 3: Inventory Fulfillment (Cycle Counts, Barcodes, Drop-Ship, Backorders, Serials & Recall) ──

export interface InventoryCycleCountSummary {
  id: string;
  count_number: string;
  warehouse_id: string | null;
  warehouse_name: string | null;
  count_date: string;
  status: string;
  notes: string;
  line_count: number;
  counted_line_count: number;
  total_variance_value_cents: number;
  adjustment_journal_entry_id: string | null;
  created_at: string;
  posted_at: string | null;
}

export interface InventoryCycleCountLine {
  id: string;
  cycle_count_id: string;
  item_id: string;
  item_name: string;
  sku: string;
  warehouse_id: string | null;
  warehouse_name: string | null;
  system_qty: number;
  counted_qty: number | null;
  unit_cost_cents: number;
  variance_qty: number;
  variance_value_cents: number;
  notes: string;
}

export interface InventoryCycleCountDetail {
  summary: InventoryCycleCountSummary;
  lines: InventoryCycleCountLine[];
}

export interface UpdateCycleCountLineInput {
  line_id?: string | null;
  item_id?: string | null;
  warehouse_id?: string | null;
  counted_qty: number;
  notes?: string | null;
}

export interface ItemBarcodeRecord {
  item_id: string;
  item_name: string;
  sku: string;
  barcode_value: string;
  barcode_format: string;
  sales_price_cents: number;
  quantity_on_hand: number;
  updated_at: string;
}

export interface CreateDropShipPoInput {
  sales_order_id: string;
  vendor_id: string;
  po_date: string;
  expected_date: string;
  ship_to_name?: string | null;
  ship_to_address?: string | null;
  memo?: string | null;
  default_unit_cost_cents?: number | null;
}

export interface DropShipOrderRecord {
  id: string;
  sales_order_id: string;
  so_number: string;
  purchase_order_id: string;
  po_number: string;
  vendor_id: string;
  vendor_name: string;
  customer_id: string;
  customer_name: string;
  ship_to_name: string;
  ship_to_address: string;
  order_date: string;
  status: string;
  total_cost_cents: number;
  memo: string;
  created_at: string;
}

export interface BackorderSalesLine {
  sales_order_id: string;
  so_number: string;
  customer_id: string;
  customer_name: string;
  ship_date: string;
  item_id: string | null;
  item_name: string;
  ordered_qty: number;
  fulfilled_qty: number;
  open_qty: number;
  unit_price_cents: number;
  open_amount_cents: number;
}

export interface BackorderPoLine {
  po_id: string;
  po_number: string;
  vendor_id: string;
  vendor_name: string;
  expected_date: string;
  item_id: string | null;
  item_name: string;
  ordered_qty: number;
  received_qty: number;
  open_qty: number;
  unit_cost_cents: number;
  open_amount_cents: number;
}

export interface BackorderReport {
  sales_backorder_line_count: number;
  sales_backorder_total_qty: number;
  sales_backorder_total_cents: number;
  po_backorder_line_count: number;
  po_backorder_total_qty: number;
  po_backorder_total_cents: number;
  sales_order_lines: BackorderSalesLine[];
  purchase_order_lines: BackorderPoLine[];
  generated_at: string;
}

export interface RegisterSerialNumbersInput {
  item_id: string;
  serial_numbers: string[];
  lot_number?: string | null;
  warehouse_id?: string | null;
  received_date: string;
  notes?: string | null;
}

export interface InventorySerialRecord {
  id: string;
  item_id: string;
  item_name: string;
  sku: string;
  serial_number: string;
  lot_number: string;
  warehouse_id: string | null;
  warehouse_name: string | null;
  status: string;
  received_date: string;
  sold_date: string | null;
  customer_id: string | null;
  customer_name: string | null;
  invoice_id: string | null;
  invoice_number: string | null;
  notes: string;
  created_at: string;
}

export interface RecallAffectedCustomer {
  customer_id: string;
  customer_name: string;
  customer_email: string;
  customer_phone: string;
  serial_count: number;
  serial_numbers: string[];
}

export interface RecallAffectedInvoice {
  invoice_id: string;
  invoice_number: string;
  invoice_date: string;
  customer_name: string;
  serial_numbers: string[];
}

export interface RecallWarehouseStock {
  item_id: string;
  item_name: string;
  warehouse_id: string | null;
  warehouse_name: string;
  serial_count: number;
  warehouse_qty_on_hand: number;
}

export interface RecallTraceReport {
  query: string;
  matched_serial_count: number;
  in_stock_count: number;
  sold_count: number;
  quarantined_count: number;
  serials: InventorySerialRecord[];
  affected_customers: RecallAffectedCustomer[];
  affected_invoices: RecallAffectedInvoice[];
  warehouse_stock: RecallWarehouseStock[];
  generated_at: string;
}

// ── Area 4: Payroll & Time Tracking (Pay Stubs, Timesheets, Benefits, State Tax & Workers Comp) ──

export interface PayStubBenefitLine {
  benefit_id: string;
  name: string;
  benefit_type: string;
  is_pre_tax: boolean;
  employee_amount_cents: number;
  employer_match_cents: number;
}

export interface EmployeePayStub {
  id: string;
  source_type: string;
  employee_id: string;
  employee_name: string;
  role_title: string;
  check_number: string;
  pay_date: string;
  period_start: string;
  period_end: string;
  filing_status: string;
  pay_year: number;
  gross_pay_cents: number;
  pre_tax_401k_cents: number;
  pre_tax_health_cents: number;
  pre_tax_deductions_cents: number;
  federal_taxable_cents: number;
  federal_withholding_cents: number;
  state_withholding_cents: number;
  social_security_cents: number;
  medicare_cents: number;
  additional_medicare_cents: number;
  post_tax_deductions_cents: number;
  employer_match_cents: number;
  total_employer_tax_cents: number;
  net_pay_cents: number;
  ytd_gross_cents: number;
  ytd_pre_tax_deductions_cents: number;
  ytd_federal_withholding_cents: number;
  ytd_state_withholding_cents: number;
  ytd_social_security_cents: number;
  ytd_medicare_cents: number;
  ytd_post_tax_deductions_cents: number;
  ytd_employer_match_cents: number;
  ytd_net_pay_cents: number;
  pto_accrued_hours: number;
  pto_used_hours: number;
  pto_balance_after_hours: number;
  journal_entry_id: string;
  benefit_lines: PayStubBenefitLine[];
}

export interface WeeklyTimesheetRowInput {
  id?: string | null;
  customer_id?: string | null;
  service_item_id?: string | null;
  description: string;
  hourly_rate_cents: number;
  is_billable: boolean;
  mon_hours: number;
  tue_hours: number;
  wed_hours: number;
  thu_hours: number;
  fri_hours: number;
  sat_hours: number;
  sun_hours: number;
}

export interface WeeklyTimesheetRow {
  id: string;
  employee_id: string;
  week_start_date: string;
  line_order: number;
  customer_id: string | null;
  customer_name: string;
  service_item_id: string | null;
  service_item_name: string;
  description: string;
  hourly_rate_cents: number;
  is_billable: boolean;
  mon_hours: number;
  tue_hours: number;
  wed_hours: number;
  thu_hours: number;
  fri_hours: number;
  sat_hours: number;
  sun_hours: number;
  row_total_hours: number;
  status: string;
  synced_at: string | null;
}

export interface WeeklyTimesheetReport {
  employee_id: string;
  employee_name: string;
  week_start_date: string;
  week_end_date: string;
  status: string;
  rows: WeeklyTimesheetRow[];
  daily_totals: [number, number, number, number, number, number, number];
  total_hours: number;
  billable_hours: number;
  non_billable_hours: number;
  regular_hours: number;
  overtime_hours: number;
  estimated_billable_cents: number;
}

export interface WeeklyTimesheetSyncResult {
  employee_id: string;
  employee_name: string;
  week_start_date: string;
  week_end_date: string;
  created_time_entry_ids: string[];
  synced_entry_count: number;
  total_hours: number;
  regular_hours: number;
  overtime_hours: number;
  billable_hours: number;
  non_billable_hours: number;
}

export interface EmployeeBenefitDeduction {
  id: string;
  employee_id: string;
  employee_name: string;
  name: string;
  benefit_type: string;
  calc_mode: string;
  amount_cents: number;
  rate_bps: number;
  is_pre_tax: boolean;
  employer_match_bps: number;
  employer_match_cap_bps: number;
  annual_cap_cents: number;
  ytd_deducted_cents: number;
  is_active: boolean;
  notes: string;
  created_at: string;
  updated_at: string;
}

export interface UpsertEmployeeBenefitInput {
  id?: string | null;
  employee_id: string;
  name: string;
  benefit_type: string;
  calc_mode: string;
  amount_cents: number;
  rate_bps: number;
  is_pre_tax: boolean;
  employer_match_bps: number;
  employer_match_cap_bps: number;
  annual_cap_cents: number;
  ytd_deducted_cents: number;
  is_active: boolean;
  notes: string;
}

export interface BenefitCalcLine {
  benefit_id: string;
  name: string;
  benefit_type: string;
  is_pre_tax: boolean;
  employee_deduction_cents: number;
  employer_match_cents: number;
  cap_limited: boolean;
}

export interface BenefitsAndStateTaxResult {
  employee_id: string;
  state_code: string;
  gross_cents: number;
  pre_tax_deductions_cents: number;
  state_taxable_wages_cents: number;
  post_tax_deductions_cents: number;
  garnishments_cents: number;
  employer_match_cents: number;
  state_income_tax_cents: number;
  state_sdi_cents: number;
  state_pfml_employee_cents: number;
  state_pfml_employer_cents: number;
  state_suta_employer_cents: number;
  total_state_employee_tax_cents: number;
  total_state_employer_tax_cents: number;
  total_employee_deductions_cents: number;
  estimated_net_after_benefits_and_state_cents: number;
  benefit_lines: BenefitCalcLine[];
}

export interface StatePayrollTaxRate {
  state_code: string;
  state_name: string;
  income_tax_bps: number;
  sdi_rate_bps: number;
  sdi_wage_cap_cents: number;
  pfml_employee_bps: number;
  pfml_employer_bps: number;
  suta_rate_bps: number;
  suta_wage_cap_cents: number;
  has_state_income_tax: boolean;
  updated_at: string;
}

export interface UpsertStatePayrollTaxRateInput {
  state_code: string;
  state_name: string;
  income_tax_bps: number;
  sdi_rate_bps: number;
  sdi_wage_cap_cents: number;
  pfml_employee_bps: number;
  pfml_employer_bps: number;
  suta_rate_bps: number;
  suta_wage_cap_cents: number;
  has_state_income_tax: boolean;
}

export interface WorkersCompClass {
  class_code: string;
  description: string;
  rate_per_100_cents: number;
  rate_bps: number;
  experience_mod_bps: number;
  is_active: boolean;
  updated_at: string;
}

export interface UpsertWorkersCompClassInput {
  class_code: string;
  description: string;
  rate_per_100_cents: number;
  experience_mod_bps: number;
  is_active: boolean;
}

export interface WorkersCompEmployeeRow {
  employee_id: string;
  employee_name: string;
  class_code: string;
  gross_payroll_cents: number;
  premium_cents: number;
}

export interface WorkersCompClassSummaryRow {
  class_code: string;
  description: string;
  rate_per_100_cents: number;
  experience_mod_bps: number;
  employee_count: number;
  total_payroll_cents: number;
  estimated_premium_cents: number;
}

export interface WorkersCompReport {
  start_date: string;
  end_date: string;
  total_payroll_cents: number;
  total_premium_cents: number;
  class_rows: WorkersCompClassSummaryRow[];
  employee_rows: WorkersCompEmployeeRow[];
}

// ── Area 5: Enterprise Controls (Merge Records, Spend Approvals & Custom Fields) ──

export interface MergeTableImpact {
  table_name: string;
  column_name: string;
  affected_rows: number;
}

export interface MergeRecordsPreview {
  entity_type: string;
  source_id: string;
  source_name: string;
  target_id: string;
  target_name: string;
  total_affected_rows: number;
  table_impacts: MergeTableImpact[];
  warnings: string[];
}

export interface MergeRecordsResult {
  entity_type: string;
  source_id: string;
  source_name: string;
  target_id: string;
  target_name: string;
  total_repointed_rows: number;
  table_impacts: MergeTableImpact[];
  source_removed: boolean;
  source_deactivated: boolean;
  completed_at: string;
}

export interface SpendApprovalRule {
  id: string;
  name: string;
  doc_type: string;
  threshold_cents: number;
  required_role: string;
  step_order: number;
  active: boolean;
  created_at: string;
  updated_at: string;
}

export interface UpsertSpendApprovalRuleInput {
  id?: string | null;
  name: string;
  doc_type: string;
  threshold_cents: number;
  required_role: string;
  step_order?: number | null;
  active?: boolean | null;
}

export interface SpendApprovalStepRecord {
  step_number: number;
  rule_id: string;
  rule_name: string;
  required_role: string;
  status: string;
  decided_by: string | null;
  decided_at: string | null;
  decision_note: string | null;
}

export interface SubmitSpendApprovalInput {
  doc_type: string;
  doc_id: string;
  doc_number?: string | null;
  amount_cents: number;
  vendor_or_payee?: string | null;
  memo?: string | null;
}

export interface SpendApprovalRequestRecord {
  id: string;
  doc_type: string;
  doc_id: string;
  doc_number: string;
  amount_cents: number;
  vendor_or_payee: string;
  memo: string;
  matched_rule_id: string | null;
  matched_rule_name: string | null;
  required_role: string | null;
  current_step: number;
  total_steps: number;
  steps: SpendApprovalStepRecord[];
  status: string;
  requested_by: string;
  decided_by: string | null;
  decided_at: string | null;
  decision_note: string | null;
  created_at: string;
  updated_at: string;
}

export interface CustomFieldDefinition {
  id: string;
  name: string;
  field_key: string;
  data_type: string;
  applies_to: string;
  dropdown_options: string[];
  is_required: boolean;
  active: boolean;
  sort_order: number;
  created_at: string;
  updated_at: string;
}

export interface UpsertCustomFieldDefinitionInput {
  id?: string | null;
  name: string;
  field_key?: string | null;
  data_type: string;
  applies_to: string;
  dropdown_options?: string[] | null;
  is_required?: boolean | null;
  active?: boolean | null;
  sort_order?: number | null;
}

export interface CustomFieldValueEntry {
  definition_id: string;
  name: string;
  field_key: string;
  data_type: string;
  applies_to: string;
  dropdown_options: string[];
  is_required: boolean;
  entity_type: string;
  entity_id: string;
  value_text: string;
  updated_at: string | null;
}

export interface SetCustomFieldValueInput {
  definition_id: string;
  value_text: string;
}

export interface CustomFieldReportEntityRow {
  entity_type: string;
  entity_id: string;
  entity_label: string;
  amount_cents: number;
}

export interface CustomFieldReportGroup {
  value: string;
  entity_count: number;
  total_amount_cents: number;
  entities: CustomFieldReportEntityRow[];
}

export interface CustomFieldSummaryReport {
  definition: CustomFieldDefinition;
  total_entities: number;
  grand_total_cents: number;
  groups: CustomFieldReportGroup[];
}
