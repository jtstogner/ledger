use crate::account::AccountSubtype;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartTemplate {
    ServiceBusiness,
    RetailBusiness,
    Blank,
}

#[derive(Debug, Clone)]
pub struct SeedAccountSpec {
    pub code: &'static str,
    pub name: &'static str,
    pub subtype: AccountSubtype,
    pub parent_code: Option<&'static str>,
    pub description: &'static str,
    pub is_system: bool,
}

pub fn get_seed_accounts(template: ChartTemplate) -> Vec<SeedAccountSpec> {
    let mut base = vec![
        // Core System Equity Accounts
        SeedAccountSpec {
            code: "3000",
            name: "Opening Balance Equity",
            subtype: AccountSubtype::OpeningBalanceEquity,
            parent_code: None,
            description: "System offset account for opening account balances",
            is_system: true,
        },
        SeedAccountSpec {
            code: "3200",
            name: "Retained Earnings",
            subtype: AccountSubtype::RetainedEarnings,
            parent_code: None,
            description: "Accumulated net income retained in the business",
            is_system: true,
        },
    ];

    if template == ChartTemplate::Blank {
        return base;
    }

    // Standard SMB Accounts (Service & Retail)
    let mut smb = vec![
        // Assets (1000-1999)
        SeedAccountSpec {
            code: "1000",
            name: "Operating Checking",
            subtype: AccountSubtype::Bank,
            parent_code: None,
            description: "Primary business checking account",
            is_system: false,
        },
        SeedAccountSpec {
            code: "1050",
            name: "Business Savings / Reserve",
            subtype: AccountSubtype::Bank,
            parent_code: None,
            description: "Tax and operating reserve savings account",
            is_system: false,
        },
        SeedAccountSpec {
            code: "1100",
            name: "Accounts Receivable (A/R)",
            subtype: AccountSubtype::AccountsReceivable,
            parent_code: None,
            description: "Unpaid customer invoices",
            is_system: true,
        },
        SeedAccountSpec {
            code: "1200",
            name: "Undeposited Funds",
            subtype: AccountSubtype::OtherCurrentAsset,
            parent_code: None,
            description: "Customer payments received awaiting bank deposit",
            is_system: true,
        },
        SeedAccountSpec {
            code: "1300",
            name: "Prepaid Expenses",
            subtype: AccountSubtype::OtherCurrentAsset,
            parent_code: None,
            description: "Prepaid insurance, rent, and annual subscriptions",
            is_system: false,
        },
        SeedAccountSpec {
            code: "1500",
            name: "Property & Equipment",
            subtype: AccountSubtype::FixedAsset,
            parent_code: None,
            description: "Parent fixed asset account",
            is_system: false,
        },
        SeedAccountSpec {
            code: "1510",
            name: "Computer & Office Equipment",
            subtype: AccountSubtype::FixedAsset,
            parent_code: Some("1500"),
            description: "Laptops, workstations, servers, and office furniture",
            is_system: false,
        },
        SeedAccountSpec {
            code: "1590",
            name: "Accumulated Depreciation",
            subtype: AccountSubtype::FixedAsset,
            parent_code: Some("1500"),
            description: "Contra-asset tracking cumulative depreciation",
            is_system: false,
        },
        // Liabilities (2000-2999)
        SeedAccountSpec {
            code: "2000",
            name: "Accounts Payable (A/P)",
            subtype: AccountSubtype::AccountsPayable,
            parent_code: None,
            description: "Unpaid vendor bills",
            is_system: true,
        },
        SeedAccountSpec {
            code: "2100",
            name: "Corporate Credit Card",
            subtype: AccountSubtype::CreditCard,
            parent_code: None,
            description: "Primary business credit card",
            is_system: false,
        },
        SeedAccountSpec {
            code: "2200",
            name: "Sales Tax Payable",
            subtype: AccountSubtype::OtherCurrentLiability,
            parent_code: None,
            description: "Collected sales tax awaiting remittance",
            is_system: false,
        },
        SeedAccountSpec {
            code: "2300",
            name: "Payroll Liabilities",
            subtype: AccountSubtype::OtherCurrentLiability,
            parent_code: None,
            description: "Accrued wages and payroll tax withholdings",
            is_system: false,
        },
        SeedAccountSpec {
            code: "2400",
            name: "Unearned / Deferred Revenue",
            subtype: AccountSubtype::OtherCurrentLiability,
            parent_code: None,
            description: "Customer retainers and advance payments",
            is_system: false,
        },
        SeedAccountSpec {
            code: "2700",
            name: "Equipment Term Loan",
            subtype: AccountSubtype::LongTermLiability,
            parent_code: None,
            description: "Long-term note payable",
            is_system: false,
        },
        // Equity (3000-3999)
        SeedAccountSpec {
            code: "3100",
            name: "Owner's Capital / Investment",
            subtype: AccountSubtype::OwnersEquity,
            parent_code: None,
            description: "Owner capital contributions",
            is_system: false,
        },
        SeedAccountSpec {
            code: "3150",
            name: "Owner's Draw / Distributions",
            subtype: AccountSubtype::OwnersEquity,
            parent_code: Some("3100"),
            description: "Owner withdrawals and distributions",
            is_system: false,
        },
        // Revenue (4000-4999)
        SeedAccountSpec {
            code: "4000",
            name: "Service & Consulting Revenue",
            subtype: AccountSubtype::Income,
            parent_code: None,
            description: "Primary revenue from services and consulting",
            is_system: false,
        },
        SeedAccountSpec {
            code: "4800",
            name: "Sales Discounts & Allowances",
            subtype: AccountSubtype::Income,
            parent_code: None,
            description: "Contra-revenue for early payment or promotional discounts",
            is_system: false,
        },
        SeedAccountSpec {
            code: "4900",
            name: "Interest & Other Income",
            subtype: AccountSubtype::OtherIncome,
            parent_code: None,
            description: "Bank interest and miscellaneous non-operating income",
            is_system: false,
        },
        // Expenses (5000-6999)
        SeedAccountSpec {
            code: "6000",
            name: "Advertising & Marketing",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "Campaigns, sponsorships, and promotional expenses",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6050",
            name: "Bank Charges & Processing Fees",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "Wire fees, ACH fees, and monthly maintenance fees",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6100",
            name: "Contractors & Outside Services",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "1099 independent contractors and freelancers",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6200",
            name: "Insurance Expense",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "General liability and E&O business insurance",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6300",
            name: "Legal & Accounting Fees",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "CPA, bookkeeping, and legal counsel fees",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6400",
            name: "Office Supplies & Postage",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "Consumable office supplies and shipping",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6500",
            name: "Payroll Expenses",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "Salaries, wages, and employer payroll taxes",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6600",
            name: "Rent & Lease",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "Office and facility rent",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6700",
            name: "Software & Cloud Subscriptions",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "SaaS tools, hosting, and developer licenses",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6800",
            name: "Utilities & Internet",
            subtype: AccountSubtype::Expense,
            parent_code: None,
            description: "Electricity, water, fiber internet, and phone",
            is_system: false,
        },
        SeedAccountSpec {
            code: "6900",
            name: "Depreciation Expense",
            subtype: AccountSubtype::OtherExpense,
            parent_code: None,
            description: "Periodic depreciation of fixed assets",
            is_system: false,
        },
    ];

    if template == ChartTemplate::RetailBusiness {
        smb.push(SeedAccountSpec {
            code: "1400",
            name: "Inventory Asset",
            subtype: AccountSubtype::Inventory,
            parent_code: None,
            description: "Merchandise held for resale",
            is_system: false,
        });
        smb.push(SeedAccountSpec {
            code: "4100",
            name: "Product & Merchandise Sales",
            subtype: AccountSubtype::Income,
            parent_code: None,
            description: "Gross revenue from physical product sales",
            is_system: false,
        });
        smb.push(SeedAccountSpec {
            code: "5000",
            name: "Cost of Goods Sold (COGS)",
            subtype: AccountSubtype::CostOfGoodsSold,
            parent_code: None,
            description: "Direct cost of inventory sold",
            is_system: false,
        });
        smb.push(SeedAccountSpec {
            code: "5100",
            name: "Freight & Inbound Shipping",
            subtype: AccountSubtype::CostOfGoodsSold,
            parent_code: Some("5000"),
            description: "Inbound freight and customs duties",
            is_system: false,
        });
    }

    base.extend(smb);
    base.sort_by(|a, b| a.code.cmp(b.code));
    base
}

