use crate::navigation::NavCommand;
use crate::theme::{
    badge, card_frame, format_cents, parse_dollars_to_cents, sub_card_frame, ThemeMode, AMBER,
    EMERALD, EMERALD_LIGHT, PURPLE, ROSE, SKY,
};
use egui::{Color32, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use ledger_core::{
    AccountSubtype, AccountType, AccountWithBalance, CatalogItem, NewAccountInput,
    NewCatalogItemInput, PriceLevel, UpdateAccountInput, UpsertPriceLevelInput,
};
use ledger_storage::LedgerStorage;

pub struct ChartOfAccountsState {
    pub search: String,
    pub type_filter: String,
    pub show_inactive: bool,
    pub show_form: bool,
    pub editing_id: Option<String>,
    pub form_code: String,
    pub form_name: String,
    pub form_subtype: AccountSubtype,
    pub form_parent_id: String,
    pub form_desc: String,
    pub form_opening_dollars: String,
    pub form_opening_date: String,
    pub form_is_active: bool,
    pub status_msg: Option<(String, bool)>,
}

impl Default for ChartOfAccountsState {
    fn default() -> Self {
        Self {
            search: String::new(),
            type_filter: "ALL".to_string(),
            show_inactive: true,
            show_form: false,
            editing_id: None,
            form_code: String::new(),
            form_name: String::new(),
            form_subtype: AccountSubtype::Bank,
            form_parent_id: String::new(),
            form_desc: String::new(),
            form_opening_dollars: "0.00".to_string(),
            form_opening_date: "2026-01-01".to_string(),
            form_is_active: true,
            status_msg: None,
        }
    }
}

pub const ALL_SUBTYPES: &[AccountSubtype] = &[
    AccountSubtype::Bank,
    AccountSubtype::AccountsReceivable,
    AccountSubtype::OtherCurrentAsset,
    AccountSubtype::Inventory,
    AccountSubtype::FixedAsset,
    AccountSubtype::OtherAsset,
    AccountSubtype::AccountsPayable,
    AccountSubtype::CreditCard,
    AccountSubtype::OtherCurrentLiability,
    AccountSubtype::LongTermLiability,
    AccountSubtype::OwnersEquity,
    AccountSubtype::RetainedEarnings,
    AccountSubtype::OpeningBalanceEquity,
    AccountSubtype::Income,
    AccountSubtype::OtherIncome,
    AccountSubtype::CostOfGoodsSold,
    AccountSubtype::Expense,
    AccountSubtype::OtherExpense,
];

pub fn render_chart_of_accounts_view(
    ui: &mut Ui,
    theme: ThemeMode,
    state: &mut ChartOfAccountsState,
    storage: &mut LedgerStorage,
    accounts: &[AccountWithBalance],
    needs_refresh: &mut bool,
) -> Option<NavCommand> {
    let mut cmd = None;

    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("🔍 Search:").size(12.0));
            ui.text_edit_singleline(&mut state.search);

            ui.separator();
            for t in ["ALL", "ASSET", "LIABILITY", "EQUITY", "REVENUE", "EXPENSE"] {
                if ui
                    .selectable_label(state.type_filter == t, t)
                    .clicked()
                {
                    state.type_filter = t.to_string();
                }
            }

            ui.separator();
            ui.checkbox(&mut state.show_inactive, "Include Inactive");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(
                        RichText::new(if state.show_form {
                            "✕ Close Account Form"
                        } else {
                            "+ New Account"
                        })
                        .strong()
                        .color(EMERALD_LIGHT),
                    )
                    .clicked()
                {
                    state.show_form = !state.show_form;
                    state.editing_id = None;
                    state.form_code.clear();
                    state.form_name.clear();
                    state.form_desc.clear();
                    state.form_opening_dollars = "0.00".to_string();
                }
            });
        });
    });

    if let Some((msg, is_err)) = &state.status_msg {
        ui.add_space(6.0);
        ui.colored_label(if *is_err { ROSE } else { EMERALD_LIGHT }, msg);
    }

    if state.show_form {
        ui.add_space(8.0);
        card_frame(theme).show(ui, |ui| {
            ui.label(
                RichText::new(if state.editing_id.is_some() {
                    "Edit General Ledger Account"
                } else {
                    "Create General Ledger Account"
                })
                .size(14.5)
                .strong(),
            );
            ui.add_space(6.0);

            egui::Grid::new("coa_form_grid")
                .num_columns(4)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Account Code *:");
                    ui.text_edit_singleline(&mut state.form_code);
                    ui.label("Account Name *:");
                    ui.text_edit_singleline(&mut state.form_name);
                    ui.end_row();

                    ui.label("Account Subtype:");
                    egui::ComboBox::from_id_salt("coa_subtype_combo")
                        .selected_text(format!(
                            "{} ({})",
                            state.form_subtype.as_str(),
                            state.form_subtype.account_type().as_str()
                        ))
                        .show_ui(ui, |ui| {
                            for st in ALL_SUBTYPES {
                                ui.selectable_value(
                                    &mut state.form_subtype,
                                    *st,
                                    format!("{} ({})", st.as_str(), st.account_type().as_str()),
                                );
                            }
                        });

                    ui.label("Description:");
                    ui.text_edit_singleline(&mut state.form_desc);
                    ui.end_row();

                    if state.editing_id.is_none() {
                        ui.label("Opening Balance ($):");
                        ui.text_edit_singleline(&mut state.form_opening_dollars);
                        ui.label("Opening Date:");
                        ui.text_edit_singleline(&mut state.form_opening_date);
                        ui.end_row();
                    } else {
                        ui.label("Status:");
                        ui.checkbox(&mut state.form_is_active, "Active Account");
                        ui.label("");
                        ui.label("");
                        ui.end_row();
                    }
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .button(RichText::new("💾 Save Account").strong().color(EMERALD_LIGHT))
                    .clicked()
                {
                    let res = if let Some(edit_id) = &state.editing_id {
                        storage.update_account(UpdateAccountInput {
                            id: edit_id.clone(),
                            code: state.form_code.trim().to_string(),
                            name: state.form_name.trim().to_string(),
                            account_subtype: state.form_subtype,
                            parent_id: if state.form_parent_id.is_empty() {
                                None
                            } else {
                                Some(state.form_parent_id.clone())
                            },
                            description: state.form_desc.trim().to_string(),
                            is_active: state.form_is_active,
                        })
                    } else {
                        let opening_cents =
                            parse_dollars_to_cents(&state.form_opening_dollars).unwrap_or(0);
                        storage.create_account(NewAccountInput {
                            code: state.form_code.trim().to_string(),
                            name: state.form_name.trim().to_string(),
                            account_subtype: state.form_subtype,
                            parent_id: if state.form_parent_id.is_empty() {
                                None
                            } else {
                                Some(state.form_parent_id.clone())
                            },
                            description: state.form_desc.trim().to_string(),
                            opening_balance_cents: opening_cents,
                            opening_balance_date: Some(state.form_opening_date.trim().to_string()),
                        })
                    };

                    match res {
                        Ok(saved) => {
                            state.status_msg = Some((
                                format!(
                                    "Saved account {} · {}",
                                    saved.account.code, saved.account.name
                                ),
                                false,
                            ));
                            state.show_form = false;
                            *needs_refresh = true;
                        }
                        Err(e) => {
                            state.status_msg = Some((e.to_string(), true));
                        }
                    }
                }
                if ui.button("Cancel").clicked() {
                    state.show_form = false;
                }
            });
        });
    }

    ui.add_space(8.0);

    let q = state.search.trim().to_lowercase();
    let filtered: Vec<&AccountWithBalance> = accounts
        .iter()
        .filter(|a| {
            if !state.show_inactive && !a.account.is_active {
                return false;
            }
            if state.type_filter != "ALL" && a.account.account_type.as_str() != state.type_filter {
                return false;
            }
            if !q.is_empty() {
                return a.account.code.to_lowercase().contains(&q)
                    || a.account.name.to_lowercase().contains(&q)
                    || a.account.description.to_lowercase().contains(&q)
                    || a.account.account_subtype.as_str().to_lowercase().contains(&q);
            }
            true
        })
        .collect();

    card_frame(theme).show(ui, |ui| {
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(75.0))
            .column(Column::remainder().at_least(180.0))
            .column(Column::initial(95.0))
            .column(Column::initial(155.0))
            .column(Column::initial(65.0))
            .column(Column::initial(125.0))
            .column(Column::initial(145.0))
            .header(24.0, |mut header| {
                header.col(|ui| {
                    ui.strong("Code");
                });
                header.col(|ui| {
                    ui.strong("Account Name");
                });
                header.col(|ui| {
                    ui.strong("Type");
                });
                header.col(|ui| {
                    ui.strong("Subtype");
                });
                header.col(|ui| {
                    ui.strong("Normal");
                });
                header.col(|ui| {
                    ui.strong("Balance");
                });
                header.col(|ui| {
                    ui.strong("Actions");
                });
            })
            .body(|mut body| {
                for row in filtered {
                    body.row(26.0, |mut tr| {
                        tr.col(|ui| {
                            ui.monospace(&row.account.code);
                        });
                        tr.col(|ui| {
                            ui.label(RichText::new(&row.account.name).strong());
                            if !row.account.is_active {
                                badge(ui, "INACTIVE", ROSE);
                            }
                        });
                        tr.col(|ui| {
                            let color = match row.account.account_type {
                                AccountType::Asset => EMERALD,
                                AccountType::Liability => AMBER,
                                AccountType::Equity => PURPLE,
                                AccountType::Revenue => SKY,
                                AccountType::Expense => ROSE,
                            };
                            badge(ui, row.account.account_type.as_str(), color);
                        });
                        tr.col(|ui| {
                            ui.label(
                                RichText::new(row.account.account_subtype.as_str()).size(11.0),
                            );
                        });
                        tr.col(|ui| {
                            ui.monospace(row.account.normal_balance.as_str());
                        });
                        tr.col(|ui| {
                            ui.label(
                                RichText::new(format_cents(row.balance_cents))
                                    .monospace()
                                    .strong()
                                    .color(EMERALD_LIGHT),
                            );
                        });
                        tr.col(|ui| {
                            if ui.small_button("📖 Register").clicked() {
                                cmd = Some(NavCommand::OpenRegisterForAccount(
                                    row.account.id.clone(),
                                ));
                            }
                            if ui.small_button("✎ Edit").clicked() {
                                state.editing_id = Some(row.account.id.clone());
                                state.form_code = row.account.code.clone();
                                state.form_name = row.account.name.clone();
                                state.form_subtype = row.account.account_subtype;
                                state.form_parent_id =
                                    row.account.parent_id.clone().unwrap_or_default();
                                state.form_desc = row.account.description.clone();
                                state.form_is_active = row.account.is_active;
                                state.show_form = true;
                            }
                        });
                    });
                }
            });
    });

    cmd
}

pub struct ItemsCenterState {
    pub items: Vec<CatalogItem>,
    pub price_levels: Vec<PriceLevel>,
    pub loaded: bool,
    pub search: String,
    pub type_filter: String,
    pub show_new_item: bool,
    pub new_name: String,
    pub new_type: String,
    pub new_desc: String,
    pub new_sales_price: String,
    pub new_purchase_cost: String,
    pub new_qty_on_hand: String,
    pub new_reorder_pt: String,
    pub new_is_taxable: bool,
    pub new_pl_name: String,
    pub new_pl_pct: String,
    pub status_msg: Option<(String, bool)>,
}

impl Default for ItemsCenterState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            price_levels: Vec::new(),
            loaded: false,
            search: String::new(),
            type_filter: "ALL".to_string(),
            show_new_item: false,
            new_name: String::new(),
            new_type: "SERVICE".to_string(),
            new_desc: String::new(),
            new_sales_price: "150.00".to_string(),
            new_purchase_cost: "0.00".to_string(),
            new_qty_on_hand: "0".to_string(),
            new_reorder_pt: "5".to_string(),
            new_is_taxable: false,
            new_pl_name: String::new(),
            new_pl_pct: "-10.0".to_string(),
            status_msg: None,
        }
    }
}

impl ItemsCenterState {
    pub fn reload(&mut self, storage: &mut LedgerStorage) {
        self.items = storage.list_items().unwrap_or_default();
        self.price_levels = storage.list_price_levels().unwrap_or_default();
        self.loaded = true;
    }
}

pub fn render_items_center_view(
    ui: &mut Ui,
    theme: ThemeMode,
    state: &mut ItemsCenterState,
    storage: &mut LedgerStorage,
    accounts: &[AccountWithBalance],
    needs_refresh: &mut bool,
) {
    if !state.loaded {
        state.reload(storage);
    }

    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("🔍 Search Items:");
            ui.text_edit_singleline(&mut state.search);
            ui.separator();
            for t in [
                "ALL",
                "SERVICE",
                "NON_INVENTORY",
                "INVENTORY",
                "INVENTORY_ASSEMBLY",
            ] {
                if ui.selectable_label(state.type_filter == t, t).clicked() {
                    state.type_filter = t.to_string();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(
                        RichText::new(if state.show_new_item {
                            "✕ Close Item Form"
                        } else {
                            "+ New Catalog Item"
                        })
                        .strong()
                        .color(EMERALD_LIGHT),
                    )
                    .clicked()
                {
                    state.show_new_item = !state.show_new_item;
                }
            });
        });
    });

    if let Some((msg, is_err)) = &state.status_msg {
        ui.add_space(6.0);
        ui.colored_label(if *is_err { ROSE } else { EMERALD_LIGHT }, msg);
    }

    if state.show_new_item {
        ui.add_space(8.0);
        card_frame(theme).show(ui, |ui| {
            ui.label(RichText::new("Create Catalog Item or Service").size(14.5).strong());
            ui.add_space(6.0);
            egui::Grid::new("new_item_grid")
                .num_columns(4)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Item Name / SKU *:");
                    ui.text_edit_singleline(&mut state.new_name);
                    ui.label("Item Type:");
                    egui::ComboBox::from_id_salt("item_type_combo")
                        .selected_text(&state.new_type)
                        .show_ui(ui, |ui| {
                            for t in [
                                "SERVICE",
                                "NON_INVENTORY",
                                "INVENTORY",
                                "INVENTORY_ASSEMBLY",
                            ] {
                                ui.selectable_value(&mut state.new_type, t.to_string(), t);
                            }
                        });
                    ui.end_row();

                    ui.label("Sales Price ($):");
                    ui.text_edit_singleline(&mut state.new_sales_price);
                    ui.label("Purchase Cost ($):");
                    ui.text_edit_singleline(&mut state.new_purchase_cost);
                    ui.end_row();

                    ui.label("Description:");
                    ui.text_edit_singleline(&mut state.new_desc);
                    ui.label("Taxable:");
                    ui.checkbox(&mut state.new_is_taxable, "Subject to Sales Tax");
                    ui.end_row();
                });

            ui.add_space(8.0);
            if ui
                .button(RichText::new("💾 Create Item").strong().color(EMERALD_LIGHT))
                .clicked()
            {
                let default_income = accounts
                    .iter()
                    .find(|a| a.account.account_type == AccountType::Revenue)
                    .map(|a| a.account.id.clone());
                let default_expense = accounts
                    .iter()
                    .find(|a| a.account.account_type == AccountType::Expense)
                    .map(|a| a.account.id.clone());
                let default_asset = accounts
                    .iter()
                    .find(|a| a.account.account_subtype == AccountSubtype::Inventory)
                    .map(|a| a.account.id.clone());

                match storage.create_catalog_item(NewCatalogItemInput {
                    id: None,
                    name: state.new_name.trim().to_string(),
                    item_type: state.new_type.clone(),
                    description: state.new_desc.trim().to_string(),
                    sales_price_cents: parse_dollars_to_cents(&state.new_sales_price).unwrap_or(0),
                    purchase_cost_cents: parse_dollars_to_cents(&state.new_purchase_cost)
                        .unwrap_or(0),
                    income_account_id: default_income,
                    expense_account_id: default_expense,
                    asset_account_id: default_asset,
                    quantity_on_hand: state.new_qty_on_hand.trim().parse().ok(),
                    reorder_point: state.new_reorder_pt.trim().parse().ok(),
                    is_taxable: state.new_is_taxable,
                }) {
                    Ok(item) => {
                        state.status_msg =
                            Some((format!("Created item '{}'", item.name), false));
                        state.show_new_item = false;
                        state.reload(storage);
                        *needs_refresh = true;
                    }
                    Err(e) => {
                        state.status_msg = Some((e.to_string(), true));
                    }
                }
            }
        });
    }

    ui.add_space(8.0);
    card_frame(theme).show(ui, |ui| {
        let q = state.search.trim().to_lowercase();
        let rows: Vec<&CatalogItem> = state
            .items
            .iter()
            .filter(|i| {
                if state.type_filter != "ALL" && i.item_type != state.type_filter {
                    return false;
                }
                if !q.is_empty() {
                    return i.name.to_lowercase().contains(&q)
                        || i.description.to_lowercase().contains(&q);
                }
                true
            })
            .collect();

        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .column(Column::initial(180.0))
            .column(Column::initial(140.0))
            .column(Column::remainder().at_least(180.0))
            .column(Column::initial(100.0))
            .column(Column::initial(100.0))
            .column(Column::initial(80.0))
            .column(Column::initial(80.0))
            .header(24.0, |mut h| {
                h.col(|ui| {
                    ui.strong("Item Name");
                });
                h.col(|ui| {
                    ui.strong("Type");
                });
                h.col(|ui| {
                    ui.strong("Description");
                });
                h.col(|ui| {
                    ui.strong("Sales Price");
                });
                h.col(|ui| {
                    ui.strong("Cost");
                });
                h.col(|ui| {
                    ui.strong("On Hand");
                });
                h.col(|ui| {
                    ui.strong("Taxable");
                });
            })
            .body(|mut body| {
                for item in rows {
                    body.row(24.0, |mut tr| {
                        tr.col(|ui| {
                            ui.label(RichText::new(&item.name).strong());
                        });
                        tr.col(|ui| {
                            badge(ui, &item.item_type, SKY);
                        });
                        tr.col(|ui| {
                            ui.label(&item.description);
                        });
                        tr.col(|ui| {
                            ui.monospace(format_cents(item.sales_price_cents));
                        });
                        tr.col(|ui| {
                            ui.monospace(format_cents(item.purchase_cost_cents));
                        });
                        tr.col(|ui| {
                            ui.monospace(item.quantity_on_hand.to_string());
                        });
                        tr.col(|ui| {
                            ui.label(if item.is_taxable { "Tax" } else { "Non" });
                        });
                    });
                }
            });
    });

    ui.add_space(10.0);
    card_frame(theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Price Levels (Customer Discount / Markup Tiers)").strong());
            ui.separator();
            ui.label("Name:");
            ui.text_edit_singleline(&mut state.new_pl_name);
            ui.label("Adj (%):");
            ui.add(egui::TextEdit::singleline(&mut state.new_pl_pct).desired_width(60.0));
            if ui.button("+ Add Price Level").clicked() && !state.new_pl_name.trim().is_empty() {
                let pct: f64 = state.new_pl_pct.trim().parse().unwrap_or(0.0);
                let bps = (pct * 100.0).round() as i64;
                if storage
                    .upsert_price_level(UpsertPriceLevelInput {
                        id: None,
                        name: state.new_pl_name.trim().to_string(),
                        adjustment_bps: bps,
                    })
                    .is_ok()
                {
                    state.new_pl_name.clear();
                    state.reload(storage);
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for pl in &state.price_levels {
                sub_card_frame(theme).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(&pl.name);
                        badge(
                            ui,
                            &format!("{:+.2}%", pl.adjustment_bps as f64 / 100.0),
                            if pl.adjustment_bps < 0 {
                                EMERALD
                            } else {
                                AMBER
                            },
                        );
                    });
                });
            }
        });
    });
}

