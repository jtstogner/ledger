use crate::theme::{
    badge, format_cents, sub_card_frame, ThemeMode, AMBER, EMERALD, EMERALD_LIGHT, PURPLE, ROSE,
    SKY,
};
use egui::{Color32, RichText, ScrollArea, Ui};
use ledger_core::{AccountSubtype, AccountWithBalance, CompanyMetadata};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Home,
    CustomersAr,
    VendorsAp,
    Banking,
    CompanyOps,
    ChartOfAccounts,
    ItemsList,
    JournalEntries,
    AccountRegister,
    Reports,
    QbImport,
}

impl NavSection {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::CustomersAr => "Customers & A/R",
            Self::VendorsAp => "Vendors & A/P",
            Self::Banking => "Banking & Reconcile",
            Self::CompanyOps => "Inventory, Tax & Ops",
            Self::ChartOfAccounts => "Chart of Accounts",
            Self::ItemsList => "Items & Services",
            Self::JournalEntries => "General Journal",
            Self::AccountRegister => "Account Register",
            Self::Reports => "Reports & Financials",
            Self::QbImport => "QB Import / Settings",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Home Page — QuickBooks Workflow Map",
            Self::CustomersAr => {
                "Customers & Receivables Center (Estimates, Sales Orders, Invoices, Payments, Deposits)"
            }
            Self::VendorsAp => {
                "Vendors & Payables Center (POs, Bills, Pay Bills, Write Checks, 1099s)"
            }
            Self::Banking => "Banking Center, Bank Feeds & Split-Pane Reconciliation",
            Self::CompanyOps => {
                "Inventory, Assemblies, Payroll, Budgets, Sales Tax, Time & Year-End Closing"
            }
            Self::ChartOfAccounts => "Chart of Accounts",
            Self::ItemsList => {
                "Items & Services List (Services, Non-Inventory, Inventory & Assemblies)"
            }
            Self::JournalEntries => "General Journal Entries (Double-Entry Ledger)",
            Self::AccountRegister => "Chronological Account Register",
            Self::Reports => "Financial Statements & Reports (SQLite OLTP + DuckDB OLAP)",
            Self::QbImport => "QuickBooks Import / Export & Company Settings",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArSubTab {
    Center,
    Estimates,
    SalesOrders,
    Invoices,
    ReceivePayments,
    SalesReceipts,
    CreditMemos,
    Deposits,
    StatementsAndCharges,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApSubTab {
    Center,
    PurchaseOrders,
    Bills,
    PayBills,
    ChecksAndCc,
    VendorCredits,
    Vendor1099,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankingSubTab {
    Reconcile,
    BankFeeds,
    Rules,
    Transfers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpsSubTab {
    InventoryAndBom,
    Memorized,
    SalesTax,
    TimeTracking,
    Payroll,
    Budgets,
    FixedAssetsAndFx,
    YearEndClose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportSubTab {
    ProfitAndLoss,
    PnlByClass,
    BalanceSheet,
    CashFlow,
    TrialBalance,
    GeneralLedger,
    ArAging,
    ApAging,
    JobProfitability,
    BudgetVsActual,
    AuditTrail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftBarTab {
    Shortcuts,
    Balances,
    Windows,
}

#[derive(Debug, Clone)]
pub enum NavCommand {
    OpenSection(NavSection),
    OpenAr(ArSubTab),
    OpenAp(ApSubTab),
    OpenBanking(BankingSubTab),
    OpenOps(OpsSubTab),
    OpenReport(ReportSubTab),
    OpenRegisterForAccount(String),
    InspectJournalEntry(String),
    CloseWindow(NavSection),
    CloseAllWindows,
    OpenGlobalFind,
    SwitchCompanySplash,
    SeedSampleData,
    ToggleTheme,
}

pub fn render_top_menubar(
    ui: &mut Ui,
    company_name: &str,
    theme: ThemeMode,
    show_top_icon_bar: &mut bool,
    show_left_sidebar: &mut bool,
) -> Option<NavCommand> {
    let mut cmd = None;

    egui::menu::bar(ui, |ui| {
        ui.label(
            RichText::new("LEDGER")
                .strong()
                .color(EMERALD_LIGHT)
                .size(13.0),
        );
        ui.separator();

        ui.menu_button("File", |ui| {
            if ui.button("New / Switch Company... (Ctrl+N)").clicked() {
                cmd = Some(NavCommand::SwitchCompanySplash);
                ui.close_menu();
            }
            if ui
                .button("QuickBooks Import / Export (.QBB, .IIF, .QBW) (Ctrl+O)")
                .clicked()
            {
                cmd = Some(NavCommand::OpenSection(NavSection::QbImport));
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Seed Sample Transactions").clicked() {
                cmd = Some(NavCommand::SeedSampleData);
                ui.close_menu();
            }
        });

        ui.menu_button("Edit", |ui| {
            if ui.button("Global Find Transactions... (Ctrl+F)").clicked() {
                cmd = Some(NavCommand::OpenGlobalFind);
                ui.close_menu();
            }
        });

        ui.menu_button("View", |ui| {
            ui.checkbox(show_top_icon_bar, "Top Icon Bar");
            ui.checkbox(show_left_sidebar, "Left Navigation Sidebar");
            ui.separator();
            if ui
                .button(match theme {
                    ThemeMode::Dark => "Switch to Light Mode",
                    ThemeMode::Light => "Switch to Dark Mode",
                })
                .clicked()
            {
                cmd = Some(NavCommand::ToggleTheme);
                ui.close_menu();
            }
        });

        ui.menu_button("Lists", |ui| {
            if ui.button("Chart of Accounts (Ctrl+A)").clicked() {
                cmd = Some(NavCommand::OpenSection(NavSection::ChartOfAccounts));
                ui.close_menu();
            }
            if ui.button("Items & Services List").clicked() {
                cmd = Some(NavCommand::OpenSection(NavSection::ItemsList));
                ui.close_menu();
            }
            if ui
                .button("Memorized Transaction List (Ctrl+T)")
                .clicked()
            {
                cmd = Some(NavCommand::OpenOps(OpsSubTab::Memorized));
                ui.close_menu();
            }
            if ui.button("Sales Tax Code List").clicked() {
                cmd = Some(NavCommand::OpenOps(OpsSubTab::SalesTax));
                ui.close_menu();
            }
            if ui.button("Fixed Asset & Currency Lists").clicked() {
                cmd = Some(NavCommand::OpenOps(OpsSubTab::FixedAssetsAndFx));
                ui.close_menu();
            }
        });

        ui.menu_button("Company", |ui| {
            if ui.button("Home Page").clicked() {
                cmd = Some(NavCommand::OpenSection(NavSection::Home));
                ui.close_menu();
            }
            if ui
                .button("Make General Journal Entries (Ctrl+G)")
                .clicked()
            {
                cmd = Some(NavCommand::OpenSection(NavSection::JournalEntries));
                ui.close_menu();
            }
            if ui.button("Set Budgets & Forecast").clicked() {
                cmd = Some(NavCommand::OpenOps(OpsSubTab::Budgets));
                ui.close_menu();
            }
            if ui.button("Year-End Close & Closing Date").clicked() {
                cmd = Some(NavCommand::OpenOps(OpsSubTab::YearEndClose));
                ui.close_menu();
            }
            if ui.button("Company Settings & QB Migration").clicked() {
                cmd = Some(NavCommand::OpenSection(NavSection::QbImport));
                ui.close_menu();
            }
        });

        ui.menu_button("Customers", |ui| {
            if ui.button("Customer Center (Ctrl+J)").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::Center));
                ui.close_menu();
            }
            if ui.button("Create Estimates").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::Estimates));
                ui.close_menu();
            }
            if ui.button("Create Sales Orders").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::SalesOrders));
                ui.close_menu();
            }
            if ui.button("Create Invoices (Ctrl+I)").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::Invoices));
                ui.close_menu();
            }
            if ui.button("Receive Payments").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::ReceivePayments));
                ui.close_menu();
            }
            if ui.button("Enter Sales Receipts").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::SalesReceipts));
                ui.close_menu();
            }
            if ui.button("Create Credit Memos / Refunds").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::CreditMemos));
                ui.close_menu();
            }
            if ui.button("Record Bank Deposits").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::Deposits));
                ui.close_menu();
            }
            if ui.button("Statements & Finance Charges").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::StatementsAndCharges));
                ui.close_menu();
            }
        });

        ui.menu_button("Vendors", |ui| {
            if ui.button("Vendor Center").clicked() {
                cmd = Some(NavCommand::OpenAp(ApSubTab::Center));
                ui.close_menu();
            }
            if ui.button("Create Purchase Orders").clicked() {
                cmd = Some(NavCommand::OpenAp(ApSubTab::PurchaseOrders));
                ui.close_menu();
            }
            if ui.button("Enter Bills").clicked() {
                cmd = Some(NavCommand::OpenAp(ApSubTab::Bills));
                ui.close_menu();
            }
            if ui.button("Pay Bills").clicked() {
                cmd = Some(NavCommand::OpenAp(ApSubTab::PayBills));
                ui.close_menu();
            }
            if ui.button("enter Vendor Credits").clicked() {
                cmd = Some(NavCommand::OpenAp(ApSubTab::VendorCredits));
                ui.close_menu();
            }
            if ui.button("Inventory & Build Assemblies").clicked() {
                cmd = Some(NavCommand::OpenOps(OpsSubTab::InventoryAndBom));
                ui.close_menu();
            }
            if ui.button("Sales Tax Liability & Pay Sales Tax").clicked() {
                cmd = Some(NavCommand::OpenOps(OpsSubTab::SalesTax));
                ui.close_menu();
            }
            if ui.button("1099 Summary Report").clicked() {
                cmd = Some(NavCommand::OpenAp(ApSubTab::Vendor1099));
                ui.close_menu();
            }
        });

        ui.menu_button("Employees", |ui| {
            if ui.button("Employee Center & Run Payroll").clicked() {
                cmd = Some(NavCommand::OpenOps(OpsSubTab::Payroll));
                ui.close_menu();
            }
            if ui.button("Enter Time / Single Activity").clicked() {
                cmd = Some(NavCommand::OpenOps(OpsSubTab::TimeTracking));
                ui.close_menu();
            }
        });

        ui.menu_button("Banking", |ui| {
            if ui.button("Write Checks / Direct Disbursements (Ctrl+W)").clicked() {
                cmd = Some(NavCommand::OpenAp(ApSubTab::ChecksAndCc));
                ui.close_menu();
            }
            if ui.button("Make Deposits").clicked() {
                cmd = Some(NavCommand::OpenAr(ArSubTab::Deposits));
                ui.close_menu();
            }
            if ui.button("Transfer Funds").clicked() {
                cmd = Some(NavCommand::OpenBanking(BankingSubTab::Transfers));
                ui.close_menu();
            }
            if ui.button("Reconcile Bank Account").clicked() {
                cmd = Some(NavCommand::OpenBanking(BankingSubTab::Reconcile));
                ui.close_menu();
            }
            if ui.button("Bank Feeds Center").clicked() {
                cmd = Some(NavCommand::OpenBanking(BankingSubTab::BankFeeds));
                ui.close_menu();
            }
            if ui.button("Use Register (Ctrl+R)").clicked() {
                cmd = Some(NavCommand::OpenSection(NavSection::AccountRegister));
                ui.close_menu();
            }
        });

        ui.menu_button("Reports", |ui| {
            if ui.button("Profit & Loss Standard").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::ProfitAndLoss));
                ui.close_menu();
            }
            if ui.button("Profit & Loss by Class").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::PnlByClass));
                ui.close_menu();
            }
            if ui.button("Balance Sheet Standard").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::BalanceSheet));
                ui.close_menu();
            }
            if ui.button("Statement of Cash Flows").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::CashFlow));
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Trial Balance").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::TrialBalance));
                ui.close_menu();
            }
            if ui.button("General Ledger").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::GeneralLedger));
                ui.close_menu();
            }
            if ui.button("A/R Aging Summary").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::ArAging));
                ui.close_menu();
            }
            if ui.button("A/P Aging Summary").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::ApAging));
                ui.close_menu();
            }
            if ui.button("Job Profitability Summary").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::JobProfitability));
                ui.close_menu();
            }
            if ui.button("Budget vs. Actual").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::BudgetVsActual));
                ui.close_menu();
            }
            if ui.button("Audit Trail").clicked() {
                cmd = Some(NavCommand::OpenReport(ReportSubTab::AuditTrail));
                ui.close_menu();
            }
        });

        ui.menu_button("Window", |ui| {
            if ui.button("Close All Open Windows").clicked() {
                cmd = Some(NavCommand::CloseAllWindows);
                ui.close_menu();
            }
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button(match theme {
                    ThemeMode::Dark => "☀ Light",
                    ThemeMode::Light => "🌙 Dark",
                })
                .clicked()
            {
                cmd = Some(NavCommand::ToggleTheme);
            }
            if ui.button("🔍 Find (Ctrl+F)").clicked() {
                cmd = Some(NavCommand::OpenGlobalFind);
            }
            if ui.button("⇄ Switch Company").clicked() {
                cmd = Some(NavCommand::SwitchCompanySplash);
            }
            badge(ui, company_name, EMERALD);
        });
    });

    cmd
}

pub fn render_top_icon_bar(ui: &mut Ui, active: NavSection) -> Option<NavCommand> {
    let mut cmd = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let shortcuts: &[(NavSection, &str)] = &[
            (NavSection::Home, "🏠 Home"),
            (NavSection::CustomersAr, "👥 Customers"),
            (NavSection::VendorsAp, "🏢 Vendors"),
            (NavSection::ItemsList, "📦 Items"),
            (NavSection::ChartOfAccounts, "🌳 Accounts"),
            (NavSection::AccountRegister, "📖 Register"),
            (NavSection::Banking, "🏦 Reconcile & Feeds"),
            (NavSection::JournalEntries, "⚖ Journal"),
            (NavSection::CompanyOps, "⚙ Ops / Payroll / Tax"),
            (NavSection::Reports, "📊 Reports"),
            (NavSection::QbImport, "⬆ QB Import"),
        ];
        for (sec, label) in shortcuts {
            let is_active = *sec == active;
            let btn = egui::Button::new(
                RichText::new(*label).size(11.5).color(if is_active {
                    Color32::from_rgb(2, 6, 23)
                } else {
                    Color32::from_rgb(226, 232, 240)
                }),
            )
            .fill(if is_active {
                EMERALD
            } else {
                Color32::from_rgb(30, 41, 59)
            });
            if ui.add(btn).clicked() {
                cmd = Some(NavCommand::OpenSection(*sec));
            }
        }
    });
    cmd
}

pub fn render_left_sidebar(
    ui: &mut Ui,
    theme: ThemeMode,
    left_tab: &mut LeftBarTab,
    balance_search: &mut String,
    active_nav: NavSection,
    open_windows: &[NavSection],
    company: Option<&CompanyMetadata>,
    accounts: &[AccountWithBalance],
) -> Option<NavCommand> {
    let mut cmd = None;

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.selectable_value(left_tab, LeftBarTab::Shortcuts, "Shortcuts");
        ui.selectable_value(left_tab, LeftBarTab::Balances, "Balances");
        ui.selectable_value(
            left_tab,
            LeftBarTab::Windows,
            format!("Windows ({})", open_windows.len()),
        );
    });
    ui.separator();

    if let Some(comp) = company {
        sub_card_frame(theme).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&comp.name).size(12.0).strong());
                badge(ui, &comp.currency_code, SKY);
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Period:").size(10.5).color(Color32::GRAY));
                if let Some(cd) = &comp.closing_date {
                    badge(ui, &format!("Locked ≤ {}", cd), AMBER);
                } else {
                    badge(ui, "Open Period", EMERALD);
                }
            });
        });
        ui.add_space(6.0);
    }

    let balance_accounts: Vec<&AccountWithBalance> = accounts
        .iter()
        .filter(|a| {
            a.account.is_active
                && matches!(
                    a.account.account_subtype,
                    AccountSubtype::Bank
                        | AccountSubtype::AccountsReceivable
                        | AccountSubtype::AccountsPayable
                        | AccountSubtype::CreditCard
                        | AccountSubtype::OtherCurrentAsset
                        | AccountSubtype::OtherCurrentLiability
                        | AccountSubtype::Inventory
                )
        })
        .collect();

    ScrollArea::vertical()
        .id_salt("left_sidebar_scroll")
        .show(ui, |ui| match *left_tab {
            LeftBarTab::Shortcuts => {
                let items: &[(NavSection, &str, &str)] = &[
                    (NavSection::Home, "Home Workflow Map", ""),
                    (NavSection::CustomersAr, "Customer Center", "Ctrl+J"),
                    (NavSection::VendorsAp, "Vendor Center", "A/P"),
                    (NavSection::Banking, "Banking & Reconcile", "Feeds"),
                    (NavSection::CompanyOps, "Inventory, Tax & Payroll", "Ctrl+T"),
                    (NavSection::ChartOfAccounts, "Chart of Accounts", "Ctrl+A"),
                    (NavSection::ItemsList, "Items & Services", ""),
                    (NavSection::AccountRegister, "Account Register", "Ctrl+R"),
                    (NavSection::JournalEntries, "General Journal", "Ctrl+G"),
                    (NavSection::Reports, "Report Center", "OLAP"),
                    (NavSection::QbImport, "QB Import / Settings", "Ctrl+O"),
                ];

                for (sec, label, hint) in items {
                    let selected = *sec == active_nav;
                    let text = if hint.is_empty() {
                        label.to_string()
                    } else {
                        format!("{}  [{}]", label, hint)
                    };
                    if ui
                        .add_sized(
                            [ui.available_width(), 26.0],
                            egui::Button::selectable(selected, text),
                        )
                        .clicked()
                    {
                        cmd = Some(NavCommand::OpenSection(*sec));
                    }
                }

                ui.add_space(10.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("KEY BALANCES")
                            .size(10.5)
                            .strong()
                            .color(Color32::GRAY),
                    );
                    if ui.small_button("View All").clicked() {
                        *left_tab = LeftBarTab::Balances;
                    }
                });
                ui.add_space(4.0);

                for acc in balance_accounts.iter().take(6) {
                    sub_card_frame(theme).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .link(RichText::new(&acc.account.name).size(11.0))
                                .on_hover_text("Click to open Account Register")
                                .clicked()
                            {
                                cmd = Some(NavCommand::OpenRegisterForAccount(
                                    acc.account.id.clone(),
                                ));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format_cents(acc.balance_cents))
                                            .monospace()
                                            .size(11.0)
                                            .color(EMERALD_LIGHT),
                                    );
                                },
                            );
                        });
                    });
                    ui.add_space(3.0);
                }
            }
            LeftBarTab::Balances => {
                ui.horizontal(|ui| {
                    ui.label("🔍");
                    ui.text_edit_singleline(balance_search);
                    if !balance_search.is_empty() && ui.small_button("✕").clicked() {
                        balance_search.clear();
                    }
                });
                ui.add_space(6.0);
                let q = balance_search.trim().to_lowercase();
                for acc in balance_accounts {
                    if !q.is_empty()
                        && !acc.account.name.to_lowercase().contains(&q)
                        && !acc.account.code.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    sub_card_frame(theme).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .link(
                                    RichText::new(format!(
                                        "{} · {}",
                                        acc.account.code, acc.account.name
                                    ))
                                    .size(11.5),
                                )
                                .clicked()
                            {
                                cmd = Some(NavCommand::OpenRegisterForAccount(
                                    acc.account.id.clone(),
                                ));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format_cents(acc.balance_cents))
                                            .monospace()
                                            .size(11.5)
                                            .strong()
                                            .color(EMERALD_LIGHT),
                                    );
                                },
                            );
                        });
                        ui.label(
                            RichText::new(acc.account.account_subtype.as_str())
                                .size(10.0)
                                .color(Color32::GRAY),
                        );
                    });
                    ui.add_space(4.0);
                }
            }
            LeftBarTab::Windows => {
                for win in open_windows {
                    let is_active = *win == active_nav;
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(is_active, win.short_label())
                            .clicked()
                        {
                            cmd = Some(NavCommand::OpenSection(*win));
                        }
                        if *win != NavSection::Home {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button(RichText::new("✕").color(ROSE))
                                        .clicked()
                                    {
                                        cmd = Some(NavCommand::CloseWindow(*win));
                                    }
                                },
                            );
                        }
                    });
                }
            }
        });

    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        ui.add_space(4.0);
        sub_card_frame(theme).show(ui, |ui| {
            ui.horizontal(|ui| {
                badge(ui, "SQLite WAL", SKY);
                badge(ui, "DuckDB OLAP", AMBER);
                badge(ui, "Native GPU", PURPLE);
            });
        });
    });

    cmd
}

