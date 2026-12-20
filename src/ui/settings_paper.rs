use crate::engine::template_ops::{
    create_blank_template_jsx, import_template_file, verify_paper_templates, TemplateCheckRow,
};
use crate::models::{PaperConfig, SkipDate};
use crate::ui::theme;
use eframe::egui::{self, RichText};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperTab {
    General,
    Sections,
    VolumeHolidays,
    TemplateChecker,
    Liberty,
}

#[derive(Default)]
pub struct PaperSettingsState {
    pub active_tab: PaperTab,
    pub selected_section: String,
    pub new_section: String,
    pub new_variant: String,
    pub new_skip_date: String,
    pub new_skip_reason: String,
    pub check_results: Vec<TemplateCheckRow>,
    pub check_status: String,
}

impl Default for PaperTab {
    fn default() -> Self {
        Self::General
    }
}

pub enum PaperSettingsAction {
    None,
    Save(PaperConfig),
    Delete(String),
    Notify(String),
}

pub fn show_paper_settings(
    ui: &mut egui::Ui,
    paper: &mut PaperConfig,
    state: &mut PaperSettingsState,
) -> PaperSettingsAction {
    let mut action = PaperSettingsAction::None;

    // Header + Save / Delete
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&paper.name)
                        .size(19.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                if !paper.prefix.is_empty() {
                    theme::pill_badge(ui, &paper.prefix.to_uppercase(), theme::ACCENT_CYAN);
                }
            });
            ui.label(
                RichText::new("Configure paths, sections, variants, volume rules & template verification.")
                    .color(theme::TEXT_MUTED)
                    .size(12.5),
            );
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::danger_button(ui, "Delete Paper").clicked() {
                action = PaperSettingsAction::Delete(paper.id.clone());
            }
            if theme::primary_button(ui, "Save Paper").clicked() {
                action = PaperSettingsAction::Save(paper.clone());
            }
        });
    });

    ui.add_space(10.0);

    // Tab pills
    ui.horizontal(|ui| {
        let tabs = [
            (PaperTab::General, "General & Paths"),
            (PaperTab::Sections, "Sections & Variants"),
            (PaperTab::VolumeHolidays, "Volume & Holidays"),
            (PaperTab::TemplateChecker, "Template Checker"),
            (PaperTab::Liberty, "Liberty"),
        ];
        for (tab, label) in tabs {
            let selected = state.active_tab == tab;
            let text = if selected {
                RichText::new(label).color(theme::BG_BASE).strong()
            } else {
                RichText::new(label).color(theme::TEXT_SECONDARY)
            };
            let btn = egui::Button::new(text)
                .fill(if selected {
                    theme::ACCENT_CYAN
                } else {
                    theme::BG_CARD
                })
                .rounding(egui::Rounding::same(theme::RADIUS_SM));
            if ui.add(btn).clicked() {
                state.active_tab = tab;
            }
        }
    });

    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_source("paper_settings_scroll")
        .show(ui, |ui| match state.active_tab {
            PaperTab::General => {
                theme::card_frame().show(ui, |ui| {
                    ui.label(RichText::new("Publication Details").size(14.5).strong());
                    ui.add_space(8.0);

                    egui::Grid::new("paper_general_grid")
                        .num_columns(2)
                        .spacing([16.0, 10.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Paper Name").color(theme::TEXT_MUTED));
                            ui.add(
                                egui::TextEdit::singleline(&mut paper.name)
                                    .desired_width(300.0),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Prefix Code").color(theme::TEXT_MUTED));
                            ui.add(
                                egui::TextEdit::singleline(&mut paper.prefix)
                                    .desired_width(140.0)
                                    .hint_text("cdn, suo, sil..."),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Edition").color(theme::TEXT_MUTED));
                            ui.add(
                                egui::TextEdit::singleline(&mut paper.edition)
                                    .desired_width(220.0)
                                    .hint_text("e.g., Daily / Sunday"),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Logo Image (.png)").color(theme::TEXT_MUTED));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut paper.logo_path)
                                        .desired_width(240.0)
                                        .hint_text("Built-in masthead or custom .png"),
                                );
                                if theme::secondary_button(ui, "Browse...").clicked() {
                                    if let Some(p) = rfd::FileDialog::new()
                                        .add_filter("Logo Image", &["png"])
                                        .pick_file()
                                    {
                                        paper.logo_path = p.to_string_lossy().to_string();
                                    }
                                }
                            });
                            ui.end_row();
                        });
                });

                ui.add_space(12.0);

                theme::card_frame().show(ui, |ui| {
                    ui.label(RichText::new("Folders & Network Paths").size(14.5).strong());
                    ui.add_space(8.0);

                    ui.label(
                        RichText::new("Templates Root Folder")
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut paper.templates_root)
                                .desired_width(460.0)
                                .hint_text(r"K:\SundayObserver\Templates"),
                        );
                        if theme::secondary_button(ui, "Browse...").clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                paper.templates_root = dir.to_string_lossy().to_string();
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Generated Pages Output Folder")
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut paper.output_folder)
                                .desired_width(460.0)
                                .hint_text(r"K:\SundayObserver\Output"),
                        );
                        if theme::secondary_button(ui, "Browse...").clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                paper.output_folder = dir.to_string_lossy().to_string();
                            }
                        }
                    });
                });

                ui.add_space(12.0);

                theme::card_frame().show(ui, |ui| {
                    ui.label(RichText::new("Per-Paper Export Override").size(14.5).strong());
                    ui.add_space(6.0);
                    ui.checkbox(
                        &mut paper.export_config.use_override,
                        "Override global export settings for this paper",
                    );
                    if paper.export_config.use_override {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Default Target App").color(theme::TEXT_MUTED));
                            let current = paper
                                .export_config
                                .default_app
                                .clone()
                                .unwrap_or_else(|| "CC".to_string());
                            egui::ComboBox::from_id_source("paper_default_app")
                                .selected_text(&current)
                                .show_ui(ui, |ui| {
                                    for app in ["CC", "CS6", "DESIGNCRAFT"] {
                                        if ui
                                            .selectable_label(current == app, app)
                                            .clicked()
                                        {
                                            paper.export_config.default_app =
                                                Some(app.to_string());
                                        }
                                    }
                                });
                        });
                    }
                });
            }

            PaperTab::Sections => {
                ui.columns(2, |cols| {
                    // Left: Sections list
                    theme::card_frame().show(&mut cols[0], |ui| {
                        ui.label(RichText::new("Sections").size(14.5).strong());
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.new_section)
                                    .desired_width(180.0)
                                    .hint_text("Add section (e.g. News)"),
                            );
                            if theme::primary_button(ui, "+ Add").clicked() {
                                let s = state.new_section.trim().to_string();
                                if !s.is_empty() && !paper.sections.contains(&s) {
                                    paper.sections.push(s.clone());
                                    paper
                                        .variant_map
                                        .entry(s.clone())
                                        .or_insert_with(|| vec!["Odd".into(), "Even".into()]);
                                    state.selected_section = s;
                                    state.new_section.clear();
                                }
                            }
                        });
                        ui.add_space(10.0);

                        let mut remove_sec: Option<String> = None;
                        for sec in &paper.sections {
                            let is_sel = state.selected_section == *sec;
                            ui.horizontal(|ui| {
                                let resp = ui.selectable_label(is_sel, sec);
                                if resp.clicked() {
                                    state.selected_section = sec.clone();
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if theme::danger_button(ui, "×").clicked() {
                                            remove_sec = Some(sec.clone());
                                        }
                                    },
                                );
                            });
                        }
                        if let Some(sec) = remove_sec {
                            paper.sections.retain(|x| x != &sec);
                            paper.variant_map.remove(&sec);
                            if state.selected_section == sec {
                                state.selected_section =
                                    paper.sections.first().cloned().unwrap_or_default();
                            }
                        }
                    });

                    // Right: Variants for selected section
                    theme::card_frame().show(&mut cols[1], |ui| {
                        let active_sec = if !state.selected_section.is_empty() {
                            state.selected_section.clone()
                        } else {
                            paper.sections.first().cloned().unwrap_or_default()
                        };

                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Variants").size(14.5).strong());
                            if !active_sec.is_empty() {
                                theme::pill_badge(ui, &active_sec, theme::ACCENT_CYAN);
                            }
                        });
                        ui.add_space(8.0);

                        if active_sec.is_empty() {
                            ui.label(
                                RichText::new("Select or add a section on the left first.")
                                    .color(theme::TEXT_MUTED),
                            );
                        } else {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.new_variant)
                                        .desired_width(180.0)
                                        .hint_text("e.g. Page 1, Odd, Even"),
                                );
                                if theme::primary_button(ui, "+ Add").clicked() {
                                    let v = state.new_variant.trim().to_string();
                                    if !v.is_empty() {
                                        let entry = paper
                                            .variant_map
                                            .entry(active_sec.clone())
                                            .or_default();
                                        if !entry.contains(&v) {
                                            entry.push(v);
                                        }
                                        state.new_variant.clear();
                                    }
                                }
                            });
                            ui.add_space(10.0);

                            let mut del_var: Option<usize> = None;
                            if let Some(vars) = paper.variant_map.get(&active_sec) {
                                for (i, v) in vars.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(v);
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if theme::danger_button(ui, "×").clicked() {
                                                    del_var = Some(i);
                                                }
                                            },
                                        );
                                    });
                                }
                            }
                            if let Some(i) = del_var {
                                if let Some(vars) = paper.variant_map.get_mut(&active_sec) {
                                    vars.remove(i);
                                }
                            }
                        }
                    });
                });
            }

            PaperTab::VolumeHolidays => {
                theme::card_frame().show(ui, |ui| {
                    ui.label(RichText::new("Base Volume & Issue Anchor").size(14.5).strong());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Base Date").color(theme::TEXT_MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut paper.volume_config.base_date)
                                .desired_width(130.0)
                                .hint_text("YYYY-MM-DD"),
                        );
                        ui.add_space(12.0);
                        ui.label(RichText::new("Base Volume").color(theme::TEXT_MUTED));
                        ui.add(egui::DragValue::new(&mut paper.volume_config.base_volume));
                        ui.add_space(12.0);
                        ui.label(RichText::new("Base Issue").color(theme::TEXT_MUTED));
                        ui.add(egui::DragValue::new(&mut paper.volume_config.base_issue));
                    });
                });

                ui.add_space(12.0);

                theme::card_frame().show(ui, |ui| {
                    ui.label(RichText::new("Skip / Holiday Dates").size(14.5).strong());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_skip_date)
                                .desired_width(130.0)
                                .hint_text("YYYY-MM-DD"),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_skip_reason)
                                .desired_width(280.0)
                                .hint_text("Holiday reason (e.g. Poya Day)"),
                        );
                        if theme::primary_button(ui, "+ Add Holiday").clicked() {
                            let d = state.new_skip_date.trim().to_string();
                            if !d.is_empty() {
                                paper.skip_dates.push(SkipDate {
                                    date: d,
                                    reason: state.new_skip_reason.trim().to_string(),
                                });
                                state.new_skip_date.clear();
                                state.new_skip_reason.clear();
                            }
                        }
                    });
                    ui.add_space(10.0);

                    let mut del_idx: Option<usize> = None;
                    for (i, sd) in paper.skip_dates.iter().enumerate() {
                        ui.horizontal(|ui| {
                            theme::pill_badge(ui, &sd.date, theme::ACCENT_GOLD);
                            ui.label(&sd.reason);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if theme::danger_button(ui, "×").clicked() {
                                        del_idx = Some(i);
                                    }
                                },
                            );
                        });
                    }
                    if let Some(i) = del_idx {
                        paper.skip_dates.remove(i);
                    }
                });
            }

            PaperTab::TemplateChecker => {
                theme::card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Template Verification (.indd / .indt / .idml / .designcraft)")
                                    .size(14.5)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Root: {}",
                                    if paper.templates_root.is_empty() {
                                        "(not set)"
                                    } else {
                                        &paper.templates_root
                                    }
                                ))
                                .color(theme::TEXT_MUTED)
                                .small(),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::primary_button(ui, "Verify Templates Now").clicked() {
                                state.check_results = verify_paper_templates(paper);
                                let found = state
                                    .check_results
                                    .iter()
                                    .filter(|r| r.matched_path.is_some())
                                    .count();
                                state.check_status = format!(
                                    "Checked {} combinations: {} Found, {} Missing",
                                    state.check_results.len(),
                                    found,
                                    state.check_results.len().saturating_sub(found)
                                );
                            }
                        });
                    });

                    if !state.check_status.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(&state.check_status)
                                .color(theme::ACCENT_CYAN)
                                .small(),
                        );
                    }

                    ui.add_space(10.0);

                    if !state.check_results.is_empty() {
                        egui::Grid::new("template_checker_grid")
                            .num_columns(4)
                            .spacing([18.0, 8.0])
                            .striped(true)
                            .show(ui, |ui| {
                                ui.label(RichText::new("SECTION").color(theme::TEXT_MUTED).small().strong());
                                ui.label(RichText::new("VARIANT").color(theme::TEXT_MUTED).small().strong());
                                ui.label(RichText::new("STATUS").color(theme::TEXT_MUTED).small().strong());
                                ui.label(RichText::new("ACTIONS").color(theme::TEXT_MUTED).small().strong());
                                ui.end_row();

                                for row in &state.check_results {
                                    ui.label(&row.section);
                                    ui.label(&row.variant);
                                    if let Some(p) = &row.matched_path {
                                        let name = p
                                            .file_name()
                                            .and_then(|n| n.to_str())
                                            .unwrap_or("Found");
                                        theme::pill_badge(
                                            ui,
                                            &format!("Found: {}", name),
                                            theme::ACCENT_GREEN,
                                        );
                                    } else {
                                        theme::pill_badge(ui, "Missing", theme::ACCENT_PINK);
                                    }
                                    ui.horizontal(|ui| {
                                        if theme::secondary_button(ui, "Import").clicked() {
                                            if let Some(src) = rfd::FileDialog::new()
                                                .add_filter(
                                                    "Template Files",
                                                    &["indd", "indt", "idml", "designcraft"],
                                                )
                                                .pick_file()
                                            {
                                                match import_template_file(
                                                    &paper.templates_root,
                                                    &row.section,
                                                    &row.variant,
                                                    &src,
                                                ) {
                                                    Ok(dest) => {
                                                        action = PaperSettingsAction::Notify(
                                                            format!(
                                                                "Imported template → {}",
                                                                dest.display()
                                                            ),
                                                        );
                                                    }
                                                    Err(e) => {
                                                        action = PaperSettingsAction::Notify(
                                                            format!("Import failed: {}", e),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                        if theme::secondary_button(ui, "Create Blank").clicked() {
                                            match create_blank_template_jsx(
                                                &paper.templates_root,
                                                &row.section,
                                                &row.variant,
                                            ) {
                                                Ok(jsx) => {
                                                    action = PaperSettingsAction::Notify(format!(
                                                        "Blank JSX prepared: {}",
                                                        jsx.display()
                                                    ));
                                                }
                                                Err(e) => {
                                                    action = PaperSettingsAction::Notify(format!(
                                                        "Failed: {}",
                                                        e
                                                    ));
                                                }
                                            }
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    }
                });
            }

            PaperTab::Liberty => {
                use crate::liberty::config::{LibertyPaperConfig, SelectionFormat};
                theme::card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Liberty Get Page Configuration")
                                .size(15.0)
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::secondary_button(ui, "Reset to Paper Defaults").clicked() {
                                paper.liberty_config =
                                    LibertyPaperConfig::default_for_prefix(&paper.prefix);
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.checkbox(
                        &mut paper.liberty_config.enabled,
                        "Enable Liberty Get Page Importer for this paper",
                    );
                    ui.add_space(10.0);

                    egui::Grid::new("paper_liberty_grid")
                        .num_columns(2)
                        .spacing([18.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Edition String").color(theme::TEXT_MUTED));
                            ui.add(
                                egui::TextEdit::singleline(&mut paper.liberty_config.edition_str)
                                    .desired_width(220.0)
                                    .hint_text("DNMain, DMMain, SILMain..."),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Page Prefix").color(theme::TEXT_MUTED));
                            ui.add(
                                egui::TextEdit::singleline(&mut paper.liberty_config.page_prefix)
                                    .desired_width(220.0)
                                    .hint_text("CDN-Page-, ~sen-page-"),
                            );
                            ui.end_row();

                            ui.label(RichText::new("File Prefix").color(theme::TEXT_MUTED));
                            ui.add(
                                egui::TextEdit::singleline(&mut paper.liberty_config.file_prefix)
                                    .desired_width(140.0)
                                    .hint_text("cdn-, din-, van-"),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Liberty Base Path").color(theme::TEXT_MUTED));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut paper.liberty_config.base_path)
                                        .desired_width(360.0),
                                );
                                if theme::secondary_button(ui, "Browse...").clicked() {
                                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                        paper.liberty_config.base_path =
                                            dir.to_string_lossy().to_string();
                                    }
                                }
                            });
                            ui.end_row();

                            ui.label(RichText::new("Selection Format").color(theme::TEXT_MUTED));
                            egui::ComboBox::from_id_source("liberty_sel_fmt")
                                .selected_text(match paper.liberty_config.selection_format {
                                    SelectionFormat::NumberAndPrefix => "NumberAndPrefix (1: CDN-Page-1)",
                                    SelectionFormat::PrefixOnly => "PrefixOnly (TVRM-Page-1)",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut paper.liberty_config.selection_format,
                                        SelectionFormat::NumberAndPrefix,
                                        "NumberAndPrefix (1: CDN-Page-1)",
                                    );
                                    ui.selectable_value(
                                        &mut paper.liberty_config.selection_format,
                                        SelectionFormat::PrefixOnly,
                                        "PrefixOnly (TVRM-Page-1)",
                                    );
                                });
                            ui.end_row();

                            ui.label(RichText::new("Liberty Server IP & Port").color(theme::TEXT_MUTED));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut paper.liberty_config.server_ip)
                                        .desired_width(150.0),
                                );
                                ui.label(":");
                                ui.add(
                                    egui::DragValue::new(&mut paper.liberty_config.server_port)
                                        .clamp_range(1..=65535),
                                );
                            });
                            ui.end_row();

                            ui.label(RichText::new("Publication / Edition Code").color(theme::TEXT_MUTED));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut paper.liberty_config.publication_param,
                                    )
                                    .desired_width(150.0)
                                    .hint_text("DailyNews"),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut paper.liberty_config.edition_code)
                                        .desired_width(90.0)
                                        .hint_text("DNM"),
                                );
                            });
                            ui.end_row();

                            ui.label(RichText::new("BW Pages From").color(theme::TEXT_MUTED));
                            let mut bw_val = paper.liberty_config.bw_pages_from.unwrap_or(0);
                            if ui
                                .add(egui::DragValue::new(&mut bw_val).clamp_range(0..=200))
                                .changed()
                            {
                                paper.liberty_config.bw_pages_from =
                                    if bw_val == 0 { None } else { Some(bw_val) };
                            }
                            ui.end_row();

                            ui.label(RichText::new("Menu Right-Arrows / Cooldown (ms)").color(theme::TEXT_MUTED));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::DragValue::new(&mut paper.liberty_config.menu_right_arrows)
                                        .clamp_range(1..=20),
                                );
                                ui.add_space(10.0);
                                ui.add(
                                    egui::DragValue::new(&mut paper.liberty_config.cooldown_ms)
                                        .clamp_range(200..=5000),
                                );
                            });
                            ui.end_row();
                        });

                    ui.add_space(8.0);
                    ui.checkbox(
                        &mut paper.liberty_config.use_section_folders,
                        "Use Section Folders (Silumina: Sec i / Sec ii / Sec iii)",
                    );
                    ui.checkbox(
                        &mut paper.liberty_config.senthuram_template_mode,
                        "Senthuram Fixed Template Mode (van-Cover / van-odd / van-even)",
                    );
                    ui.checkbox(
                        &mut paper.liberty_config.chain_senthuram,
                        "Auto-chain Senthuram (Pages 1–16) after VRMMain",
                    );
                });
            }
        });

    action
}
