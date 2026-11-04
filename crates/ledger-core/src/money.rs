use crate::error::{LedgerError, LedgerResult};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Exact monetary value stored in integer minor units (cents).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct Money(pub i64);

impl Money {
    pub const ZERO: Self = Self(0);

    pub fn from_cents(cents: i64) -> Self {
        Self(cents)
    }

    pub fn cents(self) -> i64 {
        self.0
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub fn abs(self) -> Self {
        Self(self.0.abs())
    }

    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        self.0.checked_add(rhs.0).map(Self)
    }

    pub fn checked_sub(self, rhs: Self) -> Option<Self> {
        self.0.checked_sub(rhs.0).map(Self)
    }

    /// Parses a decimal string like "1234.56", "$1,234.56", "-50.25", or "(50.25)" into cents.
    pub fn parse_decimal(input: &str) -> LedgerResult<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Ok(Self::ZERO);
        }

        let (is_paren_neg, inner) = if trimmed.starts_with('(') && trimmed.ends_with(')') {
            (true, &trimmed[1..trimmed.len() - 1])
        } else {
            (false, trimmed)
        };

        let cleaned: String = inner
            .chars()
            .filter(|c| *c != '$' && *c != ',' && *c != ' ')
            .collect();

        if cleaned.is_empty() {
            return Ok(Self::ZERO);
        }

        let (is_sign_neg, unsigned) = if let Some(rest) = cleaned.strip_prefix('-') {
            (true, rest)
        } else if let Some(rest) = cleaned.strip_prefix('+') {
            (false, rest)
        } else {
            (false, cleaned.as_str())
        };

        let is_negative = is_paren_neg ^ is_sign_neg;

        let parts: Vec<&str> = unsigned.split('.').collect();
        if parts.len() > 2 {
            return Err(LedgerError::InvalidMoney(format!(
                "Multiple decimal points in '{}'",
                input
            )));
        }

        let major_str = parts[0];
        let major: i64 = if major_str.is_empty() {
            0
        } else {
            major_str.parse::<i64>().map_err(|_| {
                LedgerError::InvalidMoney(format!("Invalid major units in '{}'", input))
            })?
        };

        let minor: i64 = if parts.len() == 2 {
            let frac = parts[1];
            match frac.len() {
                0 => 0,
                1 => {
                    frac.parse::<i64>().map_err(|_| {
                        LedgerError::InvalidMoney(format!("Invalid cents in '{}'", input))
                    })? * 10
                }
                2 => frac.parse::<i64>().map_err(|_| {
                    LedgerError::InvalidMoney(format!("Invalid cents in '{}'", input))
                })?,
                _ => {
                    return Err(LedgerError::InvalidMoney(format!(
                        "Too many decimal places in '{}' (max 2)",
                        input
                    )))
                }
            }
        } else {
            0
        };

        let total = major
            .checked_mul(100)
            .and_then(|m| m.checked_add(minor))
            .ok_or_else(|| LedgerError::InvalidMoney(format!("Overflow in '{}'", input)))?;

        Ok(Self(if is_negative { -total } else { total }))
    }

    /// Formats in standard accounting style: `$1,234.56` or `($1,234.56)` when negative.
    pub fn format_accounting(self) -> String {
        let abs = self.0.unsigned_abs();
        let dollars = abs / 100;
        let cents = abs % 100;
        let dollars_formatted = format_with_commas(dollars);
        if self.0 < 0 {
            format!("(${}.{:02})", dollars_formatted, cents)
        } else {
            format!("${}.{:02}", dollars_formatted, cents)
        }
    }
}

fn format_with_commas(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut groups = Vec::new();
    while n > 0 {
        groups.push(n % 1000);
        n /= 1000;
    }
    groups.reverse();
    let mut out = String::new();
    for (idx, group) in groups.iter().enumerate() {
        if idx == 0 {
            out.push_str(&group.to_string());
        } else {
            out.push_str(&format!(",{:03}", group));
        }
    }
    out
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_accounting())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_decimal_variants() {
        assert_eq!(Money::parse_decimal("0").unwrap(), Money(0));
        assert_eq!(Money::parse_decimal("12.34").unwrap(), Money(1234));
        assert_eq!(Money::parse_decimal("$1,234.50").unwrap(), Money(123450));
        assert_eq!(Money::parse_decimal("-99.9").unwrap(), Money(-9990));
        assert_eq!(Money::parse_decimal("($450.25)").unwrap(), Money(-45025));
        assert_eq!(Money::parse_decimal(".75").unwrap(), Money(75));
        assert!(Money::parse_decimal("12.345").is_err());
    }

    #[test]
    fn test_format_accounting() {
        assert_eq!(Money(0).format_accounting(), "$0.00");
        assert_eq!(Money(123456).format_accounting(), "$1,234.56");
        assert_eq!(Money(-123456).format_accounting(), "($1,234.56)");
        assert_eq!(Money(5).format_accounting(), "$0.05");
    }
}

