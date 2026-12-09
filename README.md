# Ledger

An **offline-first** desktop business accounting and personal finance application built with **Rust**, **Tauri v2**, **React + TypeScript + Tailwind CSS v4**, and a hybrid **SQLite WAL (OLTP) + DuckDB (OLAP)** storage engine.

Designed so bookkeepers familiar with **QuickBooks Desktop** or **QuickBooks Online** feel at home immediately — while offering a simplified **Personal Finance Mode** for everyday cash-flow, budgeting, goals, and bank tracking.

---

## Screenshots

### 1. Business Home Workflow Map
Classic QuickBooks-style 12-item Menu Bar, Top & Left Icon Bars, `+ New` Quick-Create (`Alt+N`), arrow-connected Procure-to-Pay / Order-to-Cash swimlanes, and live Account Balances.

| Dark Mode | Light Mode |
| :---: | :---: |
| ![Business Home Workflow Map — Dark Mode](docs/screenshots/01-home-workflow.png) | ![Business Home Workflow Map — Light Mode](docs/screenshots/01-home-workflow-light.png) |

### 2. Paper-Style Write Checks & Form Entry
Paper-metaphor check face with automatic legal dollar spelling, Memo & Authorized Signature alignment, decorative MICR bar, `Tab` auto-appending split lines, and `Save & New` / `Save & Close` shortcuts.

| Dark Mode | Light Mode |
| :---: | :---: |
| ![Write Checks Paper Form — Dark Mode](docs/screenshots/02-paper-check-form.png) | ![Write Checks Paper Form — Light Mode](docs/screenshots/02-paper-check-form-light.png) |

### 3. Standard `8.5" × 3.5"` 3-Part Voucher Check Printing
True-to-scale US Letter (`8.5" × 11"`) check layout with optional **Window Address** placement (`#10` Standard Window or `#8 / #9` Check Envelope) and calibrated `3.5"` perforation + `3.67"` / `7.33"` tri-fold guides.

| Dark Mode | Light Mode |
| :---: | :---: |
| ![Standard 3-Part Voucher Check Print Preview — Dark Mode](docs/screenshots/03-check-print-preview.png) | ![Standard 3-Part Voucher Check Print Preview — Light Mode](docs/screenshots/03-check-print-preview-light.png) |

### 4. Custom Dashboards & Widget Builder
Create multiple Business or Personal dashboards with KPI cards (Cash & Runway, Net Worth, Action Needed Alerts, Goals), monthly income/spending charts, cash-flow sparklines, and read-only custom SQL widgets.

| Dark Mode | Light Mode |
| :---: | :---: |
| ![Custom Dashboards and Widget Builder — Dark Mode](docs/screenshots/04-dashboards-widgets.png) | ![Custom Dashboards and Widget Builder — Light Mode](docs/screenshots/04-dashboards-widgets-light.png) |

### 5. Side-by-Side Split View
Pin any two workspaces side-by-side (`Alt+S`) with independent scrolling and one-click pane swapping — e.g. Report Center alongside General Journal Entries, or Account Register alongside Bank Reconciliation.

| Dark Mode | Light Mode |
| :---: | :---: |
| ![Side-by-Side Split View — Dark Mode](docs/screenshots/05-split-view-reports.png) | ![Side-by-Side Split View — Light Mode](docs/screenshots/05-split-view-reports-light.png) |

### 6. Personal Finance Mode
One-click toggle between **Business** and **Personal** views — hiding A/R, A/P, Inventory, and debits/credits in favor of Net Worth, Cash Flow, Quick-Add Expense/Income/Transfer, and Monthly Spending by Category.

| Dark Mode | Light Mode |
| :---: | :---: |
| ![Personal Finance View — Dark Mode](docs/screenshots/06-personal-finance.png) | ![Personal Finance View — Light Mode](docs/screenshots/06-personal-finance-light.png) |

### 7. Cash Flow Forecasting, Goals & Vault Suite
30 / 60 / 90-day daily cash projections from open A/R, A/P, and memorized schedules, plus Avalanche vs. Snowball Debt Payoff planning, Smart Alerts, `#tags`, Receipt Vault, WAL-safe Backups, and App Lock PIN.

| Dark Mode | Light Mode |
| :---: | :---: |
| ![Cash Flow Forecasting and Planning Suite — Dark Mode](docs/screenshots/07-forecast-planning.png) | ![Cash Flow Forecasting and Planning Suite — Light Mode](docs/screenshots/07-forecast-planning-light.png) |

---

## Core Features

### Business Accounting (QuickBooks Desktop & Online Parity)
- **Full Double-Entry Ledger:** Strict balanced validation ($\sum \text{Debits} = \sum \text{Credits}$), Draft/Posted/Voided states, reversing entries, closing-date period lock, and full Audit Trail.
- **Customers & A/R:** Estimates (with progress invoicing), Sales Orders (with SO → PO drop-shipping), Paper-Style Create Invoices, Sales Receipts, Credit Memos, Customer Refunds, Receive Payments, Undeposited Funds Batch Deposits, Billing Statements, and A/R Aging.
- **Vendors & A/P:** Purchase Orders (full & partial receiving), Item Receipts, Enter Bills, Pay Bills, Vendor Credits, Write Checks (paper check face + 3-part print queue), Credit Card Charges, and IRS 1099-NEC tracking.
- **Inventory, Payroll, Sales Tax & Accounting Ops:** Weighted-average & lot-tracked inventory, BOM assemblies, Memorized recurring transactions, Sales Tax codes & remittance, Time tracking & Mileage logs, Payroll run + printable 941/W-2/1099-NEC forms, Multi-currency FX revaluation, Accountant's Copy export/import, and `.QBB / .QBW / .IIF / .QBO / .QBJ` import/export.
- **Dual-Engine Reporting:** Profit & Loss (Standard, by Class, Monthly/Quarterly), Job Profitability, Balance Sheet, Statement of Cash Flows, A/R & A/P Aging, Budget vs. Actual, Trial Balance, and General Ledger executed across both **SQLite** and **DuckDB**, with CSV and Excel export.

### Personal Finance Mode
- Clean Chart of Accounts & Categories template (`Personal Checking`, `High-Yield Savings`, `Groceries`, `Housing`, `Utilities`, etc.).
- Simplified plain-English navigation (`Personal Overview`, `Checkbook`, `Bank Sync & Reconcile`, `Recurring Bills & Budgets`, `Net Worth & Spending`).
- **Quick-Add Transaction** (`Expense`, `Income`, `Transfer`) without manually entering debits or credits.

### Bank Feeds & Live Sync
- **Manual Imports & Rules:** `.QBO`, `.OFX`, `.QFX`, `.CSV` bank feed import, auto-categorization rules, funds transfers, and split-pane statement reconciliation.
- **Live Bank Sync (BYOK):** Built-in **SimpleFIN Bridge** (`1500+` institutions via user Setup Token) and **Plaid** (`Client ID`, `Secret`, `Access Token`) integrations with step-by-step in-app key setup instructions. All credentials stay local in your company database.

### Analytics, Productivity & Security
- **`+ New` Quick-Create (`Alt+N`)** & **`Ctrl+K` Command Palette** for instant navigation and quick expense/income logging.
- **Custom Dashboards & Widget Builder** with drag/reorder layout and custom read-only SQLite queries.
- **Cash Flow Forecast (30/60/90 days)**, **Savings Goals & Debt Payoff Planner**, **Smart Alerts**, **Multi-Tagging (`#tags`)**, **Drag-and-Drop Receipt Vault**, **Point-in-Time WAL Backups**, and **App Lock PIN** (`Ctrl+Shift+L`).

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Alt + N` | Open **`+ New`** Quick-Create Menu |
| `Alt + S` | Toggle **Side-by-Side Split View** |
| `Ctrl + K` | Open **Command Palette & Quick Log** |
| `Ctrl + I` / `Ctrl + W` | Jump to **Create Invoice** / **Write Checks** |
| `Ctrl + A` / `Ctrl + R` | **Chart of Accounts** / **Account Register** |
| `Ctrl + J` / `Ctrl + G` | **Customer Center** / **General Journal Entries** |
| `Ctrl + T` / `Ctrl + F` | **Memorized Transactions** / **Global Find** |
| `Ctrl + Enter` | **Save & New** inside Invoice, Bill, Check, or JE |
| `Ctrl + Shift + Enter` | **Save & Close** inside Invoice, Bill, Check, or JE |
| `Tab` (last amount/rate cell) | Auto-append a new line item row |
| `t` / `+` / `-` / `m` / `h` / `y` / `r` | Classic QuickBooks date field shortcuts (today, ±1 day, month/year start/end) |
| `+`, `-`, `*`, `/` in amount inputs | Inline QuickBooks calculator (evaluates on `Enter` or `Tab`) |

---

## Workspace Architecture

- [`crates/ledger-core`](crates/ledger-core): Pure Rust domain models (`Money`, `Account`, `AccountType`, `AccountSubtype`, `NormalBalance`, `JournalEntry`, `JournalLine`), strict double-entry validation, and SMB / Retail / Personal Finance Chart of Accounts templates.
- [`crates/ledger-storage`](crates/ledger-storage): Hybrid persistence and analytics engine:
  - **SQLite (`rusqlite` WAL):** Transactional system of record (`company.ledger.db`) enforcing ACID writes, foreign keys, A/R & A/P ledgers, bank sync links, dashboards, goals, and audit trail logging.
  - **DuckDB (`duckdb`):** Analytical OLAP engine running financial statements, Trial Balance, and General Ledger rollups 100% offline.
- [`src-tauri`](src-tauri): Tauri v2 desktop backend exposing type-safe IPC commands.
- [`src`](src): React 18 + TypeScript + Tailwind CSS v4 desktop UI.

---

## Development & Testing

### Prerequisites
- **Node.js** `20+` and **npm**
- **Rust** toolchain (`stable`, via `rustup`)
- Platform Tauri v2 system dependencies (on Debian/Ubuntu: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`)

### Commands

```bash
# 1. Install frontend dependencies
npm install

# 2. Run all Rust unit & integration tests (SQLite + DuckDB parity tests)
cargo test --workspace

# 3. Build frontend & launch the Tauri desktop app in dev/local mode
npm run desktop

# 4. Build frontend production bundle only
npm run build

# 5. Build native desktop installers (.dmg / .app / .deb / .rpm / .AppImage / .exe / .msi)
npm run tauri build
```

> **Note for NTFS-mounted Linux workspaces (`ntfs3`):** Set `CARGO_TARGET_DIR=/tmp/ledger-target` when running Cargo commands so compiled proc-macro shared objects reside on a native POSIX filesystem.

---

## Installing on Windows (Certificate & Publisher Trust)

Ledger's Windows installers (`.exe` / `.msi`) include the required Visual C++ runtime libraries and are signed by **Not Rocket Science** (`support@nrs.ai`) when built with the release certificate.

- **Public Certificate:** [`deploy/not-rocket-science-codesign.cer`](deploy/not-rocket-science-codesign.cer) *(also attached to every release on the GitHub Releases page)*
- **Publisher / CN:** `Not Rocket Science` (`support@nrs.ai`)
- **SHA-1 Thumbprint:** `4CCA33BA92EFA26E55682E00BE560E215CED7EE6`

> **Important (UAC vs. Windows Defender SmartScreen):**
> - Installing `not-rocket-science-codesign.cer` into **Local Machine → Trusted Root Certification Authorities** (and **Trusted Publishers**) makes **File Properties → Digital Signatures** valid and changes the Windows UAC elevation prompt to **Verified publisher: Not Rocket Science**.
> - **Windows Defender SmartScreen** (*"Windows protected your PC"*) uses Microsoft's cloud reputation service and ignores local self-signed certificates on freshly downloaded internet files (Mark-of-the-Web). On a downloaded installer, click **More info → Run anyway**, or right-click the installer → **Properties → Unblock** (or run `Unblock-File` in PowerShell) before launching. Eliminating SmartScreen entirely for public downloads without local cert setup requires a commercial CA or Azure Trusted Signing certificate.
> - **Verify first:** Right-click the `.exe` or `.msi` → **Properties** → check for the **Digital Signatures** tab → select **Not Rocket Science** → **Details** → confirm it reports **This digital signature is OK**. (If there is no **Digital Signatures** tab, that build artifact was created without the `WINDOWS_CERTIFICATE` secret.)

### Option 1 — Certificate Import Wizard (GUI)

1. Download **`not-rocket-science-codesign.cer`** from the GitHub Releases assets (or [`deploy/not-rocket-science-codesign.cer`](deploy/not-rocket-science-codesign.cer)).
2. **Double-click** `not-rocket-science-codesign.cer` and click **Open** if Windows asks for confirmation.
3. Verify the **Issued to / Issued by** says **`Not Rocket Science`**, then click **Install Certificate…**.
4. Select **Local Machine** and click **Next** *(accept the UAC Administrator prompt)*.
5. Select **Place all certificates in the following store**, then click **Browse…**.
6. Choose **Trusted Root Certification Authorities** → click **OK** → **Next** → **Finish**.
7. Repeat steps 2–6 and also place a copy in **Trusted Publishers** so both UAC and Explorer trust the publisher.
8. Right-click the downloaded `.exe` / `.msi` → **Properties** → check **Unblock** (if shown) → click **OK**, then run the installer.

### Option 2 — PowerShell (Run as Administrator)

Right-click **Windows Terminal / PowerShell** → **Run as administrator**, then run:

```powershell
Import-Certificate -FilePath .\not-rocket-science-codesign.cer -CertStoreLocation Cert:\LocalMachine\Root
Import-Certificate -FilePath .\not-rocket-science-codesign.cer -CertStoreLocation Cert:\LocalMachine\TrustedPublisher
```

### Verify Before Installing (Optional)

```powershell
Get-AuthenticodeSignature .\Ledger_*_x64-setup.exe | Format-List Status, SignerCertificate
```

### How to Remove the Certificate Later

If you ever want to untrust the certificate, open an elevated PowerShell prompt and run:

```powershell
Get-ChildItem Cert:\LocalMachine\Root\4CCA33BA92EFA26E55682E00BE560E215CED7EE6, Cert:\LocalMachine\TrustedPublisher\4CCA33BA92EFA26E55682E00BE560E215CED7EE6 -ErrorAction SilentlyContinue | Remove-Item
```

---

## License

MIT
