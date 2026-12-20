use crate::core::numbering::get_next_page_number;
use crate::core::variants::get_default_variant_for_page;
use crate::models::{LayoutTemplate, PageConfig, PaperConfig};
use crate::ui::matrix_widget::{show_page_matrix, BulkAssignState};
use crate::ui::theme;
use eframe::egui::{self, RichText};

pub enum LayoutEditorAction {
    None,
    Save(LayoutTemplate),
    Delete(String),
}

pub fn show_layout_editor(
    ui: &mut egui::Ui,
    layout: &mut LayoutTemplate,
    paper: &PaperConfig,
    bulk: &mut BulkAssignState,
) -> LayoutEditorAction {
    let mut action = LayoutEditorAction::None;

    theme::card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("STANDARD LAYOUT EDITOR")
                        .color(theme::ACCENT_CYAN)
                        .size(11.5)
                        .strong(),
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Layout Name").color(theme::TEXT_MUTED).small());
                    ui.add(
                        egui::TextEdit::singleline(&mut layout.layout_name)
                            .desired_width(260.0)
                            .hint_text("e.g., Sunday 32 Pages"),
                    );
                    theme::pill_badge(
                        ui,
                        &format!("{} Pages", layout.pages_config.len()),
                        theme::ACCENT_GOLD,
                    );
                });
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::danger_button(ui, "Delete Layout").clicked() {
                    action = LayoutEditorAction::Delete(layout.id.clone());
                }
                if theme::primary_button(ui, "Save Layout").clicked() {
                    action = LayoutEditorAction::Save(layout.clone());
                }
            });
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            for count in [1usize, 4, 8] {
                if theme::secondary_button(ui, &format!("+{} Page{}", count, if count == 1 { "" } else { "s" })).clicked() {
                    let default_sec = paper
                        .sections
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "News".to_string());
                    let default_group = layout
                        .pages_config
                        .last()
                        .map(|p| p.group.clone())
                        .unwrap_or_else(|| "Main".to_string());
                    let vars = paper
                        .variant_map
                        .get(&default_sec)
                        .cloned()
                        .unwrap_or_default();
                    for _ in 0..count {
                        let pg = get_next_page_number(&layout.pages_config, &default_group);
                        let var = get_default_variant_for_page(&pg, &vars, false);
                        layout.pages_config.push(PageConfig {
                            page: pg,
                            section: default_sec.clone(),
                            variant: var,
                            group: default_group.clone(),
                        });
                    }
                }
            }
        });
    });

    ui.add_space(10.0);
    show_page_matrix(ui, "layout_editor", &mut layout.pages_config, paper, bulk);

    action
}
