# Ledger

An offline-first desktop SMB accounting application (QuickBooks clone) built in **Rust**, **Tauri v2**, **React + TypeScript + Tailwind CSS**, and a **hybrid SQLite (OLTP) + DuckDB (OLAP)** storage engine.

## Workspace Architecture

- [`crates/ledger-core`](crates/ledger-core): Pure Rust domain models (`Money`, `Account`, `AccountType`, `AccountSubtype`, `NormalBalance`, `JournalEntry`, `JournalLine`), strict double-entry validation ($\sum \text{Debits} = \sum \text{Credits}$), and standard SMB Chart of Accounts templates.
- [`crates/ledger-storage`](crates/ledger-storage): Dual-database persistence and reporting engine:
  - **SQLite (`rusqlite`)**: Transactional system of record (`company.ledger.db`) enforcing ACID writes, foreign keys, opening balances, reversals, voiding, and audit trail logging.
  - **DuckDB (`duckdb`)**: Analytical OLAP reporting engine executing Trial Balance and General Ledger rollups 100% offline with microsecond telemetry.
- [`src-tauri`](src-tauri): Tauri v2 desktop host exposing type-safe IPC commands.
- [`src`](src): React + TypeScript + Tailwind CSS desktop interface (Chart of Accounts, Make General Journal Entries, Account Register, Dual-Engine Trial Balance & General Ledger Reports, and Company Period Lock / Audit Trail).

## Development & Testing

```bash
# Run all Rust unit & integration tests (SQLite + DuckDB parity tests)
cargo test --workspace

# Build the frontend UI
npm install
npm run build
```
