use crate::db::{self, Database};
use crate::models::{AppLocalConfig, ExportConfig, LayoutTemplate, PaperConfig, SystemSettings, VolumeConfig};
use crate::ui::layout_editor::{show_layout_editor, LayoutEditorAction};
use crate::ui::matrix_widget::BulkAssignState;
use crate::ui::settings_global::{show_global_settings, GlobalSettingsAction};
use crate::ui::settings_paper::{show_paper_settings, PaperSettingsAction, PaperSettingsState};
use crate::ui::theme;
use eframe::egui::{self, RichText};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsScope {
    Global,
    Paper,
    Layout,
}

pub struct SettingsViewState {
    pub scope: SettingsScope,
    pub selected_paper_id: Option<String>,
    pub selected_layout_id: Option<String>,
    pub paper_state: PaperSettingsState,
    pub bulk_assign: BulkAssignState,
    pub new_tag: String,
    pub new_value: String,
}

impl Default for SettingsViewState {
    fn default() -> Self {
        Self {
            scope: SettingsScope::Global,
            selected_paper_id: None,
            selected_layout_id: None,
            paper_state: PaperSettingsState::default(),
            bulk_assign: BulkAssignState::default(),
            new_tag: String::new(),
            new_value: String::new(),
        }
    }
}

pub fn show_settings_view(
    ui: &mut egui::Ui,
    state: &mut SettingsViewState,
    papers: &mut Vec<PaperConfig>,
    layouts: &mut Vec<LayoutTemplate>,
    sys: &mut SystemSettings,
    local: &mut AppLocalConfig,
    config_path: &Path,
    db: &mut Option<Database>,
    status_message: &mut String,
) -> bool {
    let mut check_updates_clicked = false;
    // Ensure a valid selected paper if any exist
    if state.selected_paper_id.is_none() && !papers.is_empty() {
        state.selected_paper_id = Some(papers[0].id.clone());
    }

    egui::SidePanel::left("settings_sidebar")
        .resizable(true)
        .default_width(250.0)
        .min_width(210.0)
        .frame(theme::subtle_panel_frame())
        .show_inside(ui, |ui| {
            ui.label(
                RichText::new("SETTINGS SCOPE")
                    .color(theme::TEXT_MUTED)
                    .size(11.0)
                    .strong(),
            );
            ui.add_space(4.0);

            let global_sel = state.scope == SettingsScope::Global;
            if ui
                .selectable_label(
                    global_sel,
                    RichText::new("Global System Settings").strong(),
                )
                .clicked()
            {
                state.scope = SettingsScope::Global;
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("PUBLICATIONS")
                        .color(theme::TEXT_MUTED)
                        .size(11.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("+ New").clicked() {
                        let new_id = Uuid::new_v4().to_string();
                        let new_paper = PaperConfig {
                            id: new_id.clone(),
                            name: "New Paper".to_string(),
                            prefix: "np".to_string(),
                            edition: "Daily".to_string(),
                            initials: "NP".to_string(),
                            logo_color: "#0E9BFF".to_string(),
                            logo_text_color: "#FFFFFF".to_string(),
                            logo_path: String::new(),
                            templates_root: String::new(),
                            output_folder: String::new(),
                            final_pages_folder: None,
                            final_pdf_folder: None,
                            transition_folder: None,
                            indd_backup_folder: None,
                            ftp_path: None,
                            ad_ftp_path: None,
                            paper_ai_rules: None,
                            custom_final_paths: None,
                            volume_config: VolumeConfig {
                                base_date: chrono::Local::now().format("%Y-%m-%d").to_string(),
                                base_volume: 1,
                                base_issue: 1,
                            },
                            skip_dates: Vec::new(),
                            sections: vec!["News".to_string()],
                            variant_map: {
                                let mut m = HashMap::new();
                                m.insert(
                                    "News".to_string(),
                                    vec!["Page 1".into(), "Odd".into(), "Even".into()],
                                );
                                m
                            },
                            template_map: HashMap::new(),
                            export_config: ExportConfig::default(),
                            liberty_config: crate::liberty::config::LibertyPaperConfig::default(),
                        };
                        if let Some(d) = db.as_ref() {
                            let _ = db::papers_repo::upsert_paper(&d.conn, &new_paper);
                        }
                        papers.push(new_paper);
                        state.selected_paper_id = Some(new_id);
                        state.scope = SettingsScope::Paper;
                        *status_message = "Created new paper.".to_string();
                    }
                });
            });
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .id_source("settings_papers_list")
                .max_height(240.0)
                .show(ui, |ui| {
                    for p in papers.iter() {
                        let is_sel = state.scope == SettingsScope::Paper
                            && state.selected_paper_id.as_deref() == Some(p.id.as_str());
                        let label = format!("{} ({})", p.name, p.prefix.to_uppercase());
                        if ui.selectable_label(is_sel, label).clicked() {
                            state.selected_paper_id = Some(p.id.clone());
                            state.scope = SettingsScope::Paper;
                            state.selected_layout_id = None;
                            state.paper_state.selected_section =
                                p.sections.first().cloned().unwrap_or_default();
                            state.paper_state.check_results.clear();
                            if let Some(d) = db.as_ref() {
                                *layouts =
                                    db::layouts_repo::list_layouts_for_paper(&d.conn, &p.id)
                                        .unwrap_or_default();
                            }
                        }
                    }
                });

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("STANDARD LAYOUTS")
                        .color(theme::TEXT_MUTED)
                        .size(11.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(pid) = state.selected_paper_id.clone() {
                        if ui.small_button("+ New").clicked() {
                            let lid = Uuid::new_v4().to_string();
                            let new_layout = LayoutTemplate {
                                id: lid.clone(),
                                paper_id: pid,
                                layout_name: "New Standard Layout".to_string(),
                                pages_config: Vec::new(),
                            };
                            if let Some(d) = db.as_ref() {
                                let _ = db::layouts_repo::upsert_layout(&d.conn, &new_layout);
                            }
                            layouts.push(new_layout);
                            state.selected_layout_id = Some(lid);
                            state.scope = SettingsScope::Layout;
                            *status_message = "Created new layout template.".to_string();
                        }
                    }
                });
            });
            ui.add_space(4.0);

            if let Some(pid) = state.selected_paper_id.clone() {
                for l in layouts.iter().filter(|l| l.paper_id == pid) {
                    let is_sel = state.scope == SettingsScope::Layout
                        && state.selected_layout_id.as_deref() == Some(l.id.as_str());
                    if ui
                        .selectable_label(is_sel, format!("{} ({}p)", l.layout_name, l.pages_config.len()))
                        .clicked()
                    {
                        state.selected_layout_id = Some(l.id.clone());
                        state.scope = SettingsScope::Layout;
                    }
                }
            } else {
                ui.label(
                    RichText::new("Select a paper first")
                        .color(theme::TEXT_MUTED)
                        .small(),
                );
            }
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(theme::BG_BASE).inner_margin(egui::Margin::same(16.0)))
        .show_inside(ui, |ui| match state.scope {
            SettingsScope::Global => {
                match show_global_settings(
                    ui,
                    sys,
                    local,
                    &mut state.new_tag,
                    &mut state.new_value,
                ) {
                    GlobalSettingsAction::None => {}
                    GlobalSettingsAction::SaveSystem(s) => {
                        if let Some(d) = db.as_ref() {
                            match db::settings_repo::save_system_settings(&d.conn, &s) {
                                Ok(_) => *status_message = "Saved global settings.".to_string(),
                                Err(e) => *status_message = format!("Save error: {}", e),
                            }
                        }
                    }
                    GlobalSettingsAction::SaveLocal(cfg) => {
                        match cfg.save_to(config_path) {
                            Ok(_) => *status_message = "Saved config.json.".to_string(),
                            Err(e) => *status_message = format!("Config save error: {}", e),
                        }
                    }
                    GlobalSettingsAction::CheckForUpdates => {
                        let _ = local.save_to(config_path);
                        check_updates_clicked = true;
                    }
                    GlobalSettingsAction::SwitchDatabase(path_str) => {
                        match Database::open(PathBuf::from(&path_str)) {
                            Ok(new_db) => {
                                *papers = db::papers_repo::list_papers(&new_db.conn)
                                    .unwrap_or_default();
                                *sys = db::settings_repo::load_system_settings(&new_db.conn)
                                    .unwrap_or_default();
                                if let Some(first) = papers.first() {
                                    state.selected_paper_id = Some(first.id.clone());
                                    *layouts = db::layouts_repo::list_layouts_for_paper(
                                        &new_db.conn,
                                        &first.id,
                                    )
                                    .unwrap_or_default();
                                }
                                *db = Some(new_db);
                                local.db_path = path_str.clone();
                                let _ = local.save_to(config_path);
                                *status_message = format!("Connected DB: {}", path_str);
                            }
                            Err(e) => {
                                *status_message = format!("Failed to open DB: {}", e);
                            }
                        }
                    }
                }
            }
            SettingsScope::Paper => {
                let mut delete_id: Option<String> = None;
                if let Some(pid) = state.selected_paper_id.clone() {
                    if let Some(paper) = papers.iter_mut().find(|p| p.id == pid) {
                        match show_paper_settings(ui, paper, &mut state.paper_state) {
                            PaperSettingsAction::None => {}
                            PaperSettingsAction::Save(p) => {
                                if let Some(d) = db.as_ref() {
                                    match db::papers_repo::upsert_paper(&d.conn, &p) {
                                        Ok(_) => {
                                            *status_message =
                                                format!("Saved paper '{}'.", p.name)
                                        }
                                        Err(e) => *status_message = format!("Save error: {}", e),
                                    }
                                }
                            }
                            PaperSettingsAction::Delete(id) => {
                                delete_id = Some(id);
                            }
                            PaperSettingsAction::Notify(msg) => {
                                *status_message = msg;
                            }
                        }
                    }
                } else {
                    ui.label(
                        RichText::new("Select or create a paper in the sidebar.")
                            .color(theme::TEXT_MUTED),
                    );
                }

                if let Some(id) = delete_id {
                    if let Some(d) = db.as_ref() {
                        let _ = db::papers_repo::delete_paper(&d.conn, &id);
                    }
                    papers.retain(|p| p.id != id);
                    layouts.retain(|l| l.paper_id != id);
                    state.selected_paper_id = papers.first().map(|p| p.id.clone());
                    state.scope = SettingsScope::Global;
                    *status_message = "Deleted paper.".to_string();
                }
            }
            SettingsScope::Layout => {
                let mut delete_layout_id: Option<String> = None;
                let paper_opt = state
                    .selected_paper_id
                    .as_deref()
                    .and_then(|pid| papers.iter().find(|p| p.id == pid))
                    .cloned();

                if let (Some(paper), Some(lid)) = (paper_opt, state.selected_layout_id.clone()) {
                    if let Some(layout) = layouts.iter_mut().find(|l| l.id == lid) {
                        match show_layout_editor(ui, layout, &paper, &mut state.bulk_assign) {
                            LayoutEditorAction::None => {}
                            LayoutEditorAction::Save(l) => {
                                if let Some(d) = db.as_ref() {
                                    match db::layouts_repo::upsert_layout(&d.conn, &l) {
                                        Ok(_) => {
                                            *status_message =
                                                format!("Saved layout '{}'.", l.layout_name)
                                        }
                                        Err(e) => *status_message = format!("Save error: {}", e),
                                    }
                                }
                            }
                            LayoutEditorAction::Delete(id) => {
                                delete_layout_id = Some(id);
                            }
                        }
                    }
                } else {
                    ui.label(
                        RichText::new("Select a paper and layout template in the sidebar.")
                            .color(theme::TEXT_MUTED),
                    );
                }

                if let Some(id) = delete_layout_id {
                    if let Some(d) = db.as_ref() {
                        let _ = db::layouts_repo::delete_layout(&d.conn, &id);
                    }
                    layouts.retain(|l| l.id != id);
                    state.selected_layout_id = None;
                    state.scope = SettingsScope::Paper;
                    *status_message = "Deleted layout template.".to_string();
                }
            }
        });

    check_updates_clicked
}
