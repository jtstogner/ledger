use crate::error::{LedgerError, LedgerResult};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NormalBalance {
    Debit,
    Credit,
}

impl NormalBalance {
    pub fn as_str(&self) -> &'static str {
        match self {
            NormalBalance::Debit => "DEBIT",
            NormalBalance::Credit => "CREDIT",
        }
    }

    /// Computes the signed balance in the account's normal direction:
    /// - For Debit-normal accounts: `debit_cents - credit_cents`
    /// - For Credit-normal accounts: `credit_cents - debit_cents`
    pub fn compute_balance(&self, debit_cents: i64, credit_cents: i64) -> i64 {
        match self {
            NormalBalance::Debit => debit_cents - credit_cents,
            NormalBalance::Credit => credit_cents - debit_cents,
        }
    }
}

impl fmt::Display for NormalBalance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for NormalBalance {
    type Err = LedgerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_uppercase().as_str() {
            "DEBIT" | "DR" => Ok(NormalBalance::Debit),
            "CREDIT" | "CR" => Ok(NormalBalance::Credit),
            other => Err(LedgerError::Validation(format!(
                "Invalid normal balance '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccountType {
    Asset,
    Liability,
    Equity,
    Revenue,
    Expense,
}

impl AccountType {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountType::Asset => "ASSET",
            AccountType::Liability => "LIABILITY",
            AccountType::Equity => "EQUITY",
            AccountType::Revenue => "REVENUE",
            AccountType::Expense => "EXPENSE",
        }
    }

    pub fn normal_balance(&self) -> NormalBalance {
        match self {
            AccountType::Asset | AccountType::Expense => NormalBalance::Debit,
            AccountType::Liability | AccountType::Equity | AccountType::Revenue => {
                NormalBalance::Credit
            }
        }
    }

    pub fn sort_order(&self) -> u8 {
        match self {
            AccountType::Asset => 1,
            AccountType::Liability => 2,
            AccountType::Equity => 3,
            AccountType::Revenue => 4,
            AccountType::Expense => 5,
        }
    }
}

impl fmt::Display for AccountType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for AccountType {
    type Err = LedgerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_uppercase().as_str() {
            "ASSET" => Ok(AccountType::Asset),
            "LIABILITY" => Ok(AccountType::Liability),
            "EQUITY" => Ok(AccountType::Equity),
            "REVENUE" | "INCOME" => Ok(AccountType::Revenue),
            "EXPENSE" => Ok(AccountType::Expense),
            other => Err(LedgerError::Validation(format!(
                "Unknown account type '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccountSubtype {
    // Asset subtypes
    Bank,
    AccountsReceivable,
    OtherCurrentAsset,
    Inventory,
    FixedAsset,
    OtherAsset,
    // Liability subtypes
    AccountsPayable,
    CreditCard,
    OtherCurrentLiability,
    LongTermLiability,
    // Equity subtypes
    OwnersEquity,
    RetainedEarnings,
    OpeningBalanceEquity,
    // Revenue subtypes
    Income,
    OtherIncome,
    // Expense subtypes
    CostOfGoodsSold,
    Expense,
    OtherExpense,
}

impl AccountSubtype {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountSubtype::Bank => "BANK",
            AccountSubtype::AccountsReceivable => "ACCOUNTS_RECEIVABLE",
            AccountSubtype::OtherCurrentAsset => "OTHER_CURRENT_ASSET",
            AccountSubtype::Inventory => "INVENTORY",
            AccountSubtype::FixedAsset => "FIXED_ASSET",
            AccountSubtype::OtherAsset => "OTHER_ASSET",
            AccountSubtype::AccountsPayable => "ACCOUNTS_PAYABLE",
            AccountSubtype::CreditCard => "CREDIT_CARD",
            AccountSubtype::OtherCurrentLiability => "OTHER_CURRENT_LIABILITY",
            AccountSubtype::LongTermLiability => "LONG_TERM_LIABILITY",
            AccountSubtype::OwnersEquity => "OWNERS_EQUITY",
            AccountSubtype::RetainedEarnings => "RETAINED_EARNINGS",
            AccountSubtype::OpeningBalanceEquity => "OPENING_BALANCE_EQUITY",
            AccountSubtype::Income => "INCOME",
            AccountSubtype::OtherIncome => "OTHER_INCOME",
            AccountSubtype::CostOfGoodsSold => "COST_OF_GOODS_SOLD",
            AccountSubtype::Expense => "EXPENSE",
            AccountSubtype::OtherExpense => "OTHER_EXPENSE",
        }
    }

    pub fn account_type(&self) -> AccountType {
        match self {
            AccountSubtype::Bank
            | AccountSubtype::AccountsReceivable
            | AccountSubtype::OtherCurrentAsset
            | AccountSubtype::Inventory
            | AccountSubtype::FixedAsset
            | AccountSubtype::OtherAsset => AccountType::Asset,
            AccountSubtype::AccountsPayable
            | AccountSubtype::CreditCard
            | AccountSubtype::OtherCurrentLiability
            | AccountSubtype::LongTermLiability => AccountType::Liability,
            AccountSubtype::OwnersEquity
            | AccountSubtype::RetainedEarnings
            | AccountSubtype::OpeningBalanceEquity => AccountType::Equity,
            AccountSubtype::Income | AccountSubtype::OtherIncome => AccountType::Revenue,
            AccountSubtype::CostOfGoodsSold
            | AccountSubtype::Expense
            | AccountSubtype::OtherExpense => AccountType::Expense,
        }
    }
}

impl fmt::Display for AccountSubtype {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for AccountSubtype {
    type Err = LedgerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_uppercase().as_str() {
            "BANK" => Ok(AccountSubtype::Bank),
            "ACCOUNTS_RECEIVABLE" => Ok(AccountSubtype::AccountsReceivable),
            "OTHER_CURRENT_ASSET" => Ok(AccountSubtype::OtherCurrentAsset),
            "INVENTORY" => Ok(AccountSubtype::Inventory),
            "FIXED_ASSET" => Ok(AccountSubtype::FixedAsset),
            "OTHER_ASSET" => Ok(AccountSubtype::OtherAsset),
            "ACCOUNTS_PAYABLE" => Ok(AccountSubtype::AccountsPayable),
            "CREDIT_CARD" => Ok(AccountSubtype::CreditCard),
            "OTHER_CURRENT_LIABILITY" => Ok(AccountSubtype::OtherCurrentLiability),
            "LONG_TERM_LIABILITY" => Ok(AccountSubtype::LongTermLiability),
            "OWNERS_EQUITY" => Ok(AccountSubtype::OwnersEquity),
            "RETAINED_EARNINGS" => Ok(AccountSubtype::RetainedEarnings),
            "OPENING_BALANCE_EQUITY" => Ok(AccountSubtype::OpeningBalanceEquity),
            "INCOME" => Ok(AccountSubtype::Income),
            "OTHER_INCOME" => Ok(AccountSubtype::OtherIncome),
            "COST_OF_GOODS_SOLD" => Ok(AccountSubtype::CostOfGoodsSold),
            "EXPENSE" => Ok(AccountSubtype::Expense),
            "OTHER_EXPENSE" => Ok(AccountSubtype::OtherExpense),
            other => Err(LedgerError::Validation(format!(
                "Unknown account subtype '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompanyMetadata {
    pub id: String,
    pub name: String,
    pub legal_name: String,
    pub currency_code: String,
    pub fiscal_year_start_month: u8,
    pub closing_date: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub code: String,
    pub name: String,
    pub account_type: AccountType,
    pub account_subtype: AccountSubtype,
    pub normal_balance: NormalBalance,
    pub parent_id: Option<String>,
    pub description: String,
    pub is_active: bool,
    pub is_system: bool,
    pub opening_balance_cents: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountWithBalance {
    pub account: Account,
    pub total_debit_cents: i64,
    pub total_credit_cents: i64,
    /// Balance in the account's normal direction (positive means normal balance).
    pub balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewAccountInput {
    pub code: String,
    pub name: String,
    pub account_subtype: AccountSubtype,
    pub parent_id: Option<String>,
    pub description: String,
    pub opening_balance_cents: i64,
    pub opening_balance_date: Option<String>,
}

impl NewAccountInput {
    pub fn validate(&self) -> LedgerResult<()> {
        if self.code.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Account number/code cannot be empty".to_string(),
            ));
        }
        if self.name.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Account name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAccountInput {
    pub id: String,
    pub code: String,
    pub name: String,
    pub account_subtype: AccountSubtype,
    pub parent_id: Option<String>,
    pub description: String,
    pub is_active: bool,
}

impl UpdateAccountInput {
    pub fn validate(&self) -> LedgerResult<()> {
        if self.code.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Account number/code cannot be empty".to_string(),
            ));
        }
        if self.name.trim().is_empty() {
            return Err(LedgerError::Validation(
                "Account name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normal_balances_and_subtypes() {
        assert_eq!(AccountSubtype::Bank.account_type(), AccountType::Asset);
        assert_eq!(
            AccountSubtype::Bank.account_type().normal_balance(),
            NormalBalance::Debit
        );
        assert_eq!(
            AccountSubtype::AccountsPayable.account_type(),
            AccountType::Liability
        );
        assert_eq!(
            AccountSubtype::AccountsPayable
                .account_type()
                .normal_balance(),
            NormalBalance::Credit
        );
        assert_eq!(NormalBalance::Debit.compute_balance(5000, 1500), 3500);
        assert_eq!(NormalBalance::Credit.compute_balance(1500, 5000), 3500);
    }
}

