use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LedgerError {
    #[error("Invalid monetary value: {0}")]
    InvalidMoney(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Journal entry is out of balance: Total Debits ({debits_cents} cents) != Total Credits ({credits_cents} cents)")]
    UnbalancedEntry {
        debits_cents: i64,
        credits_cents: i64,
    },

    #[error("Journal entry must have at least 2 lines (found {0})")]
    InsufficientLines(usize),

    #[error("Journal line {line_number} cannot have both debit ({debit_cents}) and credit ({credit_cents}) amounts")]
    DualDebitCreditLine {
        line_number: usize,
        debit_cents: i64,
        credit_cents: i64,
    },

    #[error("Journal line {line_number} must have a positive debit or credit amount")]
    ZeroAmountLine { line_number: usize },

    #[error("Journal line {line_number} has a negative amount")]
    NegativeAmountLine { line_number: usize },

    #[error("Entry date '{entry_date}' is on or before the company closing date '{closing_date}'")]
    ClosedPeriodViolation {
        entry_date: String,
        closing_date: String,
    },

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Storage error: {0}")]
    Storage(String),
}

pub type LedgerResult<T> = Result<T, LedgerError>;

