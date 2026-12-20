use crate::core::numbering::{get_next_page_number, is_roman_group};
use crate::core::roman::to_roman;
use crate::core::variants::get_default_variant_for_page;
use crate::models::{AppLocalConfig, BulkAddDefaults, PageConfig, PaperConfig};
use crate::ui::matrix_widget::group_choices_for_paper;
use crate::ui::theme;
use eframe::egui::{self, RichText, Rounding};

pub struct BulkAddModalState {
    pub open: bool,
    pub count: usize,
    pub section: String,
    pub variant_mode: usize, // 0: Tabloid Odd/Even, 1: Standard Odd/Even, 2: Single Variant
    pub single_variant: String,
    pub group: String,
    pub continue_numbering: bool,
    pub start_number: u32,
}

impl BulkAddModalState {
    pub fn from_defaults(defaults: &BulkAddDefaults) -> Self {
        let mode = match defaults.variant_mode.as_str() {
            "tabloid" => 0,
            "single" => 2,
            _ => 1,
        };
        Self {
            open: false,
            count: defaults.count.max(1),
            section: defaults.section.clone(),
            variant_mode: mode,
            single_variant: String::new(),
            group: defaults.group.clone(),
            continue_numbering: true,
            start_number: 1,
        }
    }

    pub fn to_defaults(&self) -> BulkAddDefaults {
        let mode_str = match self.variant_mode {
            0 => "tabloid",
            2 => "single",
            _ => "standard",
        };
        BulkAddDefaults {
            count: self.count,
            section: self.section.clone(),
            variant_mode: mode_str.to_string(),
            group: self.group.clone(),
        }
    }
}

pub enum BulkAddAction {
    None,
    Added(usize),
    SavedDefaults,
}

pub fn show_bulk_add_modal(
    ctx: &egui::Context,
    state: &mut BulkAddModalState,
    pages: &mut Vec<PageConfig>,
    paper: &PaperConfig,
    local_config: &mut AppLocalConfig,
    config_path: &std::path::Path,
) -> BulkAddAction {
    let mut action = BulkAddAction::None;
    if !state.open {
        return action;
    }

    if state.section.is_empty() || !paper.sections.contains(&state.section) {
        state.section = paper
            .sections
            .first()
            .cloned()
            .unwrap_or_else(|| "News".to_string());
    }
    let vars = paper
        .variant_map
        .get(&state.section)
        .cloned()
        .unwrap_or_default();
    if state.single_variant.is_empty() || !vars.contains(&state.single_variant) {
        state.single_variant = vars.first().cloned().unwrap_or_default();
    }

    let mut open = state.open;
    egui::Window::new("Bulk Add Pages")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .fixed_size(egui::vec2(460.0, 340.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Quickly append multiple configured pages to the matrix.")
                    .color(theme::TEXT_MUTED)
                    .small(),
            );
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Page Count").color(theme::TEXT_SECONDARY));
                ui.add(egui::DragValue::new(&mut state.count).clamp_range(1..=200));
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for preset in [8usize, 16, 24, 32, 40, 50, 100] {
                    let selected = state.count == preset;
                    let text = if selected {
                        RichText::new(format!("{}", preset)).color(theme::BG_BASE).strong()
                    } else {
                        RichText::new(format!("{}", preset)).color(theme::TEXT_PRIMARY)
                    };
                    let btn = egui::Button::new(text)
                        .fill(if selected {
                            theme::ACCENT_CYAN
                        } else {
                            theme::BG_ELEVATED
                        })
                        .rounding(Rounding::same(theme::RADIUS_SM));
                    if ui.add(btn).clicked() {
                        state.count = preset;
                    }
                }
            });

            ui.add_space(10.0);
            egui::Grid::new("bulk_add_grid")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Target Section").color(theme::TEXT_SECONDARY));
                    egui::ComboBox::from_id_source("bulk_modal_sec")
                        .selected_text(&state.section)
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for s in &paper.sections {
                                ui.selectable_value(&mut state.section, s.clone(), s);
                            }
                        });
                    ui.end_row();

                    ui.label(RichText::new("Group / Part").color(theme::TEXT_SECONDARY));
                    let groups = group_choices_for_paper(paper);
                    egui::ComboBox::from_id_source("bulk_modal_grp")
                        .selected_text(&state.group)
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for g in &groups {
                                ui.selectable_value(&mut state.group, (*g).to_string(), *g);
                            }
                        });
                    ui.end_row();

                    ui.label(RichText::new("Variant Pattern").color(theme::TEXT_SECONDARY));
                    let modes = ["Tabloid Odd/Even", "Standard Odd/Even", "Single Variant"];
                    egui::ComboBox::from_id_source("bulk_modal_var_mode")
                        .selected_text(modes[state.variant_mode.min(2)])
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for (i, m) in modes.iter().enumerate() {
                                ui.selectable_value(&mut state.variant_mode, i, *m);
                            }
                        });
                    ui.end_row();

                    if state.variant_mode == 2 {
                        ui.label(RichText::new("Single Variant").color(theme::TEXT_SECONDARY));
                        egui::ComboBox::from_id_source("bulk_modal_single_var")
                            .selected_text(&state.single_variant)
                            .width(220.0)
                            .show_ui(ui, |ui| {
                                for v in &vars {
                                    ui.selectable_value(
                                        &mut state.single_variant,
                                        v.clone(),
                                        v,
                                    );
                                }
                            });
                        ui.end_row();
                    }
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut state.continue_numbering,
                    true,
                    "Continue from Last Page",
                );
                ui.radio_value(
                    &mut state.continue_numbering,
                    false,
                    "Start from Specific #",
                );
                if !state.continue_numbering {
                    ui.add(egui::DragValue::new(&mut state.start_number).clamp_range(1..=999));
                }
            });

            ui.add_space(16.0);
            ui.separator();
            ui.horizontal(|ui| {
                if theme::secondary_button(ui, "Save Default Settings").clicked() {
                    local_config.bulk_add_defaults = state.to_defaults();
                    let _ = local_config.save_to(config_path);
                    action = BulkAddAction::SavedDefaults;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary_button(ui, &format!("Add {} Pages", state.count)).clicked() {
                        let roman = is_roman_group(&state.group);
                        let mut current_num = state.start_number.max(1);
                        for _ in 0..state.count {
                            let pg = if state.continue_numbering {
                                get_next_page_number(pages, &state.group)
                            } else {
                                let s = if roman {
                                    to_roman(current_num)
                                } else {
                                    current_num.to_string()
                                };
                                current_num += 1;
                                s
                            };
                            let var = match state.variant_mode {
                                0 => get_default_variant_for_page(&pg, &vars, true),
                                2 => state.single_variant.clone(),
                                _ => get_default_variant_for_page(&pg, &vars, false),
                            };
                            pages.push(PageConfig {
                                page: pg,
                                section: state.section.clone(),
                                variant: var,
                                group: state.group.clone(),
                            });
                        }
                        action = BulkAddAction::Added(state.count);
                        state.open = false;
                    }
                    if theme::secondary_button(ui, "Cancel").clicked() {
                        state.open = false;
                    }
                });
            });
        });

    if !open {
        state.open = false;
    }

    action
}
