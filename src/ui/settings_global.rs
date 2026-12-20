use crate::models::{AppLocalConfig, CustomReplacement, SystemSettings};
use crate::ui::theme;
use eframe::egui::{self, RichText};

pub enum GlobalSettingsAction {
    None,
    SaveSystem(SystemSettings),
    SaveLocal(AppLocalConfig),
    SwitchDatabase(String),
    CheckForUpdates,
}

pub fn show_global_settings(
    ui: &mut egui::Ui,
    sys: &mut SystemSettings,
    local: &mut AppLocalConfig,
    new_tag: &mut String,
    new_value: &mut String,
) -> GlobalSettingsAction {
    let mut action = GlobalSettingsAction::None;

    egui::ScrollArea::vertical()
        .id_source("global_settings_scroll")
        .show(ui, |ui| {
            theme::section_title(
                ui,
                "Global System Settings",
                "Export formatting, date placeholders, SQLite database & DesignCraft Portable path.",
            );

            // Card 1: Export Formatting
            theme::card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Export Formatting & Custom Tags")
                            .size(14.5)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::primary_button(ui, "Save Global Settings").clicked() {
                            action = GlobalSettingsAction::SaveSystem(sys.clone());
                        }
                    });
                });
                ui.add_space(6.0);
                ui.checkbox(
                    &mut sys.export_config.pad_page_numbers,
                    "Pad Page Numbers with Zero  (01, 09 instead of 1, 9)",
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Supported date placeholders:  {YYYY}  {YY}  {MM}  {DD}  {D}  {MMMM_SI}  {dddd_SI}  {MMMM_EN}  {dddd_EN}")
                        .color(theme::ACCENT_CYAN)
                        .small(),
                );
                ui.add_space(10.0);

                let mut del_idx: Option<usize> = None;
                for (i, item) in sys.export_config.custom_replacements.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut item.tag)
                                .desired_width(180.0)
                                .hint_text("<Date_line>"),
                        );
                        ui.label(RichText::new("→").color(theme::TEXT_MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut item.value)
                                .desired_width(360.0)
                                .hint_text("Replacement format"),
                        );
                        if theme::danger_button(ui, "×").clicked() {
                            del_idx = Some(i);
                        }
                    });
                }
                if let Some(i) = del_idx {
                    sys.export_config.custom_replacements.remove(i);
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(new_tag)
                            .desired_width(180.0)
                            .hint_text("New tag (e.g. <Date_line>)"),
                    );
                    ui.label(RichText::new("→").color(theme::TEXT_MUTED));
                    ui.add(
                        egui::TextEdit::singleline(new_value)
                            .desired_width(300.0)
                            .hint_text("Value / placeholder template"),
                    );
                    if theme::secondary_button(ui, "+ Add Tag").clicked() {
                        let t = new_tag.trim().to_string();
                        if !t.is_empty() {
                            sys.export_config.custom_replacements.push(CustomReplacement {
                                tag: t,
                                value: new_value.trim().to_string(),
                            });
                            new_tag.clear();
                            new_value.clear();
                        }
                    }
                });
            });

            ui.add_space(12.0);

            // Card 2: Environment Paths
            theme::card_frame().show(ui, |ui| {
                ui.label(
                    RichText::new("App & Environment Paths")
                        .size(14.5)
                        .strong(),
                );
                ui.add_space(8.0);

                ui.label(RichText::new("SQLite Database Path").color(theme::TEXT_MUTED).small());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut local.db_path)
                            .desired_width(440.0)
                            .hint_text("template_manager.db"),
                    );
                    if theme::secondary_button(ui, "Browse DB...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("SQLite DB", &["db", "sqlite", "sqlite3"])
                            .pick_file()
                        {
                            local.db_path = path.to_string_lossy().to_string();
                            action = GlobalSettingsAction::SwitchDatabase(local.db_path.clone());
                        }
                    }
                    if theme::primary_button(ui, "Connect / Switch").clicked() {
                        action = GlobalSettingsAction::SwitchDatabase(local.db_path.clone());
                    }
                });

                ui.add_space(10.0);
                ui.label(
                    RichText::new("DesignCraft Portable Folder")
                        .color(theme::TEXT_MUTED)
                        .small(),
                );
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut local.designcraft_path)
                            .desired_width(440.0)
                            .hint_text(r"C:\DesignCraftPortable"),
                    );
                    if theme::secondary_button(ui, "Browse Folder...").clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            local.designcraft_path = folder.to_string_lossy().to_string();
                        }
                    }
                    if theme::secondary_button(ui, "Save Local Config").clicked() {
                        action = GlobalSettingsAction::SaveLocal(local.clone());
                    }
                });
            });

            ui.add_space(12.0);

            // Card 3: GitHub Releases Auto-Updater
            theme::card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("App Auto-Update (GitHub Releases)")
                            .size(14.5)
                            .strong(),
                    );
                    theme::pill_badge(
                        ui,
                        &format!("Current: v{}", crate::updater::CURRENT_VERSION),
                        theme::ACCENT_CYAN,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::primary_button(ui, "Check for Updates").clicked() {
                            let _ = local.save_to(std::path::Path::new("config.json"));
                            action = GlobalSettingsAction::CheckForUpdates;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.checkbox(
                    &mut local.auto_check_updates,
                    "Automatically check GitHub Releases for updates on startup",
                );
                ui.add_space(6.0);

                ui.label(
                    RichText::new("GitHub Repository (owner/repo)")
                        .color(theme::TEXT_MUTED)
                        .small(),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut local.github_repo)
                        .desired_width(340.0)
                        .hint_text("tmgomas/edora"),
                );

                ui.add_space(6.0);
                ui.label(
                    RichText::new("GitHub Token (Optional — only needed if repo is Private)")
                        .color(theme::TEXT_MUTED)
                        .small(),
                );
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut local.github_token)
                            .password(true)
                            .desired_width(340.0)
                            .hint_text("ghp_... (leave blank for public repo)"),
                    );
                    if theme::secondary_button(ui, "Save Update Config").clicked() {
                        action = GlobalSettingsAction::SaveLocal(local.clone());
                    }
                });
            });
        });

    action
}
