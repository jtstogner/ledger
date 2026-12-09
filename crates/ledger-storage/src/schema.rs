pub const SQLITE_SCHEMA_DDL: &str = r#"
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

CREATE TABLE IF NOT EXISTS company_metadata (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    legal_name TEXT NOT NULL,
    currency_code TEXT NOT NULL DEFAULT 'USD',
    fiscal_year_start_month INTEGER NOT NULL DEFAULT 1,
    closing_date TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    account_type TEXT NOT NULL CHECK (account_type IN ('ASSET', 'LIABILITY', 'EQUITY', 'REVENUE', 'EXPENSE')),
    account_subtype TEXT NOT NULL,
    normal_balance TEXT NOT NULL CHECK (normal_balance IN ('DEBIT', 'CREDIT')),
    parent_id TEXT REFERENCES accounts(id) ON DELETE RESTRICT,
    description TEXT NOT NULL DEFAULT '',
    is_active INTEGER NOT NULL DEFAULT 1,
    is_system INTEGER NOT NULL DEFAULT 0,
    opening_balance_cents INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_accounts_code ON accounts(code);
CREATE INDEX IF NOT EXISTS idx_accounts_type ON accounts(account_type);
CREATE INDEX IF NOT EXISTS idx_accounts_parent ON accounts(parent_id);

CREATE TABLE IF NOT EXISTS customers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    company_name TEXT NOT NULL DEFAULT '',
    parent_id TEXT REFERENCES customers(id) ON DELETE RESTRICT,
    email TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    billing_address TEXT NOT NULL DEFAULT '',
    terms TEXT NOT NULL DEFAULT 'Net 30',
    credit_limit_cents INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS vendors (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    company_name TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    terms TEXT NOT NULL DEFAULT 'Net 30',
    tax_id TEXT NOT NULL DEFAULT '',
    is_1099_eligible INTEGER NOT NULL DEFAULT 0,
    default_expense_account_id TEXT REFERENCES accounts(id),
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS items (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    item_type TEXT NOT NULL DEFAULT 'SERVICE',
    description TEXT NOT NULL DEFAULT '',
    sales_price_cents INTEGER NOT NULL DEFAULT 0,
    purchase_cost_cents INTEGER NOT NULL DEFAULT 0,
    income_account_id TEXT REFERENCES accounts(id),
    expense_account_id TEXT REFERENCES accounts(id),
    asset_account_id TEXT REFERENCES accounts(id),
    is_taxable INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS classes (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    parent_id TEXT REFERENCES classes(id) ON DELETE RESTRICT,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS journal_entries (
    id TEXT PRIMARY KEY,
    entry_number TEXT NOT NULL UNIQUE,
    entry_date TEXT NOT NULL,
    memo TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL CHECK (status IN ('DRAFT', 'POSTED', 'VOIDED')),
    source_type TEXT NOT NULL DEFAULT 'GENERAL_JOURNAL',
    source_id TEXT,
    reversed_by_id TEXT REFERENCES journal_entries(id),
    created_at TEXT NOT NULL,
    posted_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_journal_entries_date ON journal_entries(entry_date);
CREATE INDEX IF NOT EXISTS idx_journal_entries_status ON journal_entries(status);

CREATE TABLE IF NOT EXISTS journal_lines (
    id TEXT PRIMARY KEY,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    description TEXT NOT NULL DEFAULT '',
    debit_cents INTEGER NOT NULL DEFAULT 0 CHECK (debit_cents >= 0),
    credit_cents INTEGER NOT NULL DEFAULT 0 CHECK (credit_cents >= 0),
    CHECK (NOT (debit_cents > 0 AND credit_cents > 0)),
    CHECK (debit_cents > 0 OR credit_cents > 0)
);

CREATE INDEX IF NOT EXISTS idx_journal_lines_entry ON journal_lines(journal_entry_id);
CREATE INDEX IF NOT EXISTS idx_journal_lines_account ON journal_lines(account_id);

CREATE TABLE IF NOT EXISTS invoices (
    id TEXT PRIMARY KEY,
    invoice_number TEXT NOT NULL UNIQUE,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    customer_name TEXT NOT NULL,
    invoice_date TEXT NOT NULL,
    due_date TEXT NOT NULL,
    terms TEXT NOT NULL DEFAULT 'Net 30',
    status TEXT NOT NULL CHECK (status IN ('DRAFT', 'OPEN', 'PARTIAL', 'PAID', 'VOIDED')),
    ar_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    memo TEXT NOT NULL DEFAULT '',
    customer_message TEXT NOT NULL DEFAULT '',
    subtotal_cents INTEGER NOT NULL DEFAULT 0,
    tax_rate_bps INTEGER NOT NULL DEFAULT 0,
    tax_cents INTEGER NOT NULL DEFAULT 0,
    total_cents INTEGER NOT NULL DEFAULT 0,
    amount_paid_cents INTEGER NOT NULL DEFAULT 0,
    balance_due_cents INTEGER NOT NULL DEFAULT 0,
    journal_entry_id TEXT REFERENCES journal_entries(id),
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_invoices_customer ON invoices(customer_id);
CREATE INDEX IF NOT EXISTS idx_invoices_status ON invoices(status);
CREATE INDEX IF NOT EXISTS idx_invoices_due_date ON invoices(due_date);

CREATE TABLE IF NOT EXISTS invoice_lines (
    id TEXT PRIMARY KEY,
    invoice_id TEXT NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    item_id TEXT REFERENCES items(id),
    item_name TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    quantity_hundredths INTEGER NOT NULL DEFAULT 100,
    unit_price_cents INTEGER NOT NULL DEFAULT 0,
    amount_cents INTEGER NOT NULL DEFAULT 0,
    income_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    class_name TEXT,
    is_taxable INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_invoice_lines_invoice ON invoice_lines(invoice_id);

CREATE TABLE IF NOT EXISTS bank_deposits (
    id TEXT PRIMARY KEY,
    deposit_number TEXT NOT NULL UNIQUE,
    deposit_date TEXT NOT NULL,
    bank_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    memo TEXT NOT NULL DEFAULT '',
    gross_deposit_cents INTEGER NOT NULL DEFAULT 0,
    fee_account_id TEXT REFERENCES accounts(id),
    fee_cents INTEGER NOT NULL DEFAULT 0,
    net_deposit_cents INTEGER NOT NULL DEFAULT 0,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS customer_payments (
    id TEXT PRIMARY KEY,
    payment_number TEXT NOT NULL UNIQUE,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    customer_name TEXT NOT NULL,
    payment_date TEXT NOT NULL,
    payment_method TEXT NOT NULL DEFAULT 'CHECK',
    reference_number TEXT NOT NULL DEFAULT '',
    deposit_to_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    total_amount_cents INTEGER NOT NULL DEFAULT 0,
    memo TEXT NOT NULL DEFAULT '',
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id),
    bank_deposit_id TEXT REFERENCES bank_deposits(id),
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_customer_payments_customer ON customer_payments(customer_id);
CREATE INDEX IF NOT EXISTS idx_customer_payments_deposit ON customer_payments(bank_deposit_id);

CREATE TABLE IF NOT EXISTS payment_allocations (
    id TEXT PRIMARY KEY,
    payment_id TEXT NOT NULL REFERENCES customer_payments(id) ON DELETE CASCADE,
    invoice_id TEXT NOT NULL REFERENCES invoices(id) ON DELETE RESTRICT,
    invoice_number TEXT NOT NULL,
    amount_cents INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_payment_allocations_payment ON payment_allocations(payment_id);
CREATE INDEX IF NOT EXISTS idx_payment_allocations_invoice ON payment_allocations(invoice_id);

CREATE TABLE IF NOT EXISTS vendor_bills (
    id TEXT PRIMARY KEY,
    bill_number TEXT NOT NULL UNIQUE,
    vendor_id TEXT NOT NULL REFERENCES vendors(id) ON DELETE RESTRICT,
    vendor_name TEXT NOT NULL,
    ref_no TEXT NOT NULL DEFAULT '',
    bill_date TEXT NOT NULL,
    due_date TEXT NOT NULL,
    terms TEXT NOT NULL DEFAULT 'Net 30',
    status TEXT NOT NULL CHECK (status IN ('DRAFT', 'OPEN', 'PARTIAL', 'PAID', 'VOIDED')),
    ap_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    memo TEXT NOT NULL DEFAULT '',
    total_cents INTEGER NOT NULL DEFAULT 0,
    amount_paid_cents INTEGER NOT NULL DEFAULT 0,
    balance_due_cents INTEGER NOT NULL DEFAULT 0,
    journal_entry_id TEXT REFERENCES journal_entries(id),
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_vendor_bills_vendor ON vendor_bills(vendor_id);
CREATE INDEX IF NOT EXISTS idx_vendor_bills_status ON vendor_bills(status);
CREATE INDEX IF NOT EXISTS idx_vendor_bills_due_date ON vendor_bills(due_date);

CREATE TABLE IF NOT EXISTS vendor_bill_lines (
    id TEXT PRIMARY KEY,
    bill_id TEXT NOT NULL REFERENCES vendor_bills(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    expense_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    item_id TEXT REFERENCES items(id),
    item_name TEXT,
    description TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL DEFAULT 0,
    customer_job_id TEXT REFERENCES customers(id),
    customer_job_name TEXT,
    is_billable INTEGER NOT NULL DEFAULT 0,
    class_name TEXT
);

CREATE INDEX IF NOT EXISTS idx_vendor_bill_lines_bill ON vendor_bill_lines(bill_id);

CREATE TABLE IF NOT EXISTS vendor_bill_payments (
    id TEXT PRIMARY KEY,
    payment_number TEXT NOT NULL UNIQUE,
    payment_date TEXT NOT NULL,
    payment_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    payment_method TEXT NOT NULL DEFAULT 'Check',
    reference_number TEXT NOT NULL DEFAULT '',
    memo TEXT NOT NULL DEFAULT '',
    total_amount_cents INTEGER NOT NULL DEFAULT 0,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS bill_payment_allocations (
    id TEXT PRIMARY KEY,
    bill_payment_id TEXT NOT NULL REFERENCES vendor_bill_payments(id) ON DELETE CASCADE,
    bill_id TEXT NOT NULL REFERENCES vendor_bills(id) ON DELETE RESTRICT,
    bill_number TEXT NOT NULL,
    vendor_name TEXT NOT NULL,
    applied_cents INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_bill_payment_alloc_payment ON bill_payment_allocations(bill_payment_id);
CREATE INDEX IF NOT EXISTS idx_bill_payment_alloc_bill ON bill_payment_allocations(bill_id);

CREATE TABLE IF NOT EXISTS direct_disbursements (
    id TEXT PRIMARY KEY,
    disbursement_type TEXT NOT NULL CHECK (disbursement_type IN ('CHECK', 'CREDIT_CARD')),
    doc_number TEXT NOT NULL UNIQUE,
    disbursement_date TEXT NOT NULL,
    payment_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    vendor_id TEXT REFERENCES vendors(id),
    payee_name TEXT NOT NULL,
    memo TEXT NOT NULL DEFAULT '',
    total_cents INTEGER NOT NULL DEFAULT 0,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS direct_disbursement_lines (
    id TEXT PRIMARY KEY,
    disbursement_id TEXT NOT NULL REFERENCES direct_disbursements(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    expense_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    description TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL DEFAULT 0,
    customer_job_id TEXT REFERENCES customers(id),
    customer_job_name TEXT,
    is_billable INTEGER NOT NULL DEFAULT 0,
    class_name TEXT
);

CREATE TABLE IF NOT EXISTS bank_feed_rules (
    id TEXT PRIMARY KEY,
    rule_name TEXT NOT NULL,
    match_text TEXT NOT NULL,
    direction TEXT NOT NULL DEFAULT 'ANY' CHECK (direction IN ('ANY', 'INFLOW', 'OUTFLOW')),
    assign_payee TEXT NOT NULL DEFAULT '',
    target_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    class_name TEXT,
    auto_clear INTEGER NOT NULL DEFAULT 1,
    priority INTEGER NOT NULL DEFAULT 10,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS bank_feed_items (
    id TEXT PRIMARY KEY,
    bank_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    fit_id TEXT NOT NULL,
    posted_date TEXT NOT NULL,
    payee_name TEXT NOT NULL DEFAULT '',
    memo TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL DEFAULT 0,
    trn_type TEXT NOT NULL DEFAULT 'OTHER',
    status TEXT NOT NULL DEFAULT 'FOR_REVIEW' CHECK (status IN ('FOR_REVIEW', 'MATCHED', 'ADDED', 'EXCLUDED')),
    matched_journal_entry_id TEXT REFERENCES journal_entries(id) ON DELETE SET NULL,
    matched_line_id TEXT REFERENCES journal_lines(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    UNIQUE(bank_account_id, fit_id)
);

CREATE INDEX IF NOT EXISTS idx_bank_feed_items_account ON bank_feed_items(bank_account_id);
CREATE INDEX IF NOT EXISTS idx_bank_feed_items_status ON bank_feed_items(status);

CREATE TABLE IF NOT EXISTS bank_reconciliations (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    statement_date TEXT NOT NULL,
    beginning_balance_cents INTEGER NOT NULL DEFAULT 0,
    ending_balance_cents INTEGER NOT NULL DEFAULT 0,
    cleared_inflows_count INTEGER NOT NULL DEFAULT 0,
    cleared_inflows_cents INTEGER NOT NULL DEFAULT 0,
    cleared_outflows_count INTEGER NOT NULL DEFAULT 0,
    cleared_outflows_cents INTEGER NOT NULL DEFAULT 0,
    service_charge_cents INTEGER NOT NULL DEFAULT 0,
    interest_earned_cents INTEGER NOT NULL DEFAULT 0,
    reconciled_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_bank_reconciliations_account ON bank_reconciliations(account_id);

CREATE TABLE IF NOT EXISTS journal_line_clearance (
    line_id TEXT PRIMARY KEY REFERENCES journal_lines(id) ON DELETE CASCADE,
    cleared_status TEXT NOT NULL DEFAULT 'UNCLEARED' CHECK (cleared_status IN ('UNCLEARED', 'CLEARED', 'RECONCILED')),
    reconciliation_id TEXT REFERENCES bank_reconciliations(id) ON DELETE SET NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS funds_transfers (
    id TEXT PRIMARY KEY,
    transfer_number TEXT NOT NULL UNIQUE,
    transfer_date TEXT NOT NULL,
    from_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    to_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    amount_cents INTEGER NOT NULL DEFAULT 0,
    memo TEXT NOT NULL DEFAULT '',
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS inventory_item_stock (
    item_id TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    quantity_on_hand INTEGER NOT NULL DEFAULT 0,
    reorder_point INTEGER NOT NULL DEFAULT 5,
    average_cost_cents INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS inventory_adjustments (
    id TEXT PRIMARY KEY,
    adjustment_date TEXT NOT NULL,
    reference_number TEXT NOT NULL,
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    old_qty INTEGER NOT NULL,
    new_qty INTEGER NOT NULL,
    qty_change INTEGER NOT NULL,
    unit_cost_cents INTEGER NOT NULL,
    value_change_cents INTEGER NOT NULL,
    inventory_asset_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    adjustment_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    memo TEXT NOT NULL DEFAULT '',
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS memorized_transactions (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'GENERAL',
    frequency TEXT NOT NULL DEFAULT 'MONTHLY',
    next_due_date TEXT NOT NULL,
    last_posted_date TEXT,
    auto_post INTEGER NOT NULL DEFAULT 0 CHECK (auto_post IN (0, 1)),
    memo TEXT NOT NULL DEFAULT '',
    source_type TEXT NOT NULL DEFAULT 'MEMORIZED',
    lines_json TEXT NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sales_tax_codes (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    rate_bps INTEGER NOT NULL DEFAULT 0,
    tax_agency_vendor_id TEXT REFERENCES vendors(id) ON DELETE SET NULL,
    tax_payable_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sales_tax_remittances (
    id TEXT PRIMARY KEY,
    payment_date TEXT NOT NULL,
    period_end_date TEXT NOT NULL,
    reference_number TEXT NOT NULL,
    tax_agency_vendor_id TEXT REFERENCES vendors(id) ON DELETE SET NULL,
    bank_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    tax_payable_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    memo TEXT NOT NULL DEFAULT '',
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS time_entries (
    id TEXT PRIMARY KEY,
    activity_date TEXT NOT NULL,
    worker_name TEXT NOT NULL,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    service_item_id TEXT REFERENCES items(id) ON DELETE SET NULL,
    description TEXT NOT NULL DEFAULT '',
    duration_minutes INTEGER NOT NULL CHECK (duration_minutes > 0),
    hourly_rate_cents INTEGER NOT NULL CHECK (hourly_rate_cents >= 0),
    is_billable INTEGER NOT NULL DEFAULT 1 CHECK (is_billable IN (0, 1)),
    billing_status TEXT NOT NULL DEFAULT 'UNBILLED' CHECK (billing_status IN ('UNBILLED', 'BILLED', 'NON_BILLABLE')),
    invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS year_end_closings (
    id TEXT PRIMARY KEY,
    fiscal_year_end_date TEXT NOT NULL,
    retained_earnings_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    total_revenue_cents INTEGER NOT NULL,
    total_expense_cents INTEGER NOT NULL,
    net_income_cents INTEGER NOT NULL,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    closed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_log (
    id TEXT PRIMARY KEY,
    event_type TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    summary TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS estimates (
    id TEXT PRIMARY KEY,
    estimate_number TEXT NOT NULL UNIQUE,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    customer_name TEXT NOT NULL,
    estimate_date TEXT NOT NULL,
    expiration_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'ACCEPTED', 'CONVERTED', 'DECLINED')),
    memo TEXT NOT NULL DEFAULT '',
    customer_message TEXT NOT NULL DEFAULT '',
    subtotal_cents INTEGER NOT NULL DEFAULT 0,
    tax_rate_bps INTEGER NOT NULL DEFAULT 0,
    tax_cents INTEGER NOT NULL DEFAULT 0,
    total_cents INTEGER NOT NULL DEFAULT 0,
    converted_invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS estimate_lines (
    id TEXT PRIMARY KEY,
    estimate_id TEXT NOT NULL REFERENCES estimates(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    item_id TEXT REFERENCES items(id) ON DELETE SET NULL,
    item_name TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    quantity_hundredths INTEGER NOT NULL DEFAULT 100,
    unit_price_cents INTEGER NOT NULL DEFAULT 0,
    amount_cents INTEGER NOT NULL DEFAULT 0,
    income_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    class_name TEXT,
    is_taxable INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS sales_receipts (
    id TEXT PRIMARY KEY,
    receipt_number TEXT NOT NULL UNIQUE,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    customer_name TEXT NOT NULL,
    receipt_date TEXT NOT NULL,
    payment_method TEXT NOT NULL DEFAULT 'CREDIT_CARD',
    reference_number TEXT NOT NULL DEFAULT '',
    deposit_to_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    memo TEXT NOT NULL DEFAULT '',
    subtotal_cents INTEGER NOT NULL DEFAULT 0,
    tax_rate_bps INTEGER NOT NULL DEFAULT 0,
    tax_cents INTEGER NOT NULL DEFAULT 0,
    total_cents INTEGER NOT NULL DEFAULT 0,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sales_receipt_lines (
    id TEXT PRIMARY KEY,
    receipt_id TEXT NOT NULL REFERENCES sales_receipts(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    item_id TEXT REFERENCES items(id) ON DELETE SET NULL,
    item_name TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    quantity_hundredths INTEGER NOT NULL DEFAULT 100,
    unit_price_cents INTEGER NOT NULL DEFAULT 0,
    amount_cents INTEGER NOT NULL DEFAULT 0,
    income_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    class_name TEXT,
    is_taxable INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS credit_memos (
    id TEXT PRIMARY KEY,
    credit_memo_number TEXT NOT NULL UNIQUE,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    customer_name TEXT NOT NULL,
    credit_date TEXT NOT NULL,
    ar_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    memo TEXT NOT NULL DEFAULT '',
    subtotal_cents INTEGER NOT NULL DEFAULT 0,
    tax_rate_bps INTEGER NOT NULL DEFAULT 0,
    tax_cents INTEGER NOT NULL DEFAULT 0,
    total_cents INTEGER NOT NULL DEFAULT 0,
    remaining_credit_cents INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'APPLIED')),
    applied_invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS credit_memo_lines (
    id TEXT PRIMARY KEY,
    credit_memo_id TEXT NOT NULL REFERENCES credit_memos(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    item_id TEXT REFERENCES items(id) ON DELETE SET NULL,
    item_name TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    quantity_hundredths INTEGER NOT NULL DEFAULT 100,
    unit_price_cents INTEGER NOT NULL DEFAULT 0,
    amount_cents INTEGER NOT NULL DEFAULT 0,
    income_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    class_name TEXT,
    is_taxable INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS purchase_orders (
    id TEXT PRIMARY KEY,
    po_number TEXT NOT NULL UNIQUE,
    vendor_id TEXT NOT NULL REFERENCES vendors(id) ON DELETE CASCADE,
    vendor_name TEXT NOT NULL,
    po_date TEXT NOT NULL,
    expected_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'PARTIAL', 'RECEIVED', 'CLOSED')),
    memo TEXT NOT NULL DEFAULT '',
    total_cents INTEGER NOT NULL DEFAULT 0,
    converted_bill_id TEXT REFERENCES vendor_bills(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS purchase_order_lines (
    id TEXT PRIMARY KEY,
    po_id TEXT NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    expense_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    item_id TEXT REFERENCES items(id) ON DELETE SET NULL,
    item_name TEXT,
    description TEXT NOT NULL DEFAULT '',
    quantity INTEGER NOT NULL DEFAULT 1,
    quantity_received INTEGER NOT NULL DEFAULT 0,
    unit_cost_cents INTEGER NOT NULL DEFAULT 0,
    amount_cents INTEGER NOT NULL DEFAULT 0,
    customer_job_id TEXT REFERENCES customers(id) ON DELETE SET NULL,
    customer_job_name TEXT,
    class_name TEXT
);

CREATE TABLE IF NOT EXISTS vendor_credits (
    id TEXT PRIMARY KEY,
    credit_number TEXT NOT NULL UNIQUE,
    vendor_id TEXT NOT NULL REFERENCES vendors(id) ON DELETE CASCADE,
    vendor_name TEXT NOT NULL,
    ref_no TEXT NOT NULL DEFAULT '',
    credit_date TEXT NOT NULL,
    ap_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    memo TEXT NOT NULL DEFAULT '',
    total_cents INTEGER NOT NULL DEFAULT 0,
    remaining_credit_cents INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'APPLIED')),
    applied_bill_id TEXT REFERENCES vendor_bills(id) ON DELETE SET NULL,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS vendor_credit_lines (
    id TEXT PRIMARY KEY,
    vendor_credit_id TEXT NOT NULL REFERENCES vendor_credits(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    expense_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    description TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL DEFAULT 0,
    class_name TEXT
);

CREATE TABLE IF NOT EXISTS employees (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    email TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    role_title TEXT NOT NULL DEFAULT '',
    compensation_type TEXT NOT NULL DEFAULT 'SALARY',
    hourly_rate_cents INTEGER NOT NULL DEFAULT 0,
    annual_salary_cents INTEGER NOT NULL DEFAULT 0,
    filing_status TEXT NOT NULL DEFAULT 'SINGLE',
    allowances INTEGER NOT NULL DEFAULT 1,
    bank_routing_masked TEXT NOT NULL DEFAULT '',
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS paychecks (
    id TEXT PRIMARY KEY,
    check_number TEXT NOT NULL UNIQUE,
    employee_id TEXT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    employee_name TEXT NOT NULL,
    pay_period_start TEXT NOT NULL,
    pay_period_end TEXT NOT NULL,
    pay_date TEXT NOT NULL,
    hours_worked_hundredths INTEGER NOT NULL DEFAULT 8000,
    gross_pay_cents INTEGER NOT NULL DEFAULT 0,
    federal_withholding_cents INTEGER NOT NULL DEFAULT 0,
    state_withholding_cents INTEGER NOT NULL DEFAULT 0,
    employee_ss_cents INTEGER NOT NULL DEFAULT 0,
    employee_medicare_cents INTEGER NOT NULL DEFAULT 0,
    employer_taxes_cents INTEGER NOT NULL DEFAULT 0,
    net_pay_cents INTEGER NOT NULL DEFAULT 0,
    bank_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    expense_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    liability_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS account_budgets (
    fiscal_year INTEGER NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    m01_cents INTEGER NOT NULL DEFAULT 0,
    m02_cents INTEGER NOT NULL DEFAULT 0,
    m03_cents INTEGER NOT NULL DEFAULT 0,
    m04_cents INTEGER NOT NULL DEFAULT 0,
    m05_cents INTEGER NOT NULL DEFAULT 0,
    m06_cents INTEGER NOT NULL DEFAULT 0,
    m07_cents INTEGER NOT NULL DEFAULT 0,
    m08_cents INTEGER NOT NULL DEFAULT 0,
    m09_cents INTEGER NOT NULL DEFAULT 0,
    m10_cents INTEGER NOT NULL DEFAULT 0,
    m11_cents INTEGER NOT NULL DEFAULT 0,
    m12_cents INTEGER NOT NULL DEFAULT 0,
    annual_cents INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (fiscal_year, account_id)
);

CREATE TABLE IF NOT EXISTS sales_orders (
    id TEXT PRIMARY KEY,
    so_number TEXT NOT NULL UNIQUE,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    customer_name TEXT NOT NULL,
    so_date TEXT NOT NULL,
    ship_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'OPEN',
    memo TEXT NOT NULL DEFAULT '',
    customer_message TEXT NOT NULL DEFAULT '',
    subtotal_cents INTEGER NOT NULL DEFAULT 0,
    tax_rate_bps INTEGER NOT NULL DEFAULT 0,
    tax_cents INTEGER NOT NULL DEFAULT 0,
    total_cents INTEGER NOT NULL DEFAULT 0,
    converted_invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sales_order_lines (
    id TEXT PRIMARY KEY,
    so_id TEXT NOT NULL REFERENCES sales_orders(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    item_id TEXT REFERENCES items(id) ON DELETE SET NULL,
    item_name TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    quantity_ordered_hundredths INTEGER NOT NULL DEFAULT 100,
    quantity_fulfilled_hundredths INTEGER NOT NULL DEFAULT 0,
    unit_price_cents INTEGER NOT NULL DEFAULT 0,
    amount_cents INTEGER NOT NULL DEFAULT 0,
    income_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    class_name TEXT,
    is_taxable INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS item_bom_components (
    id TEXT PRIMARY KEY,
    assembly_item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    component_item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    quantity_per_assembly INTEGER NOT NULL DEFAULT 1,
    UNIQUE(assembly_item_id, component_item_id)
);

CREATE TABLE IF NOT EXISTS assembly_builds (
    id TEXT PRIMARY KEY,
    build_number TEXT NOT NULL UNIQUE,
    build_date TEXT NOT NULL,
    assembly_item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    assembly_item_name TEXT NOT NULL,
    quantity_built INTEGER NOT NULL DEFAULT 1,
    unit_build_cost_cents INTEGER NOT NULL DEFAULT 0,
    total_build_cost_cents INTEGER NOT NULL DEFAULT 0,
    memo TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS price_levels (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    level_type TEXT NOT NULL DEFAULT 'FIXED_PCT',
    adjustment_bps INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS fixed_assets (
    id TEXT PRIMARY KEY,
    asset_number TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'Equipment',
    purchase_date TEXT NOT NULL,
    purchase_cost_cents INTEGER NOT NULL DEFAULT 0,
    salvage_value_cents INTEGER NOT NULL DEFAULT 0,
    useful_life_months INTEGER NOT NULL DEFAULT 60,
    depreciation_method TEXT NOT NULL DEFAULT 'STRAIGHT_LINE',
    accumulated_depreciation_cents INTEGER NOT NULL DEFAULT 0,
    asset_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    accum_depr_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    depr_expense_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    last_depreciation_date TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS currency_rates (
    currency_code TEXT PRIMARY KEY,
    currency_name TEXT NOT NULL,
    symbol TEXT NOT NULL,
    rate_to_usd_micros INTEGER NOT NULL DEFAULT 1000000,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS memorized_reports (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    group_name TEXT NOT NULL DEFAULT 'General',
    report_type TEXT NOT NULL,
    basis TEXT NOT NULL DEFAULT 'Accrual',
    engine TEXT NOT NULL DEFAULT 'DuckDb',
    start_date TEXT NOT NULL,
    end_date TEXT NOT NULL,
    as_of_date TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS item_receipts (
    id TEXT PRIMARY KEY,
    receipt_number TEXT NOT NULL UNIQUE,
    vendor_id TEXT NOT NULL REFERENCES vendors(id) ON DELETE CASCADE,
    vendor_name TEXT NOT NULL,
    po_id TEXT REFERENCES purchase_orders(id) ON DELETE SET NULL,
    receipt_date TEXT NOT NULL,
    ref_no TEXT NOT NULL DEFAULT '',
    memo TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'BILLED')),
    total_cents INTEGER NOT NULL DEFAULT 0,
    converted_bill_id TEXT REFERENCES vendor_bills(id) ON DELETE SET NULL,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS item_receipt_lines (
    id TEXT PRIMARY KEY,
    receipt_id TEXT NOT NULL REFERENCES item_receipts(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    po_line_id TEXT,
    item_id TEXT REFERENCES items(id) ON DELETE SET NULL,
    item_name TEXT,
    expense_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    description TEXT NOT NULL DEFAULT '',
    quantity INTEGER NOT NULL DEFAULT 1,
    unit_cost_cents INTEGER NOT NULL DEFAULT 0,
    amount_cents INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS customer_refunds (
    id TEXT PRIMARY KEY,
    refund_number TEXT NOT NULL UNIQUE,
    customer_id TEXT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
    customer_name TEXT NOT NULL,
    refund_date TEXT NOT NULL,
    payment_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    payment_method TEXT NOT NULL DEFAULT 'Check',
    credit_memo_id TEXT REFERENCES credit_memos(id) ON DELETE SET NULL,
    memo TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL DEFAULT 0,
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS check_print_queue (
    id TEXT PRIMARY KEY,
    source_type TEXT NOT NULL,
    source_id TEXT NOT NULL,
    bank_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    payee_name TEXT NOT NULL,
    payment_date TEXT NOT NULL,
    amount_cents INTEGER NOT NULL DEFAULT 0,
    memo TEXT NOT NULL DEFAULT '',
    check_number TEXT,
    status TEXT NOT NULL DEFAULT 'QUEUED' CHECK (status IN ('QUEUED', 'PRINTED')),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS document_attachments (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    file_name TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    content_base64 TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_attachments_entity ON document_attachments(entity_type, entity_id);

CREATE TABLE IF NOT EXISTS form_templates (
    form_type TEXT PRIMARY KEY,
    company_display_name TEXT NOT NULL DEFAULT '',
    header_note TEXT NOT NULL DEFAULT '',
    footer_note TEXT NOT NULL DEFAULT 'Thank you for your business!',
    accent_color TEXT NOT NULL DEFAULT '#10b981',
    show_class_col INTEGER NOT NULL DEFAULT 1,
    show_tax_col INTEGER NOT NULL DEFAULT 1,
    show_balance_due INTEGER NOT NULL DEFAULT 1,
    logo_data_url TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS unit_of_measure_sets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    base_unit TEXT NOT NULL,
    related_unit TEXT NOT NULL,
    conversion_factor INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_users (
    id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL DEFAULT 'ADMIN',
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mileage_logs (
    id TEXT PRIMARY KEY,
    trip_date TEXT NOT NULL,
    vehicle_name TEXT NOT NULL,
    odometer_start INTEGER NOT NULL DEFAULT 0,
    odometer_end INTEGER NOT NULL DEFAULT 0,
    total_miles_hundredths INTEGER NOT NULL DEFAULT 0,
    rate_cents_per_mile INTEGER NOT NULL DEFAULT 67,
    deductible_cents INTEGER NOT NULL DEFAULT 0,
    customer_id TEXT REFERENCES customers(id) ON DELETE SET NULL,
    customer_name TEXT,
    is_billable INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS inventory_lots (
    id TEXT PRIMARY KEY,
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    item_name TEXT NOT NULL,
    lot_or_serial TEXT NOT NULL,
    warehouse_bin TEXT NOT NULL DEFAULT 'MAIN',
    quantity_hundredths INTEGER NOT NULL DEFAULT 0,
    expiration_date TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS company_security (
    id TEXT PRIMARY KEY,
    closing_password_hash TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS bank_sync_connections (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL CHECK (provider IN ('SIMPLEFIN', 'PLAID')),
    label TEXT NOT NULL,
    environment TEXT NOT NULL DEFAULT 'production',
    access_url TEXT NOT NULL DEFAULT '',
    client_id TEXT NOT NULL DEFAULT '',
    client_secret TEXT NOT NULL DEFAULT '',
    access_token TEXT NOT NULL DEFAULT '',
    sync_cursor TEXT NOT NULL DEFAULT '',
    last_synced_at TEXT,
    last_error TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS bank_sync_account_links (
    id TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL REFERENCES bank_sync_connections(id) ON DELETE CASCADE,
    remote_account_id TEXT NOT NULL,
    remote_account_name TEXT NOT NULL,
    remote_institution TEXT NOT NULL DEFAULT '',
    remote_mask TEXT NOT NULL DEFAULT '',
    remote_balance_cents INTEGER NOT NULL DEFAULT 0,
    ledger_account_id TEXT REFERENCES accounts(id) ON DELETE SET NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(connection_id, remote_account_id)
);

CREATE TABLE IF NOT EXISTS custom_dashboards (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    view_mode TEXT NOT NULL DEFAULT 'BUSINESS',
    description TEXT NOT NULL DEFAULT '',
    is_default INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS dashboard_widgets (
    id TEXT PRIMARY KEY,
    dashboard_id TEXT NOT NULL REFERENCES custom_dashboards(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    widget_type TEXT NOT NULL,
    size TEXT NOT NULL DEFAULT 'SMALL',
    sort_order INTEGER NOT NULL DEFAULT 0,
    config_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS financial_goals (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    goal_type TEXT NOT NULL DEFAULT 'SAVINGS' CHECK (goal_type IN ('SAVINGS', 'DEBT')),
    target_cents INTEGER NOT NULL DEFAULT 0,
    current_cents INTEGER NOT NULL DEFAULT 0,
    linked_account_id TEXT REFERENCES accounts(id) ON DELETE SET NULL,
    monthly_contribution_cents INTEGER NOT NULL DEFAULT 0,
    interest_rate_bps INTEGER NOT NULL DEFAULT 0,
    target_date TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS transaction_tags (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    tag TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE(entity_type, entity_id, tag)
);

CREATE INDEX IF NOT EXISTS idx_transaction_tags_tag ON transaction_tags(tag);

CREATE TABLE IF NOT EXISTS app_lock_config (
    id TEXT PRIMARY KEY,
    pin_hash TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS account_tax_mappings (
    account_id TEXT PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
    tax_form TEXT NOT NULL,
    tax_line_code TEXT NOT NULL,
    tax_line_label TEXT NOT NULL,
    txf_code INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS email_settings (
    id TEXT PRIMARY KEY,
    sender_name TEXT NOT NULL DEFAULT '',
    sender_email TEXT NOT NULL DEFAULT '',
    reply_to TEXT NOT NULL DEFAULT '',
    default_invoice_subject TEXT NOT NULL DEFAULT '',
    default_invoice_body TEXT NOT NULL DEFAULT '',
    default_reminder_subject TEXT NOT NULL DEFAULT '',
    default_reminder_body TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS email_outbox_log (
    id TEXT PRIMARY KEY,
    doc_type TEXT NOT NULL,
    doc_number TEXT NOT NULL,
    recipient_email TEXT NOT NULL,
    subject TEXT NOT NULL,
    delivery_method TEXT NOT NULL,
    status TEXT NOT NULL,
    sent_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scanner_settings (
    id TEXT PRIMARY KEY,
    ai_provider TEXT NOT NULL DEFAULT 'LOCAL',
    api_key TEXT NOT NULL DEFAULT '',
    model_name TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS investment_holdings (
    id TEXT PRIMARY KEY,
    account_id TEXT REFERENCES accounts(id) ON DELETE SET NULL,
    symbol TEXT NOT NULL,
    name TEXT NOT NULL,
    asset_class TEXT NOT NULL DEFAULT 'EQUITY',
    shares_micros INTEGER NOT NULL DEFAULT 0,
    cost_basis_cents INTEGER NOT NULL DEFAULT 0,
    current_price_cents INTEGER NOT NULL DEFAULT 0,
    manual_value_cents INTEGER NOT NULL DEFAULT 0,
    last_updated_date TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS net_worth_snapshots (
    id TEXT PRIMARY KEY,
    snapshot_date TEXT NOT NULL UNIQUE,
    total_assets_cents INTEGER NOT NULL DEFAULT 0,
    total_liabilities_cents INTEGER NOT NULL DEFAULT 0,
    investment_value_cents INTEGER NOT NULL DEFAULT 0,
    net_worth_cents INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backup_schedule_config (
    id TEXT PRIMARY KEY,
    enabled INTEGER NOT NULL DEFAULT 0,
    frequency TEXT NOT NULL DEFAULT 'DAILY',
    target_dir TEXT NOT NULL DEFAULT '',
    retention_count INTEGER NOT NULL DEFAULT 10,
    last_backup_at TEXT,
    updated_at TEXT NOT NULL
);
"#;

pub const DUCKDB_SCHEMA_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS accounts (
    id VARCHAR PRIMARY KEY,
    code VARCHAR NOT NULL,
    name VARCHAR NOT NULL,
    account_type VARCHAR NOT NULL,
    account_subtype VARCHAR NOT NULL,
    normal_balance VARCHAR NOT NULL,
    parent_id VARCHAR,
    description VARCHAR NOT NULL,
    is_active BOOLEAN NOT NULL,
    is_system BOOLEAN NOT NULL,
    opening_balance_cents BIGINT NOT NULL,
    created_at VARCHAR NOT NULL
);

CREATE TABLE IF NOT EXISTS journal_entries (
    id VARCHAR PRIMARY KEY,
    entry_number VARCHAR NOT NULL,
    entry_date VARCHAR NOT NULL,
    memo VARCHAR NOT NULL,
    status VARCHAR NOT NULL,
    source_type VARCHAR NOT NULL,
    source_id VARCHAR,
    reversed_by_id VARCHAR,
    created_at VARCHAR NOT NULL,
    posted_at VARCHAR
);

CREATE TABLE IF NOT EXISTS journal_lines (
    id VARCHAR PRIMARY KEY,
    journal_entry_id VARCHAR NOT NULL,
    line_number BIGINT NOT NULL,
    account_id VARCHAR NOT NULL,
    description VARCHAR NOT NULL,
    debit_cents BIGINT NOT NULL,
    credit_cents BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS invoices (
    id VARCHAR PRIMARY KEY,
    invoice_number VARCHAR NOT NULL,
    customer_id VARCHAR NOT NULL,
    customer_name VARCHAR NOT NULL,
    invoice_date VARCHAR NOT NULL,
    due_date VARCHAR NOT NULL,
    terms VARCHAR NOT NULL,
    status VARCHAR NOT NULL,
    total_cents BIGINT NOT NULL,
    amount_paid_cents BIGINT NOT NULL,
    balance_due_cents BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS vendor_bills (
    id VARCHAR PRIMARY KEY,
    bill_number VARCHAR NOT NULL,
    vendor_id VARCHAR NOT NULL,
    vendor_name VARCHAR NOT NULL,
    ref_no VARCHAR NOT NULL,
    bill_date VARCHAR NOT NULL,
    due_date VARCHAR NOT NULL,
    terms VARCHAR NOT NULL,
    status VARCHAR NOT NULL,
    total_cents BIGINT NOT NULL,
    amount_paid_cents BIGINT NOT NULL,
    balance_due_cents BIGINT NOT NULL
);
"#;
