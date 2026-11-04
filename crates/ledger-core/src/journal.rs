use crate::error::{LedgerError, LedgerResult};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntryStatus {
    Draft,
    Posted,
    Voided,
}

impl EntryStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            EntryStatus::Draft => "DRAFT",
            EntryStatus::Posted => "POSTED",
            EntryStatus::Voided => "VOIDED",
        }
    }
}

impl fmt::Display for EntryStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for EntryStatus {
    type Err = LedgerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_uppercase().as_str() {
            "DRAFT" => Ok(EntryStatus::Draft),
            "POSTED" => Ok(EntryStatus::Posted),
            "VOIDED" => Ok(EntryStatus::Voided),
            other => Err(LedgerError::Validation(format!(
                "Invalid journal entry status '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JournalLine {
    pub id: String,
    pub journal_entry_id: String,
    pub line_number: usize,
    pub account_id: String,
    pub account_code: String,
    pub account_name: String,
    pub description: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JournalEntry {
    pub id: String,
    pub entry_number: String,
    pub entry_date: String,
    pub memo: String,
    pub status: EntryStatus,
    pub source_type: String,
    pub source_id: Option<String>,
    pub reversed_by_id: Option<String>,
    pub created_at: String,
    pub posted_at: Option<String>,
    pub lines: Vec<JournalLine>,
    pub total_debit_cents: i64,
    pub total_credit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewJournalLineInput {
    pub account_id: String,
    pub description: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewJournalEntryInput {
    pub entry_number: Option<String>,
    pub entry_date: String,
    pub memo: String,
    pub post_immediately: bool,
    pub source_type: Option<String>,
    pub lines: Vec<NewJournalLineInput>,
}

/// Validates ISO date string `YYYY-MM-DD`.
pub fn validate_iso_date(date_str: &str) -> LedgerResult<NaiveDate> {
    NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d").map_err(|_| {
        LedgerError::Validation(format!(
            "Invalid date '{}' (expected YYYY-MM-DD format)",
            date_str
        ))
    })
}

/// Validates a journal entry's date, lines, and strict double-entry balance.
/// Returns `(total_debit_cents, total_credit_cents)`.
pub fn validate_journal_entry_input(
    input: &NewJournalEntryInput,
    closing_date: Option<&str>,
) -> LedgerResult<(i64, i64)> {
    let parsed_date = validate_iso_date(&input.entry_date)?;

    if let Some(close_str) = closing_date {
        if !close_str.trim().is_empty() {
            let close_date = validate_iso_date(close_str)?;
            if parsed_date <= close_date {
                return Err(LedgerError::ClosedPeriodViolation {
                    entry_date: input.entry_date.clone(),
                    closing_date: close_str.to_string(),
                });
            }
        }
    }

    if input.lines.len() < 2 {
        return Err(LedgerError::InsufficientLines(input.lines.len()));
    }

    let mut total_debits: i64 = 0;
    let mut total_credits: i64 = 0;

    for (idx, line) in input.lines.iter().enumerate() {
        let line_number = idx + 1;

        if line.account_id.trim().is_empty() {
            return Err(LedgerError::Validation(format!(
                "Journal line {} is missing an account",
                line_number
            )));
        }

        if line.debit_cents < 0 || line.credit_cents < 0 {
            return Err(LedgerError::NegativeAmountLine { line_number });
        }

        if line.debit_cents > 0 && line.credit_cents > 0 {
            return Err(LedgerError::DualDebitCreditLine {
                line_number,
                debit_cents: line.debit_cents,
                credit_cents: line.credit_cents,
            });
        }

        if line.debit_cents == 0 && line.credit_cents == 0 {
            return Err(LedgerError::ZeroAmountLine { line_number });
        }

        total_debits = total_debits
            .checked_add(line.debit_cents)
            .ok_or_else(|| LedgerError::Validation("Debit total overflow".to_string()))?;
        total_credits = total_credits
            .checked_add(line.credit_cents)
            .ok_or_else(|| LedgerError::Validation("Credit total overflow".to_string()))?;
    }

    if total_debits != total_credits {
        return Err(LedgerError::UnbalancedEntry {
            debits_cents: total_debits,
            credits_cents: total_credits,
        });
    }

    Ok((total_debits, total_credits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_journal_entry() {
        let input = NewJournalEntryInput {
            entry_number: Some("JE-0001".to_string()),
            entry_date: "2026-11-04".to_string(),
            memo: "Owner capital contribution".to_string(),
            post_immediately: true,
            source_type: None,
            lines: vec![
                NewJournalLineInput {
                    account_id: "acc-bank".to_string(),
                    description: "Deposit to operating checking".to_string(),
                    debit_cents: 250_000,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: "acc-equity".to_string(),
                    description: "Initial owner investment".to_string(),
                    debit_cents: 0,
                    credit_cents: 250_000,
                },
            ],
        };

        let (dr, cr) = validate_journal_entry_input(&input, None).unwrap();
        assert_eq!(dr, 250_000);
        assert_eq!(cr, 250_000);
    }

    #[test]
    fn test_unbalanced_journal_entry_rejected() {
        let input = NewJournalEntryInput {
            entry_number: None,
            entry_date: "2026-11-04".to_string(),
            memo: "Unbalanced test".to_string(),
            post_immediately: true,
            source_type: None,
            lines: vec![
                NewJournalLineInput {
                    account_id: "acc-1".to_string(),
                    description: "".to_string(),
                    debit_cents: 10000,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: "acc-2".to_string(),
                    description: "".to_string(),
                    debit_cents: 0,
                    credit_cents: 9500,
                },
            ],
        };

        let err = validate_journal_entry_input(&input, None).unwrap_err();
        assert_eq!(
            err,
            LedgerError::UnbalancedEntry {
                debits_cents: 10000,
                credits_cents: 9500
            }
        );
    }

    #[test]
    fn test_dual_debit_credit_line_rejected() {
        let input = NewJournalEntryInput {
            entry_number: None,
            entry_date: "2026-11-04".to_string(),
            memo: "Dual line".to_string(),
            post_immediately: true,
            source_type: None,
            lines: vec![
                NewJournalLineInput {
                    account_id: "acc-1".to_string(),
                    description: "".to_string(),
                    debit_cents: 500,
                    credit_cents: 500,
                },
                NewJournalLineInput {
                    account_id: "acc-2".to_string(),
                    description: "".to_string(),
                    debit_cents: 0,
                    credit_cents: 500,
                },
            ],
        };

        let err = validate_journal_entry_input(&input, None).unwrap_err();
        assert_eq!(
            err,
            LedgerError::DualDebitCreditLine {
                line_number: 1,
                debit_cents: 500,
                credit_cents: 500
            }
        );
    }

    #[test]
    fn test_closed_period_rejected() {
        let input = NewJournalEntryInput {
            entry_number: None,
            entry_date: "2025-12-31".to_string(),
            memo: "Prior year entry".to_string(),
            post_immediately: true,
            source_type: None,
            lines: vec![
                NewJournalLineInput {
                    account_id: "acc-1".to_string(),
                    description: "".to_string(),
                    debit_cents: 1000,
                    credit_cents: 0,
                },
                NewJournalLineInput {
                    account_id: "acc-2".to_string(),
                    description: "".to_string(),
                    debit_cents: 0,
                    credit_cents: 1000,
                },
            ],
        };

        let err = validate_journal_entry_input(&input, Some("2025-12-31")).unwrap_err();
        assert_eq!(
            err,
            LedgerError::ClosedPeriodViolation {
                entry_date: "2025-12-31".to_string(),
                closing_date: "2025-12-31".to_string()
            }
        );
    }
}

