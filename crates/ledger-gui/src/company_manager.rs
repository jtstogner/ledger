use crate::theme::{
    badge, card_frame, sub_card_frame, ThemeMode, AMBER, EMERALD, EMERALD_LIGHT, ROSE, SKY,
};
use egui::{Color32, RichText, ScrollArea, Ui};
use ledger_core::{ChartTemplate, CompanyMetadata};
use ledger_storage::{InitCompanyInput, LedgerStorage};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct CompanyFileEntry {
    pub db_path: String,
    pub file_name: String,
    pub file_size_bytes: u64,
    pub last_modified: String,
    pub company: CompanyMetadata,
    pub is_active: bool,
}

pub fn sanitize_company_slug(raw: &str) -> String {
    let mut slug = String::new();
    let mut prev_underscore = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !slug.is_empty() {
            slug.push('_');
            prev_underscore = true;
        }
    }
    let trimmed = slug.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "company".to_string()
    } else {
        trimmed
    }
}

pub fn read_registry_paths(companies_dir: &Path) -> Vec<PathBuf> {
    let reg_path = companies_dir.join("registry.json");
    if let Ok(raw) = std::fs::read_to_string(&reg_path) {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) {
            return list.into_iter().map(PathBuf::from).collect();
        }
    }
    Vec::new()
}

pub fn save_registry_path(companies_dir: &Path, target: &Path) {
    let _ = std::fs::create_dir_all(companies_dir);
    let mut paths = read_registry_paths(companies_dir);
    let canonical_target = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let already = paths
        .iter()
        .any(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == canonical_target);
    if !already {
        paths.push(target.to_path_buf());
        let reg_path = companies_dir.join("registry.json");
        let serialized: Vec<String> = paths
            .into_iter()
            .map(|p| p.display().to_string())
            .collect();
        if let Ok(json) = serde_json::to_string_pretty(&serialized) {
            let _ = std::fs::write(reg_path, json);
        }
    }
}

pub fn remove_registry_path(companies_dir: &Path, target: &Path) {
    let canonical_target = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let paths: Vec<String> = read_registry_paths(companies_dir)
        .into_iter()
        .filter(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()) != canonical_target)
        .map(|p| p.display().to_string())
        .collect();
    let reg_path = companies_dir.join("registry.json");
    if let Ok(json) = serde_json::to_string_pretty(&paths) {
        let _ = std::fs::write(reg_path, json);
    }
}

pub fn discover_company_db_paths(companies_dir: &Path, active_path: &Path) -> Vec<PathBuf> {
    let _ = std::fs::create_dir_all(companies_dir);
    let mut candidates: Vec<PathBuf> = Vec::new();
    candidates.push(active_path.to_path_buf());

    if let Some(parent) = companies_dir.parent() {
        let root_default = parent.join("company.ledger.db");
        if root_default.exists() {
            candidates.push(root_default);
        }
    }

    if let Ok(entries) = std::fs::read_dir(companies_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default();
                if name.ends_with(".db") {
                    candidates.push(path);
                }
            }
        }
    }

    for reg_path in read_registry_paths(companies_dir) {
        if reg_path.exists() && reg_path.is_file() {
            candidates.push(reg_path);
        }
    }

    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for path in candidates {
        if !path.exists() {
            continue;
        }
        let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if seen.insert(key) {
            unique.push(path);
        }
    }
    unique
}

pub fn ensure_secondary_sample_company(companies_dir: &Path) {
    let _ = std::fs::create_dir_all(companies_dir);
    let sample_retail = companies_dir.join("summit_outdoor_gear.ledger.db");
    if !sample_retail.exists() {
        if let Ok(mut storage) = LedgerStorage::open(&sample_retail) {
            let _ = storage.init_company(InitCompanyInput {
                name: "Summit Outdoor Gear Inc.".to_string(),
                legal_name: "Summit Outdoor Gear Inc.".to_string(),
                currency_code: "USD".to_string(),
                fiscal_year_start_month: 1,
                template: ChartTemplate::RetailBusiness,
                seed_sample_data: true,
            });
            let _ = storage.seed_sample_banking_data();
            let _ = storage.seed_sample_operations_data();
        }
    }
}

pub fn ensure_default_company(storage: &mut LedgerStorage) -> Result<CompanyMetadata, String> {
    if let Some(meta) = storage.get_company_metadata().map_err(|e| e.to_string())? {
        if storage
            .list_bank_feed_rules()
            .map(|r| r.is_empty())
            .unwrap_or(false)
        {
            let _ = storage.seed_sample_banking_data();
        }
        if storage
            .list_memorized_transactions()
            .map(|r| r.is_empty())
            .unwrap_or(false)
        {
            let _ = storage.seed_sample_operations_data();
        }
        let _ = storage.ensure_phase8_sample_data_seeded();
        return Ok(meta);
    }

    storage
        .init_company(InitCompanyInput {
            name: "Northstar Engineering LLC".to_string(),
            legal_name: "Northstar Engineering LLC".to_string(),
            currency_code: "USD".to_string(),
            fiscal_year_start_month: 1,
            template: ChartTemplate::ServiceBusiness,
            seed_sample_data: true,
        })
        .map_err(|e| e.to_string())
}

pub fn list_company_files(
    companies_dir: &Path,
    active_path: &Path,
    active_storage: &mut LedgerStorage,
) -> Vec<CompanyFileEntry> {
    let active_canon =
        std::fs::canonicalize(active_path).unwrap_or_else(|_| active_path.to_path_buf());
    let paths = discover_company_db_paths(companies_dir, active_path);
    let mut results = Vec::new();

    for path in paths {
        let path_canon = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        let is_active = path_canon == active_canon;

        let metadata_opt = if is_active {
            ensure_default_company(active_storage).ok()
        } else {
            LedgerStorage::open(&path)
                .ok()
                .and_then(|s| s.get_company_metadata().ok().flatten())
        };

        if let Some(company) = metadata_opt {
            let fs_meta = std::fs::metadata(&path).ok();
            let file_size_bytes = fs_meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let last_modified = fs_meta
                .and_then(|m| m.modified().ok())
                .map(|t| {
                    let dt: chrono::DateTime<chrono::Utc> = t.into();
                    dt.format("%Y-%m-%d %H:%M UTC").to_string()
                })
                .unwrap_or_else(|| company.created_at.clone());
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("company.ledger.db")
                .to_string();

            results.push(CompanyFileEntry {
                db_path: path.display().to_string(),
                file_name,
                file_size_bytes,
                last_modified,
                company,
                is_active,
            });
        }
    }

    results.sort_by(|a, b| {
        b.is_active
            .cmp(&a.is_active)
            .then_with(|| a.company.name.to_lowercase().cmp(&b.company.name.to_lowercase()))
    });

    results
}

#[derive(Debug, Clone)]
pub struct SplashState {
    pub files: Vec<CompanyFileEntry>,
    pub new_name: String,
    pub new_legal_name: String,
    pub new_slug: String,
    pub new_currency: String,
    pub new_fy_month: u8,
    pub new_template: ChartTemplate,
    pub seed_sample: bool,
    pub custom_open_path: String,
    pub status_msg: Option<(String, bool)>,
}

impl Default for SplashState {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            new_name: String::new(),
            new_legal_name: String::new(),
            new_slug: String::new(),
            new_currency: "USD".to_string(),
            new_fy_month: 1,
            new_template: ChartTemplate::ServiceBusiness,
            seed_sample: true,
            custom_open_path: String::new(),
            status_msg: None,
        }
    }
}

pub enum SplashAction {
    ContinueActive,
    SwitchCompany(String),
    CreateCompany {
        slug: Option<String>,
        input: InitCompanyInput,
    },
    DeleteCompany(String),
    OpenQbImport,
}

pub fn render_splash_screen(
    ui: &mut Ui,
    theme: ThemeMode,
    state: &mut SplashState,
) -> Option<SplashAction> {
    let mut action = None;

    ScrollArea::vertical().show(ui, |ui| {
        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("LEDGER — NATIVE RUST DESKTOP ACCOUNTING")
                    .size(22.0)
                    .strong()
                    .color(EMERALD_LIGHT),
            );
            ui.label(
                RichText::new(
                    "Pure Rust GPU GUI (egui/eframe) • Embedded SQLite OLTP + DuckDB OLAP • QuickBooks Desktop Workflow",
                )
                .size(12.5)
                .color(Color32::GRAY),
            );
        });
        ui.add_space(16.0);

        if let Some((msg, is_err)) = &state.status_msg {
            card_frame(theme).show(ui, |ui| {
                ui.colored_label(if *is_err { ROSE } else { EMERALD_LIGHT }, msg);
            });
            ui.add_space(8.0);
        }

        ui.columns(2, |cols| {
            // Left Column: Existing Company Files
            card_frame(theme).show(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Open or Switch Company File")
                            .size(16.0)
                            .strong(),
                    );
                    badge(ui, &format!("{} files", state.files.len()), SKY);
                });
                ui.add_space(8.0);

                for file in &state.files {
                    sub_card_frame(theme).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&file.company.name).size(14.0).strong(),
                                    );
                                    if file.is_active {
                                        badge(ui, "ACTIVE", EMERALD);
                                    }
                                    badge(ui, &file.company.currency_code, AMBER);
                                });
                                ui.label(
                                    RichText::new(format!(
                                        "{} • {:.1} KB • Modified {}",
                                        file.file_name,
                                        file.file_size_bytes as f64 / 1024.0,
                                        file.last_modified
                                    ))
                                    .size(11.0)
                                    .color(Color32::GRAY),
                                );
                                ui.label(
                                    RichText::new(&file.db_path)
                                        .size(10.0)
                                        .monospace()
                                        .color(Color32::DARK_GRAY),
                                );
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if file.is_active {
                                        if ui
                                            .button(
                                                RichText::new("Open Workspace ->")
                                                    .strong()
                                                    .color(EMERALD_LIGHT),
                                            )
                                            .clicked()
                                        {
                                            action = Some(SplashAction::ContinueActive);
                                        }
                                    } else {
                                        if ui.button("Open Company").clicked() {
                                            action =
                                                Some(SplashAction::SwitchCompany(file.db_path.clone()));
                                        }
                                        if ui
                                            .button(RichText::new("Delete").color(ROSE))
                                            .clicked()
                                        {
                                            action =
                                                Some(SplashAction::DeleteCompany(file.db_path.clone()));
                                        }
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(6.0);
                }

                ui.separator();
                ui.label(RichText::new("Open Custom .ledger.db Path").size(12.5).strong());
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut state.custom_open_path);
                    if ui.button("Open Path").clicked() && !state.custom_open_path.trim().is_empty()
                    {
                        action = Some(SplashAction::SwitchCompany(
                            state.custom_open_path.trim().to_string(),
                        ));
                    }
                });

                ui.add_space(8.0);
                if ui
                    .button(
                        RichText::new("Import QuickBooks File (.QBB / .IIF / .QBW / .QBO)")
                            .color(SKY),
                    )
                    .clicked()
                {
                    action = Some(SplashAction::OpenQbImport);
                }
            });

            // Right Column: Create New Company File
            card_frame(theme).show(&mut cols[1], |ui| {
                ui.label(
                    RichText::new("Create New Company File")
                        .size(16.0)
                        .strong(),
                );
                ui.label(
                    RichText::new(
                        "Provision an isolated SQLite + DuckDB company file with a pre-built Chart of Accounts.",
                    )
                    .size(11.5)
                    .color(Color32::GRAY),
                );
                ui.add_space(10.0);

                egui::Grid::new("create_company_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Company Name *:");
                        ui.text_edit_singleline(&mut state.new_name);
                        ui.end_row();

                        ui.label("Legal Name:");
                        ui.text_edit_singleline(&mut state.new_legal_name);
                        ui.end_row();

                        ui.label("File Slug (optional):");
                        ui.text_edit_singleline(&mut state.new_slug);
                        ui.end_row();

                        ui.label("Base Currency:");
                        ui.text_edit_singleline(&mut state.new_currency);
                        ui.end_row();

                        ui.label("Fiscal Year Start Month:");
                        egui::ComboBox::from_id_salt("splash_fy_month")
                            .selected_text(format!("Month {}", state.new_fy_month))
                            .show_ui(ui, |ui| {
                                for m in 1..=12 {
                                    ui.selectable_value(
                                        &mut state.new_fy_month,
                                        m,
                                        format!("Month {}", m),
                                    );
                                }
                            });
                        ui.end_row();

                        ui.label("Industry Template:");
                        egui::ComboBox::from_id_salt("splash_template")
                            .selected_text(format!("{:?}", state.new_template))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut state.new_template,
                                    ChartTemplate::ServiceBusiness,
                                    "Service Business (Consulting / Engineering)",
                                );
                                ui.selectable_value(
                                    &mut state.new_template,
                                    ChartTemplate::RetailBusiness,
                                    "Retail & Inventory Business",
                                );
                                ui.selectable_value(
                                    &mut state.new_template,
                                    ChartTemplate::Manufacturing,
                                    "Manufacturing & Assemblies",
                                );
                                ui.selectable_value(
                                    &mut state.new_template,
                                    ChartTemplate::Blank,
                                    "Blank Chart of Accounts",
                                );
                            });
                        ui.end_row();

                        ui.label("Sample Data:");
                        ui.checkbox(
                            &mut state.seed_sample,
                            "Seed sample customers, vendors, invoices & bank feeds",
                        );
                        ui.end_row();
                    });

                ui.add_space(12.0);
                if ui
                    .button(
                        RichText::new("+ Create & Open New Company File")
                            .strong()
                            .color(EMERALD_LIGHT),
                    )
                    .clicked()
                {
                    if state.new_name.trim().is_empty() {
                        state.status_msg =
                            Some(("Company Name is required.".to_string(), true));
                    } else {
                        let slug = if state.new_slug.trim().is_empty() {
                            None
                        } else {
                            Some(state.new_slug.trim().to_string())
                        };
                        action = Some(SplashAction::CreateCompany {
                            slug,
                            input: InitCompanyInput {
                                name: state.new_name.trim().to_string(),
                                legal_name: if state.new_legal_name.trim().is_empty() {
                                    state.new_name.trim().to_string()
                                } else {
                                    state.new_legal_name.trim().to_string()
                                },
                                currency_code: state.new_currency.trim().to_string(),
                                fiscal_year_start_month: state.new_fy_month,
                                template: state.new_template,
                                seed_sample_data: state.seed_sample,
                            },
                        });
                    }
                }
            });
        });
    });

    action
}

