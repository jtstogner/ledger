# Ledger: QuickBooks Desktop Parity & File Compatibility — Product Requirements Document (PRD)

## 1. Product Vision & Core Principles

**Ledger** is a high-performance, 100% offline desktop SMB accounting application built in **Rust**, **Tauri v2**, **React + TypeScript + Tailwind CSS**, and a **hybrid SQLite (OLTP) + DuckDB (OLAP)** storage engine.

Our goal is **functional, ergonomic, and data-migration parity with QuickBooks Desktop (Pro / Premier / Accountant)**:
1. **Zero Cloud Lock-In**: Company files live on the user's local filesystem (`.ledger.db`), open instantaneously, require no subscription or internet connection, and support multi-company switching and portable backups.
2. **Familiar QuickBooks Desktop Ergonomics**: Bookkeepers and small-business owners accustomed to QuickBooks Desktop can sit down and immediately use the **Home Page Workflow Map**, **Customer/Vendor Centers**, **Paper-Form Transaction Screens** (*Write Checks*, *Create Invoices*, *Enter Bills*, *Receive Payments*, *Make Deposits*), **Keyboard Shortcuts**, and **QuickZoom** report drill-downs.
3. **QuickBooks File Import & Migration**: Open and import QuickBooks Desktop and QuickBooks Online files (`.iif`, `.qbj`, `.qbo`/`.ofx`/`.qfx`, QB `.csv`/`.xlsx` exports, and `.qbb`/`.qbw` migration archives) with automated Trial Balance verification.
4. **Dual-Engine Accounting Integrity**:
   - **SQLite (`rusqlite`)** enforces ACID transactions, foreign-key referential integrity, exact `i64` minor-unit (cent) arithmetic, and double-entry balance ($\sum \text{Debits} = \sum \text{Credits}$) on every form save.
   - **DuckDB (`duckdb`)** powers sub-millisecond OLAP financial statements, multi-period comparisons, Class/Location pivots, Cash vs. Accrual basis conversions, and aging rollups.

---

## 2. QuickBooks-Familiar User Interface & UX Requirements

```mermaid
flowchart LR
    subgraph Vendors["VENDORS (Procure-to-Pay)"]
        PO["Purchase Orders"] --> RCV["Receive Inventory"]
        RCV --> BILL["Enter Bills"]
        BILL --> PAYBILL["Pay Bills"]
    end

    subgraph Customers["CUSTOMERS (Order-to-Cash)"]
        EST["Estimates"] --> SO["Sales Orders"]
        SO --> INV["Create Invoices"]
        INV --> RCVPMT["Receive Payments"]
        RCVPMT --> DEP["Record Deposits"]
        SR["Create Sales Receipts"] --> DEP
    end

    subgraph Banking["BANKING & GL"]
        DEP --> CHKREG["Check Register"]
        PAYBILL --> CHKREG
        WCHK["Write Checks"] --> CHKREG
        CC["Enter Credit Card Charges"] --> REC["Reconcile"]
        CHKREG --> REC
        JE["Make General Journal Entries"] --> COA["Chart of Accounts"]
    end
```

### 2.1 Interactive Home Page Workflow Map
- Visual flow diagram organized into five lanes (**Vendors**, **Customers**, **Employees**, **Company**, **Banking**) with directional connectors illustrating the accounting lifecycle.
- Right-hand **Account Balances & Alerts Pane** displaying live balances for Bank, Credit Card, Accounts Receivable, and Accounts Payable accounts, plus overdue invoice/bill badges.

### 2.2 Multi-Window / Tabbed Workspace & Classic Navigation
- **Left Icon Bar & Open Window Bar**: Keep multiple forms, centers, registers, and reports open simultaneously as tabs/windows without losing unsaved form state.
- **Paper-Form Transaction Metaphor**:
  - Transactions (*Invoice*, *Bill*, *Check*, *Credit Card Charge*, *Deposit*, *Journal Entry*) look and behave like their real-world paper counterparts.
  - Every transaction window includes a top toolbar with **`Previous`**, **`Next`**, **`Save & Close`**, **`Save & New`**, **`Clear` / `Revert`**, **`Print / PDF`**, **`Memorize` (`Ctrl+M`)**, **`Void`**, and **`Create Copy`**.
- **Standard QuickBooks Keyboard Shortcuts**:
  - `Ctrl+I`: Create Invoices
  - `Ctrl+W`: Write Checks
  - `Ctrl+B` / `Ctrl+E`: Enter Bills / Edit Transaction
  - `Ctrl+J`: Customer Center
  - `Ctrl+A`: Chart of Accounts
  - `Ctrl+R`: Use Register
  - `Ctrl+G`: Go to Transfer / General Journal
  - `Ctrl+M`: Memorize Transaction / Report
  - `Ctrl+Q`: QuickReport on selected Account, Customer, Vendor, or Item
  - `Esc`: Close active window/modal

### 2.3 Three-Pane "Centers" (Customers, Vendors, Employees, Items)
- **Left Pane**: Filterable directory list (e.g., Customers & Jobs tree, or Vendors list) showing current open balance next to each name.
- **Top-Right Pane**: Contact details, payment terms, tax status, credit limit, and quick-action buttons (*New Invoice*, *Receive Payment*, *New Bill*, *Pay Bills*).
- **Bottom-Right Pane**: Filterable transaction history for the selected entity with status badges (*Open*, *Paid*, *Overdue*, *Partial*) and double-click to open the original transaction form.

---

## 3. QuickBooks File Compatibility & Migration Engine (`crates/ledger-qbx`)

> [!IMPORTANT]
> **QuickBooks File Format Support Matrix**
> QuickBooks uses several distinct file formats for company backups, accountant transfers, list/transaction interchange, and bank feeds. Ledger will provide a dedicated **`crates/ledger-qbx`** crate and a guided **QuickBooks Import & Migration Wizard**.

| Format | Extension(s) | Description & Structure | Ledger Support Requirement |
| :--- | :--- | :--- | :--- |
| **Intuit Interchange Format** | `.iif` | Tab-delimited multi-section text format (`!ACCNT`, `!CUST`, `!VEND`, `!INVITEM`, `!CLASS`, `!TRNS`, `!SPL`, `!ENDTRNS`) used by QuickBooks Desktop for exporting/importing lists and transactions. | **Full Native Read & Write (Import + Export)**: Parse and emit all list types and multi-split transactions with 100% double-entry validation. |
| **General Journal Transfer** | `.qbj` | JSON/XML-structured General Journal entry exchange format used between QuickBooks Desktop and Accountants. | **Full Native Read & Write**: Import and export accountant adjusting journal entries. |
| **Web Connect / Bank Feeds** | `.qbo`, `.ofx`, `.qfx` | SGML / XML Open Financial Exchange files containing bank/credit card statements (`<STMTTRN>`, `<FITID>`, `<LEDGERBAL>`). | **Full Native Read (Import)**: Parse bank/card transactions, deduplicate via `FITID`, and feed into the Bank Feeds matching engine. |
| **QuickBooks Excel / CSV Exports** | `.csv`, `.xlsx` | QuickBooks Desktop & QuickBooks Online exports for Chart of Accounts, Customer/Vendor/Item lists, General Ledger Detail, and Trial Balance. | **Full Native Read & Write**: Auto-detect QB column headers, reconstruct parent/sub-accounts and split transactions. |
| **QuickBooks Backup & Working Files** | `.qbb`, `.qbw`, `.qbm` | Proprietary QuickBooks Desktop backup container (`.qbb`) and Sybase SQL Anywhere / ASA embedded database file (`.qbw`). | **Unpacker + Bridge Importer**: Extract `.qbb` containers, read exported/extracted `.qbw` tables or companion `.iif`/ODBC dumps, and run automated **Post-Import Trial Balance Verification**. |

### Migration Verification Guarantee
Every QuickBooks import runs a **Pre-Commit Verification Report** that checks:
1. All imported accounts have valid types and normal balances.
2. Every imported transaction satisfies $\sum \text{Debits} = \sum \text{Credits}$ to the exact cent.
3. The resulting Trial Balance in Ledger matches the source QuickBooks Trial Balance with $\$0.00$ discrepancy.

---

## 4. Functional Module Requirements

### Module 1: Company, Chart of Accounts, Classes & General Ledger
- **Chart of Accounts**:
  - Account Types: `Bank`, `Accounts Receivable`, `Other Current Asset`, `Inventory Asset`, `Fixed Asset`, `Other Asset`, `Accounts Payable`, `Credit Card`, `Other Current Liability`, `Long Term Liability`, `Equity`, `Income`, `Other Income`, `Cost of Goods Sold`, `Expense`, `Other Expense`.
  - Unlimited hierarchical sub-accounts (`Parent : Child`) with automatic parent balance rollups.
- **Class & Location Tracking**:
  - Optional `Class` column on every transaction split line (for departmental, property, or fund accounting) and `Location` header field.
- **Memorized Transactions**:
  - Save any Invoice, Bill, Check, or Journal Entry as a recurring template (`Remind Me`, `Don't Remind`, or `Automate on Schedule`: Weekly, Bi-Weekly, Monthly, Quarterly, Annually).
- **Period Locking & Year-End Closing**:
  - Closing Date with optional password protection; prevents unapproved changes to closed tax periods.
  - Automatic Retained Earnings roll-forward at fiscal year boundaries.

### Module 2: Customers, Jobs & Accounts Receivable (Order-to-Cash)
- **Customer & Job Hierarchy**:
  - Track multiple `Jobs` (projects) under a single `Customer` (`Customer : Job`).
  - Per-customer Payment Terms (`Due on Receipt`, `Net 15`, `Net 30`, `Net 60`, `2% 10 Net 30`), Credit Limits, Price Levels, and Sales Tax Codes.
- **Estimates & Sales Orders**:
  - Create non-posting Estimates/Quotes and convert them into Invoices (100% or progressive `%` invoicing).
- **Invoices & Sales Receipts**:
  - Multi-line item table (`Item`, `Description`, `Qty`, `U/M`, `Rate`, `Class`, `Amount`, `Tax`), customer message, subtotal, discount, sales tax calculation, and live `Balance Due` stamp (`PAID` / `OVERDUE`).
  - Automatic double-entry posting: Debit `Accounts Receivable`, Credit `Income` (and `Sales Tax Payable`).
- **Receive Payments & Credit Memos**:
  - Select Customer -> auto-list all open invoices -> enter payment amount -> auto-apply or manually allocate across invoices -> handle underpayments, overpayments (convert to Credit or Refund), and early-payment discounts.
  - Post received funds to **`1200 · Undeposited Funds`** (default QuickBooks behavior) or directly to a Bank account.
- **Make Deposits**:
  - Select all pending payments sitting in `Undeposited Funds`, group them into a single bank deposit slip (matching the physical bank statement batch total), and optionally record merchant processing fees or cash back.

### Module 3: Vendors, Purchasing & Accounts Payable (Procure-to-Pay)
- **Vendor Center & 1099 Tracking**:
  - Vendor directory with Tax ID / EIN, 1099-NEC / 1099-MISC eligibility flag, default expense account, and payment terms.
- **Purchase Orders & Inventory Receipts**:
  - Create non-posting Purchase Orders (`PO-XXXX`) and receive items against open POs (*Receive Inventory with Bill* or *Receive Inventory without Bill*).
- **Enter Bills & Vendor Credits**:
  - Dual-tab split area matching QuickBooks Desktop:
    1. **Expenses Tab**: Allocate bill amounts across G&A/overhead accounts (`Account`, `Amount`, `Memo`, `Customer:Job`, `Billable?`, `Class`).
    2. **Items Tab**: Allocate bill amounts across Products/Services/Inventory items (`Item`, `Description`, `Qty`, `Cost`, `Amount`, `Customer:Job`, `Billable?`).
  - Automatic double-entry posting: Credit `Accounts Payable`, Debit Expense / Inventory / Asset accounts.
- **Pay Bills**:
  - Batch bill payment screen: filter bills due on or before a target date, apply available Vendor Credits and early-payment discounts, select payment method (`Check`, `ACH/EFT`, `Credit Card`), and post batch payment entries.
- **Write Checks & Enter Credit Card Charges**:
  - Direct disbursements without going through A/P (for immediate purchases), supporting the same **Expenses Tab + Items Tab** split structure and `Customer:Job` billable pass-through.

### Module 4: Items, Inventory & Job Costing
- **Items & Services List**:
  - Item Types: `Service`, `Inventory Part`, `Inventory Assembly` (BOM), `Non-Inventory Part`, `Other Charge`, `Subtotal`, `Group`, `Discount`, `Payment`, `Sales Tax Item`, `Sales Tax Group`.
  - Two-sided items (link both a **Purchase Expense/COGS Account** and a **Sales Income Account**).
- **Inventory Tracking & Valuation**:
  - Real-time `Quantity on Hand`, `Average Cost`, `Asset Value`, `Reorder Point`, `Quantity on PO`, and `Quantity on Sales Order`.
  - Automatic COGS + Inventory Asset journal lines generated when an Inventory Part is sold on an Invoice or Sales Receipt.
  - **Adjust Quantity/Value on Hand** screen for shrinkage, spoilage, or physical inventory counts.
- **Job Costing & Billable Expenses**:
  - Expenses/Items marked `Billable` to a `Customer:Job` on a Bill, Check, or Credit Card Charge can be pulled directly into the next Customer Invoice via the **"Add Time & Costs"** popup.

### Module 5: Banking, Bank Feeds & Reconciliation
- **Account Registers**:
  - QuickBooks-style register for every Balance Sheet account (`Bank`, `Credit Card`, `A/R`, `A/P`, `Fixed Asset`, `Equity`) with inline transaction entry, `Cleared` column (`✓` Reconciled, `*` Cleared in progress, blank Uncleared), and 1-line compact toggle.
- **Bank Feeds & Rules Engine**:
  - Import `.qbo`, `.ofx`, `.qfx`, and `.csv` statements.
  - **Match Engine**: Auto-match downloaded bank lines against existing open Checks, Deposits, Invoices, or Bills by amount and date window.
  - **Categorization Rules**: If description contains `"AWS"` or `"GITHUB"`, auto-assign Vendor and Account `6700 · Software & Cloud Subscriptions`.
- **Bank & Credit Card Reconciliation**:
  - **Begin Reconciliation Modal**: Select account, enter Statement Date, verify Beginning Balance, enter Statement Ending Balance, and optionally enter Bank Service Charge and Interest Earned.
  - **Split-Pane Reconcile Workspace**:
    - Left Pane: *Checks and Payments*
    - Right Pane: *Deposits and Other Credits*
    - Bottom Summary Box: `Cleared Balance` vs. `Ending Balance` -> **`Difference: $0.00`**.
  - **Reconcile Now**: Marks checked items as `✓` Reconciled, locks them against accidental edits, and generates **Reconciliation Summary** and **Reconciliation Detail** reports (with uncleared checks/deposits in transit).

### Module 6: Sales Tax, Time Tracking & Payroll/1099s
- **Sales Tax Center**:
  - Multi-rate Sales Tax items and groups, Tax Agency vendor linkage, taxable vs. exempt customer/item flags, **Sales Tax Liability Report** (Gross Sales, Non-Taxable Sales, Taxable Sales, Tax Collected), and **Pay Sales Tax** window.
- **Time Tracking**:
  - **Use Weekly Timesheet** and **Time/Enter Single Activity** linked to Employee/Vendor, `Customer:Job`, Service Item, Payroll Item, and `Billable` status.
- **1099 & Payroll Support**:
  - 1099-NEC / 1099-MISC threshold tracking and annual summary/detail reporting.
  - Built-in paycheck journal entry template and Payroll Summary integration.

### Module 7: Dual-Engine Reporting Center (SQLite + DuckDB)
All reports support **Accrual vs. Cash Basis**, **Date Range Presets**, **Class/Location Filtering**, **Engine Selection (`SQLite` vs. `DuckDB`)**, **QuickZoom Drill-Down**, and **CSV / PDF / Print Export**:

1. **Company & Financial**:
   - *Profit & Loss Standard* & *Profit & Loss Detail*
   - *Profit & Loss YTD Comparison* & *Prev Year Comparison* (`$` Change & `%` Change)
   - *Profit & Loss by Class* & *Profit & Loss by Month*
   - *Balance Sheet Standard*, *Summary*, *Detail*, & *Prev Year Comparison*
   - *Statement of Cash Flows* (Operating, Investing, Financing adjustments)
2. **Customers & Receivables**:
   - *A/R Aging Summary* & *A/R Aging Detail* (`Current`, `1–30`, `31–60`, `61–90`, `> 90`)
   - *Customer Balance Summary* & *Customer Balance Detail*
   - *Open Invoices* & *Collections Report*
   - *Sales by Customer Summary/Detail* & *Sales by Item Summary/Detail*
3. **Vendors & Payables**:
   - *A/P Aging Summary* & *A/P Aging Detail*
   - *Vendor Balance Summary* & *Vendor Balance Detail*
   - *Unpaid Bills Detail* & *1099 Summary/Detail*
4. **Jobs, Time & Inventory**:
   - *Job Profitability Summary/Detail* & *Unbilled Costs by Job*
   - *Inventory Valuation Summary/Detail* & *Physical Inventory Worksheet*
5. **Accountant & Taxes**:
   - *Trial Balance*
   - *General Ledger*
   - *Transaction List by Date* & *Journal*
   - *Audit Trail* & *Voided/Deleted Transactions*

---

## 5. Phased Implementation Plan to Reach Full QuickBooks Parity

- **Phase 1 (Completed)**: Workspace Architecture, Chart of Accounts, General Journal Entries, Chronological Account Register, Dual SQLite/DuckDB Trial Balance & General Ledger Reports, Period Lock, Audit Log, and Native OS Light/Dark UI.
- **Phase 2 (Next)**: **Core Financial Statements & QuickBooks Home Map**:
  - QuickBooks-style interactive **Home Page Workflow Map** + **Profit & Loss (Income Statement)**, **Balance Sheet**, and **Statement of Cash Flows** powered by SQLite & DuckDB, with **Accrual vs. Cash Basis** and **QuickZoom** drill-down.
- **Phase 3**: **Customers, Items, Invoicing, Receive Payments & Make Deposits (Order-to-Cash + A/R Aging)**.
- **Phase 4**: **Vendors, Enter Bills, Pay Bills, Write Checks & Credit Card Charges (Procure-to-Pay + A/P Aging + 1099s)**.
- **Phase 5**: **Banking, Bank Feeds (`.qbo`/`.ofx`/`.qfx`/`.csv`), Categorization Rules & Split-Pane Bank Reconciliation**.
- **Phase 6**: **QuickBooks File Import/Export Engine (`crates/ledger-qbx`: `.iif`, `.qbj`, `.qbo`, QB `.csv`/`.xlsx`, `.qbb`/`.qbw` Migration Wizard) + Inventory, Classes, Memorized Transactions & Sales Tax**.

