use crate::navigation::{
    ApSubTab, ArSubTab, BankingSubTab, NavCommand, NavSection, OpsSubTab, ReportSubTab,
};
use crate::theme::{
    badge, card_frame, format_cents, sub_card_frame, ThemeMode, AMBER, EMERALD, EMERALD_LIGHT,
    PURPLE, ROSE, SKY,
};
use egui::{Color32, RichText, ScrollArea, Ui};
use ledger_core::{AccountSubtype, AccountType, AccountWithBalance, CompanyMetadata};

pub fn render_home_view(
    ui: &mut Ui,
    theme: ThemeMode,
    company: Option<&CompanyMetadata>,
    accounts: &[AccountWithBalance],
) -> Option<NavCommand> {
    let mut cmd = None;

    let cash_cents: i64 = accounts
        .iter()
        .filter(|a| a.account.is_active && a.account.account_subtype == AccountSubtype::Bank)
        .map(|a| a.balance_cents)
        .sum();

    let ar_cents: i64 = accounts
        .iter()
        .filter(|a| {
            a.account.is_active && a.account.account_subtype == AccountSubtype::AccountsReceivable
        })
        .map(|a| a.balance_cents)
        .sum();

    let ap_cents: i64 = accounts
        .iter()
        .filter(|a| {
            a.account.is_active && a.account.account_subtype == AccountSubtype::AccountsPayable
        })
        .map(|a| a.balance_cents)
        .sum();

    let revenue_cents: i64 = accounts
        .iter()
        .filter(|a| a.account.is_active && a.account.account_type == AccountType::Revenue)
        .map(|a| a.balance_cents)
        .sum();

    let expense_cents: i64 = accounts
        .iter()
        .filter(|a| a.account.is_active && a.account.account_type == AccountType::Expense)
        .map(|a| a.balance_cents)
        .sum();

    let net_income_cents = revenue_cents - expense_cents;

    ScrollArea::vertical()
        .id_salt("home_workflow_scroll")
        .show(ui, |ui| {
            // Header Banner
            card_frame(theme).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(
                                    company
                                        .map(|c| c.name.as_str())
                                        .unwrap_or("Northstar Engineering LLC"),
                                )
                                .size(19.0)
                                .strong(),
                            );
                            badge(ui, "QuickBooks Desktop Workflow", EMERALD);
                            badge(ui, "Native Rust (egui)", SKY);
                        });
                        ui.label(
                            RichText::new(
                                "Click any workflow node below to jump directly to the corresponding transaction window, center, or financial statement.",
                            )
                            .size(12.0)
                            .color(Color32::GRAY),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(RichText::new("📊 Profit & Loss").color(EMERALD_LIGHT))
                            .clicked()
                        {
                            cmd = Some(NavCommand::OpenReport(ReportSubTab::ProfitAndLoss));
                        }
                        if ui
                            .button(RichText::new("⚖ Balance Sheet").color(SKY))
                            .clicked()
                        {
                            cmd = Some(NavCommand::OpenReport(ReportSubTab::BalanceSheet));
                        }
                        if ui.button("🔍 Global Find (Ctrl+F)").clicked() {
                            cmd = Some(NavCommand::OpenGlobalFind);
                        }
                    });
                });
            });

            ui.add_space(10.0);

            // 4 KPI Cards
            ui.columns(4, |cols| {
                card_frame(theme).show(&mut cols[0], |ui| {
                    ui.label(
                        RichText::new("CASH & BANK BALANCES")
                            .size(10.5)
                            .strong()
                            .color(Color32::GRAY),
                    );
                    ui.label(
                        RichText::new(format_cents(cash_cents))
                            .size(18.0)
                            .strong()
                            .monospace()
                            .color(EMERALD_LIGHT),
                    );
                    if ui.small_button("Open Bank Register ->").clicked() {
                        cmd = Some(NavCommand::OpenSection(NavSection::AccountRegister));
                    }
                });

                card_frame(theme).show(&mut cols[1], |ui| {
                    ui.label(
                        RichText::new("ACCOUNTS RECEIVABLE (A/R)")
                            .size(10.5)
                            .strong()
                            .color(Color32::GRAY),
                    );
                    ui.label(
                        RichText::new(format_cents(ar_cents))
                            .size(18.0)
                            .strong()
                            .monospace()
                            .color(SKY),
                    );
                    if ui.small_button("A/R Aging & Invoices ->").clicked() {
                        cmd = Some(NavCommand::OpenAr(ArSubTab::Invoices));
                    }
                });

                card_frame(theme).show(&mut cols[2], |ui| {
                    ui.label(
                        RichText::new("ACCOUNTS PAYABLE (A/P)")
                            .size(10.5)
                            .strong()
                            .color(Color32::GRAY),
                    );
                    ui.label(
                        RichText::new(format_cents(ap_cents))
                            .size(18.0)
                            .strong()
                            .monospace()
                            .color(AMBER),
                    );
                    if ui.small_button("Enter & Pay Bills ->").clicked() {
                        cmd = Some(NavCommand::OpenAp(ApSubTab::Bills));
                    }
                });

                card_frame(theme).show(&mut cols[3], |ui| {
                    ui.label(
                        RichText::new("YTD NET INCOME")
                            .size(10.5)
                            .strong()
                            .color(Color32::GRAY),
                    );
                    ui.label(
                        RichText::new(format_cents(net_income_cents))
                            .size(18.0)
                            .strong()
                            .monospace()
                            .color(if net_income_cents >= 0 {
                                EMERALD_LIGHT
                            } else {
                                ROSE
                            }),
                    );
                    if ui.small_button("View Income Statement ->").clicked() {
                        cmd = Some(NavCommand::OpenReport(ReportSubTab::ProfitAndLoss));
                    }
                });
            });

            ui.add_space(12.0);

            // Lane 1: Vendors & Payables (A/P) Workflow
            card_frame(theme).show(ui, |ui| {
                ui.horizontal(|ui| {
                    badge(ui, "VENDORS & PAYABLES (A/P)", AMBER);
                    ui.label(
                        RichText::new(
                            "Purchase Orders  ──▶  Receive Inventory / Enter Bills  ──▶  Pay Bills / Write Checks",
                        )
                        .size(12.0)
                        .color(Color32::GRAY),
                    );
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if workflow_node(
                        ui,
                        theme,
                        "🏢 Vendor Center",
                        "Manage suppliers, 1099 flags & terms",
                        AMBER,
                    ) {
                        cmd = Some(NavCommand::OpenAp(ApSubTab::Center));
                    }
                    ui.label(RichText::new("──▶").strong().color(AMBER));
                    if workflow_node(
                        ui,
                        theme,
                        "📋 Purchase Orders",
                        "Issue POs & receive partial/full stock",
                        AMBER,
                    ) {
                        cmd = Some(NavCommand::OpenAp(ApSubTab::PurchaseOrders));
                    }
                    ui.label(RichText::new("──▶").strong().color(AMBER));
                    if workflow_node(
                        ui,
                        theme,
                        "📥 Enter Bills",
                        "Record vendor bills & inventory receipts",
                        AMBER,
                    ) {
                        cmd = Some(NavCommand::OpenAp(ApSubTab::Bills));
                    }
                    ui.label(RichText::new("──▶").strong().color(AMBER));
                    if workflow_node(
                        ui,
                        theme,
                        "💳 Pay Bills",
                        "Allocate payments across open bills",
                        AMBER,
                    ) {
                        cmd = Some(NavCommand::OpenAp(ApSubTab::PayBills));
                    }
                    ui.label(RichText::new("•").color(Color32::GRAY));
                    if workflow_node(
                        ui,
                        theme,
                        "✒ Write Checks (Ctrl+W)",
                        "Direct check, CC & ACH disbursements",
                        AMBER,
                    ) {
                        cmd = Some(NavCommand::OpenAp(ApSubTab::ChecksAndCc));
                    }
                    if workflow_node(
                        ui,
                        theme,
                        "🏷 Vendor Credits & 1099s",
                        "Apply credits & run 1099-NEC report",
                        AMBER,
                    ) {
                        cmd = Some(NavCommand::OpenAp(ApSubTab::VendorCredits));
                    }
                });
            });

            ui.add_space(10.0);

            // Lane 2: Customers & Receivables (A/R) Workflow
            card_frame(theme).show(ui, |ui| {
                ui.horizontal(|ui| {
                    badge(ui, "CUSTOMERS & RECEIVABLES (A/R)", EMERALD);
                    ui.label(
                        RichText::new(
                            "Estimates  ──▶  Sales Orders  ──▶  Create Invoices  ──▶  Receive Payments  ──▶  Record Deposits",
                        )
                        .size(12.0)
                        .color(Color32::GRAY),
                    );
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if workflow_node(
                        ui,
                        theme,
                        "👥 Customer Center (Ctrl+J)",
                        "Customers, jobs & open balances",
                        EMERALD,
                    ) {
                        cmd = Some(NavCommand::OpenAr(ArSubTab::Center));
                    }
                    ui.label(RichText::new("──▶").strong().color(EMERALD));
                    if workflow_node(
                        ui,
                        theme,
                        "📝 Estimates",
                        "Quotes & progress invoicing",
                        EMERALD,
                    ) {
                        cmd = Some(NavCommand::OpenAr(ArSubTab::Estimates));
                    }
                    ui.label(RichText::new("──▶").strong().color(EMERALD));
                    if workflow_node(
                        ui,
                        theme,
                        "📦 Sales Orders",
                        "Backorders & fulfillment to invoice",
                        EMERALD,
                    ) {
                        cmd = Some(NavCommand::OpenAr(ArSubTab::SalesOrders));
                    }
                    ui.label(RichText::new("──▶").strong().color(EMERALD));
                    if workflow_node(
                        ui,
                        theme,
                        "🧾 Create Invoices (Ctrl+I)",
                        "Bill customers on net terms",
                        EMERALD,
                    ) {
                        cmd = Some(NavCommand::OpenAr(ArSubTab::Invoices));
                    }
                    ui.label(RichText::new("──▶").strong().color(EMERALD));
                    if workflow_node(
                        ui,
                        theme,
                        "💵 Receive Payments",
                        "Collect & allocate toUndeposited Funds",
                        EMERALD,
                    ) {
                        cmd = Some(NavCommand::OpenAr(ArSubTab::ReceivePayments));
                    }
                    ui.label(RichText::new("──▶").strong().color(EMERALD));
                    if workflow_node(
                        ui,
                        theme,
                        "🏦 Record Deposits",
                        "Batch Undeposited Funds into Bank",
                        EMERALD,
                    ) {
                        cmd = Some(NavCommand::OpenAr(ArSubTab::Deposits));
                    }
                    if workflow_node(
                        ui,
                        theme,
                        "🛍 Sales Receipts & Credits",
                        "POS receipts, credit memos & statements",
                        EMERALD,
                    ) {
                        cmd = Some(NavCommand::OpenAr(ArSubTab::SalesReceipts));
                    }
                });
            });

            ui.add_space(10.0);

            // Lane 3: Employees, Company Operations & Banking
            ui.columns(2, |cols| {
                card_frame(theme).show(&mut cols[0], |ui| {
                    badge(ui, "COMPANY, INVENTORY & PAYROLL", PURPLE);
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if workflow_node(
                            ui,
                            theme,
                            "🌳 Chart of Accounts (Ctrl+A)",
                            "GL accounts & balances",
                            PURPLE,
                        ) {
                            cmd = Some(NavCommand::OpenSection(NavSection::ChartOfAccounts));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "📦 Items & Services",
                            "Catalog, SKUs & Price Levels",
                            PURPLE,
                        ) {
                            cmd = Some(NavCommand::OpenSection(NavSection::ItemsList));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "🏭 Inventory & BOM Assemblies",
                            "Stock valuation, adjustments & builds",
                            PURPLE,
                        ) {
                            cmd = Some(NavCommand::OpenOps(OpsSubTab::InventoryAndBom));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "👷 Employees & Payroll",
                            "Run paychecks & pay tax liabilities",
                            PURPLE,
                        ) {
                            cmd = Some(NavCommand::OpenOps(OpsSubTab::Payroll));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "⏱ Time Tracking",
                            "Log billable hours & invoice time",
                            PURPLE,
                        ) {
                            cmd = Some(NavCommand::OpenOps(OpsSubTab::TimeTracking));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "🏛 Sales Tax & Year-End Close",
                            "Tax liability, budgets & period lock",
                            PURPLE,
                        ) {
                            cmd = Some(NavCommand::OpenOps(OpsSubTab::SalesTax));
                        }
                    });
                });

                card_frame(theme).show(&mut cols[1], |ui| {
                    badge(ui, "BANKING, JOURNAL & REPORTS", SKY);
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if workflow_node(
                            ui,
                            theme,
                            "🏦 Reconcile Bank Account",
                            "Split-pane statement reconciliation",
                            SKY,
                        ) {
                            cmd = Some(NavCommand::OpenBanking(BankingSubTab::Reconcile));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "⚡ Bank Feeds & Auto-Rules",
                            "Import bank transactions & match",
                            SKY,
                        ) {
                            cmd = Some(NavCommand::OpenBanking(BankingSubTab::BankFeeds));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "⇄ Transfer Funds",
                            "Move cash between bank accounts",
                            SKY,
                        ) {
                            cmd = Some(NavCommand::OpenBanking(BankingSubTab::Transfers));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "📖 Account Register (Ctrl+R)",
                            "Chronological checkbook register",
                            SKY,
                        ) {
                            cmd = Some(NavCommand::OpenSection(NavSection::AccountRegister));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "⚖ General Journal (Ctrl+G)",
                            "Double-entry debits & credits",
                            SKY,
                        ) {
                            cmd = Some(NavCommand::OpenSection(NavSection::JournalEntries));
                        }
                        if workflow_node(
                            ui,
                            theme,
                            "📊 Financial Reports (DuckDB)",
                            "P&L, Balance Sheet, Cash Flow, Aging",
                            SKY,
                        ) {
                            cmd = Some(NavCommand::OpenSection(NavSection::Reports));
                        }
                    });
                });
            });
        });

    cmd
}

fn workflow_node(
    ui: &mut Ui,
    theme: ThemeMode,
    title: &str,
    subtitle: &str,
    accent: Color32,
) -> bool {
    let mut clicked = false;
    sub_card_frame(theme).show(ui, |ui| {
        ui.set_min_width(175.0);
        ui.set_max_width(210.0);
        if ui
            .add(
                egui::Button::new(RichText::new(title).size(12.5).strong().color(accent))
                    .frame(false),
            )
            .clicked()
        {
            clicked = true;
        }
        ui.label(RichText::new(subtitle).size(10.5).color(Color32::GRAY));
    });
    clicked
}

