use crate::core::numbering::{apply_bulk_group, BulkNumberingMode};
use crate::core::variants::{get_default_variant_for_page, is_odd_page};
use crate::models::{PageConfig, PaperConfig};
use crate::ui::theme;
use eframe::egui::{self, Color32, Margin, RichText, Rounding, Stroke};

pub const STANDARD_GROUPS: &[&str] = &[
    "Main",
    "Preprint 1",
    "Preprint 2",
    "Preprint 3",
    "Preprint 4",
    "Preprint 5",
    "Roman",
    "Junior",
    "Supplement",
    "Pullout",
];

pub const SUO_GROUPS: &[&str] = &[
    "1-Sec-1",
    "2-Insight & Feature",
    "3-Business",
    "4-Education",
    "5-Emp",
    "6-Tender",
];

pub fn group_choices_for_paper(paper: &PaperConfig) -> Vec<&'static str> {
    if paper.prefix.trim().eq_ignore_ascii_case("suo") {
        let mut v = SUO_GROUPS.to_vec();
        v.extend_from_slice(STANDARD_GROUPS);
        v
    } else {
        STANDARD_GROUPS.to_vec()
    }
}

#[derive(Debug, Clone)]
pub struct BulkAssignState {
    pub from_page: usize,
    pub to_page: usize,
    pub group: String,
    pub mode_idx: usize,
    pub custom_start: u32,
}

impl Default for BulkAssignState {
    fn default() -> Self {
        Self {
            from_page: 1,
            to_page: 16,
            group: "Main".to_string(),
            mode_idx: 0,
            custom_start: 1,
        }
    }
}

fn page_type_label(page: &str) -> (&'static str, Color32) {
    let trimmed = page.trim();
    if trimmed == "1" || trimmed == "01" {
        ("Page 1", theme::ACCENT_CYAN)
    } else if is_odd_page(trimmed) {
        ("Odd", theme::TEXT_SECONDARY)
    } else {
        ("Even", theme::TEXT_MUTED)
    }
}

/// Shared razor-sharp modern Page Configuration Matrix widget.
pub fn show_page_matrix(
    ui: &mut egui::Ui,
    id_salt: &str,
    pages: &mut Vec<PageConfig>,
    paper: &PaperConfig,
    bulk: &mut BulkAssignState,
) -> bool {
    let mut changed = false;
    let group_choices = group_choices_for_paper(paper);

    // Quick Bulk Assign Toolbar
    theme::toolbar_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("BULK ASSIGN")
                    .color(theme::ACCENT_CYAN)
                    .size(11.0)
                    .strong(),
            );
            ui.separator();

            ui.label(RichText::new("Rows").color(theme::TEXT_MUTED).small());
            ui.add(egui::DragValue::new(&mut bulk.from_page).clamp_range(1..=200));
            ui.label(RichText::new("to").color(theme::TEXT_MUTED).small());
            ui.add(egui::DragValue::new(&mut bulk.to_page).clamp_range(1..=200));

            ui.add_space(4.0);
            ui.label(RichText::new("Group").color(theme::TEXT_MUTED).small());
            egui::ComboBox::from_id_source(format!("{}_bulk_group", id_salt))
                .selected_text(&bulk.group)
                .width(130.0)
                .show_ui(ui, |ui| {
                    for g in &group_choices {
                        ui.selectable_value(&mut bulk.group, (*g).to_string(), *g);
                    }
                });

            let modes = [
                "Auto Continuous",
                "Restart from 1",
                "Custom Start #",
                "Keep Current #",
            ];
            egui::ComboBox::from_id_source(format!("{}_bulk_mode", id_salt))
                .selected_text(modes[bulk.mode_idx.min(3)])
                .width(130.0)
                .show_ui(ui, |ui| {
                    for (i, m) in modes.iter().enumerate() {
                        ui.selectable_value(&mut bulk.mode_idx, i, *m);
                    }
                });

            if bulk.mode_idx == 2 {
                ui.add(egui::DragValue::new(&mut bulk.custom_start).clamp_range(1..=999));
            }

            if theme::primary_button(ui, "Apply").clicked() {
                let mode = match bulk.mode_idx {
                    0 => BulkNumberingMode::AutoContinuous,
                    1 => BulkNumberingMode::RestartFromOne,
                    2 => BulkNumberingMode::CustomStart(bulk.custom_start),
                    _ => BulkNumberingMode::KeepCurrent,
                };
                apply_bulk_group(
                    pages,
                    bulk.from_page,
                    bulk.to_page,
                    &bulk.group,
                    mode,
                    &paper.variant_map,
                );
                changed = true;
            }
        });
    });

    ui.add_space(10.0);

    if pages.is_empty() {
        theme::card_frame().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(28.0);
                ui.label(
                    RichText::new("No pages in this setup yet")
                        .color(theme::TEXT_SECONDARY)
                        .size(15.5)
                        .strong(),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Pick a Standard Layout or click +1 / +4 / +8 / Bulk Add on the left.",
                    )
                    .color(theme::TEXT_MUTED)
                    .small(),
                );
                ui.add_space(28.0);
            });
        });
        return changed;
    }

    // Group consecutive rows by `group`
    let mut blocks: Vec<(String, Vec<usize>)> = Vec::new();
    for (idx, p) in pages.iter().enumerate() {
        let g = if p.group.trim().is_empty() {
            "Main".to_string()
        } else {
            p.group.clone()
        };
        if let Some(last) = blocks.last_mut() {
            if last.0 == g {
                last.1.push(idx);
                continue;
            }
        }
        blocks.push((g, vec![idx]));
    }

    // Compact Section Summary Bar
    ui.horizontal_wrapped(|ui| {
        for (g, idxs) in &blocks {
            theme::pill_badge(ui, &format!("{}: {}p", g, idxs.len()), theme::group_color(g));
        }
    });
    ui.add_space(8.0);

    let mut delete_idx: Option<usize> = None;

    let matrix_avail_w = ui.available_width();
    let combo_w = ((matrix_avail_w - 230.0) / 3.0).clamp(88.0, 160.0);

    egui::ScrollArea::both()
        .id_source(format!("{}_matrix_scroll", id_salt))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_min_width((matrix_avail_w - 14.0).max(460.0));
            for (block_i, (group_name, indices)) in blocks.iter().enumerate() {
                let gcolor = theme::group_color(group_name);
                let header_bg =
                    Color32::from_rgba_unmultiplied(gcolor.r(), gcolor.g(), gcolor.b(), 26);

                egui::Frame::none()
                    .fill(theme::BG_CARD)
                    .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                    .rounding(Rounding::same(theme::RADIUS_MD))
                    .show(ui, |ui| {
                        ui.set_width((matrix_avail_w - 16.0).max(450.0));
                        // Sharp 2px top accent bar
                        let (bar_rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 2.0),
                            egui::Sense::hover(),
                        );
                        ui.painter()
                            .rect_filled(bar_rect, Rounding::ZERO, gcolor);

                        // Tinted Section Header
                        egui::Frame::none()
                            .fill(header_bg)
                            .inner_margin(Margin::symmetric(12.0, 7.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("SECTION")
                                            .color(gcolor)
                                            .size(10.5)
                                            .strong(),
                                    );
                                    ui.label(
                                        RichText::new(group_name)
                                            .color(theme::TEXT_PRIMARY)
                                            .size(13.0)
                                            .strong(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!("{} PAGES", indices.len()))
                                                    .color(theme::TEXT_SECONDARY)
                                                    .size(10.5)
                                                    .strong(),
                                            );
                                        },
                                    );
                                });
                            });

                        // Matrix Table
                        egui::Frame::none()
                            .inner_margin(Margin::symmetric(10.0, 8.0))
                            .show(ui, |ui| {
                                egui::Grid::new(format!("{}_grid_{}", id_salt, block_i))
                                    .num_columns(6)
                                    .spacing([8.0, 6.0])
                                    .striped(true)
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("PAGE").color(theme::TEXT_MUTED).size(10.0).strong());
                                        ui.label(RichText::new("TYPE").color(theme::TEXT_MUTED).size(10.0).strong());
                                        ui.label(RichText::new("GROUP").color(theme::TEXT_MUTED).size(10.0).strong());
                                        ui.label(RichText::new("SECTION").color(theme::TEXT_MUTED).size(10.0).strong());
                                        ui.label(RichText::new("VARIANT").color(theme::TEXT_MUTED).size(10.0).strong());
                                        ui.label("");
                                        ui.end_row();

                                        for &idx in indices {
                                            let row = &mut pages[idx];

                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 3.0;
                                                ui.label(
                                                    RichText::new("PG")
                                                        .color(theme::TEXT_MUTED)
                                                        .size(10.0)
                                                        .monospace(),
                                                );
                                                let pg_resp = ui.add(
                                                    egui::TextEdit::singleline(&mut row.page)
                                                        .desired_width(34.0),
                                                );
                                                if pg_resp.changed() {
                                                    if let Some(vars) =
                                                        paper.variant_map.get(&row.section)
                                                    {
                                                        if !vars.is_empty() {
                                                            let tab = row
                                                                .variant
                                                                .to_lowercase()
                                                                .contains("tab");
                                                            row.variant =
                                                                get_default_variant_for_page(
                                                                    &row.page, vars, tab,
                                                                );
                                                        }
                                                    }
                                                    changed = true;
                                                }
                                            });

                                            let (tlbl, tcol) = page_type_label(&row.page);
                                            theme::pill_badge(ui, tlbl, tcol);

                                            egui::ComboBox::from_id_source(format!(
                                                "{}_grp_{}",
                                                id_salt, idx
                                            ))
                                            .selected_text(&row.group)
                                            .width(combo_w)
                                            .show_ui(ui, |ui| {
                                                for g in &group_choices {
                                                    if ui
                                                        .selectable_value(
                                                            &mut row.group,
                                                            (*g).to_string(),
                                                            *g,
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                }
                                            });

                                            let prev_sec = row.section.clone();
                                            egui::ComboBox::from_id_source(format!(
                                                "{}_sec_{}",
                                                id_salt, idx
                                            ))
                                            .selected_text(&row.section)
                                            .width(combo_w)
                                            .show_ui(ui, |ui| {
                                                for s in &paper.sections {
                                                    if ui
                                                        .selectable_value(
                                                            &mut row.section,
                                                            s.clone(),
                                                            s,
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                }
                                            });
                                            if row.section != prev_sec {
                                                if let Some(vars) =
                                                    paper.variant_map.get(&row.section)
                                                {
                                                    if !vars.is_empty() {
                                                        row.variant = get_default_variant_for_page(
                                                            &row.page, vars, false,
                                                        );
                                                    }
                                                }
                                            }

                                            let vars = paper
                                                .variant_map
                                                .get(&row.section)
                                                .cloned()
                                                .unwrap_or_default();
                                            egui::ComboBox::from_id_source(format!(
                                                "{}_var_{}",
                                                id_salt, idx
                                            ))
                                            .selected_text(&row.variant)
                                            .width(combo_w)
                                            .show_ui(ui, |ui| {
                                                for v in &vars {
                                                    if ui
                                                        .selectable_value(
                                                            &mut row.variant,
                                                            v.clone(),
                                                            v,
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                }
                                            });

                                            if theme::danger_button(ui, "×").clicked() {
                                                delete_idx = Some(idx);
                                            }
                                            ui.end_row();
                                        }
                                    });
                            });
                    });
                ui.add_space(10.0);
            }
        });

    if let Some(idx) = delete_idx {
        if idx < pages.len() {
            pages.remove(idx);
            changed = true;
        }
    }

    changed
}
