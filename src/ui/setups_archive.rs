use crate::models::{PaperConfig, Setup};
use crate::ui::theme;
use chrono::{Local, NaiveDate};
use eframe::egui::{self, Margin, RichText, Rounding, Stroke};
use std::collections::HashSet;

#[derive(Default)]
pub struct ArchiveState {
    pub search: String,
    pub paper_filter: String, // "ALL" or prefix
    pub time_window: usize,   // 0: ALL, 1: ACTIVE, 2: 7d, 3: 14d, 4: 30d, 5: Older
    pub sort_order: usize,    // 0: Date Newest, 1: Date Oldest, 2: Pages High->Low, 3: Pages Low->High
    pub inspect_setup: Option<Setup>,
}

pub enum ArchiveAction {
    None,
    LoadIntoEditor(Setup),
    Delete(String),
}

fn is_active_setup(s: &Setup, today: NaiveDate) -> bool {
    let Ok(d) = NaiveDate::parse_from_str(&s.date, "%Y-%m-%d") else {
        return false;
    };
    let tomorrow = today + chrono::Duration::days(1);
    let is_sunday_paper = matches!(
        s.paper_code.trim().to_ascii_lowercase().as_str(),
        "suo" | "sil" | "vrm"
    );
    d == today || d == tomorrow || (is_sunday_paper && d > today)
}

pub fn show_setups_archive(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    state: &mut ArchiveState,
    setups: &[Setup],
    papers: &[PaperConfig],
) -> ArchiveAction {
    let mut action = ArchiveAction::None;
    if state.paper_filter.is_empty() {
        state.paper_filter = "ALL".to_string();
    }

    let today = Local::now().date_naive();
    let total = setups.len();
    let active_count = setups.iter().filter(|s| is_active_setup(s, today)).count();
    let older_count = total.saturating_sub(active_count);
    let unique_pubs: HashSet<String> = setups
        .iter()
        .map(|s| s.paper_code.trim().to_ascii_lowercase())
        .collect();

    theme::section_title(
        ui,
        "All Setups History & Archive",
        "Search, filter, inspect and reload any saved daily or Sunday setup.",
    );

    // KPI Summary Cards
    ui.columns(4, |cols| {
        let cards = [
            ("TOTAL SETUPS", total.to_string(), theme::ACCENT_CYAN),
            ("ACTIVE IN DESK", active_count.to_string(), theme::ACCENT_GREEN),
            ("OLDER ARCHIVE", older_count.to_string(), theme::ACCENT_GOLD),
            ("PUBLICATIONS", unique_pubs.len().to_string(), theme::ACCENT_PURPLE),
        ];
        for (i, (label, val, col)) in cards.iter().enumerate() {
            theme::card_frame().show(&mut cols[i], |ui| {
                ui.label(RichText::new(*label).color(theme::TEXT_MUTED).size(11.0).strong());
                ui.add_space(4.0);
                ui.label(RichText::new(val).color(*col).size(26.0).strong());
            });
        }
    });

    ui.add_space(10.0);

    // Filter Toolbar
    theme::subtle_panel_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.search)
                    .desired_width(240.0)
                    .hint_text("Search date, paper, layout..."),
            );

            egui::ComboBox::from_id_source("archive_paper_filter")
                .selected_text(if state.paper_filter == "ALL" {
                    "All Publications".to_string()
                } else {
                    state.paper_filter.to_uppercase()
                })
                .width(150.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.paper_filter, "ALL".to_string(), "All Publications");
                    for p in papers {
                        let code = p.prefix.trim().to_ascii_lowercase();
                        ui.selectable_value(
                            &mut state.paper_filter,
                            code.clone(),
                            format!("{} ({})", p.name, code.to_uppercase()),
                        );
                    }
                });

            let windows = [
                "All Dates",
                "Active Only",
                "Past 7 Days",
                "Past 14 Days",
                "Past 30 Days",
                "Older Archive",
            ];
            egui::ComboBox::from_id_source("archive_window")
                .selected_text(windows[state.time_window.min(5)])
                .width(135.0)
                .show_ui(ui, |ui| {
                    for (i, w) in windows.iter().enumerate() {
                        ui.selectable_value(&mut state.time_window, i, *w);
                    }
                });

            let sorts = [
                "Date Newest",
                "Date Oldest",
                "Pages High → Low",
                "Pages Low → High",
            ];
            egui::ComboBox::from_id_source("archive_sort")
                .selected_text(sorts[state.sort_order.min(3)])
                .width(145.0)
                .show_ui(ui, |ui| {
                    for (i, s) in sorts.iter().enumerate() {
                        ui.selectable_value(&mut state.sort_order, i, *s);
                    }
                });
        });
    });

    ui.add_space(10.0);

    let q = state.search.trim().to_lowercase();
    let mut filtered: Vec<&Setup> = setups
        .iter()
        .filter(|s| {
            if state.paper_filter != "ALL"
                && !s.paper_code.trim().eq_ignore_ascii_case(&state.paper_filter)
            {
                return false;
            }
            if !q.is_empty() {
                let hay = format!("{} {} {}", s.date, s.paper_code, s.layout_name).to_lowercase();
                if !hay.contains(&q) {
                    return false;
                }
            }
            let d_opt = NaiveDate::parse_from_str(&s.date, "%Y-%m-%d").ok();
            match state.time_window {
                1 => is_active_setup(s, today),
                2 => d_opt.map(|d| (today - d).num_days() <= 7 && d <= today).unwrap_or(false),
                3 => d_opt.map(|d| (today - d).num_days() <= 14 && d <= today).unwrap_or(false),
                4 => d_opt.map(|d| (today - d).num_days() <= 30 && d <= today).unwrap_or(false),
                5 => !is_active_setup(s, today),
                _ => true,
            }
        })
        .collect();

    match state.sort_order {
        1 => filtered.sort_by(|a, b| a.date.cmp(&b.date)),
        2 => filtered.sort_by(|a, b| b.total_pages.cmp(&a.total_pages)),
        3 => filtered.sort_by(|a, b| a.total_pages.cmp(&b.total_pages)),
        _ => filtered.sort_by(|a, b| b.date.cmp(&a.date)),
    }

    if filtered.is_empty() {
        theme::card_frame().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.label(RichText::new("No setups match your filters.").color(theme::TEXT_MUTED));
                ui.add_space(20.0);
            });
        });
    } else {
        egui::ScrollArea::vertical()
            .id_source("archive_cards_scroll")
            .show(ui, |ui| {
                for s in filtered {
                    egui::Frame::none()
                        .fill(theme::BG_CARD)
                        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                        .rounding(Rounding::same(theme::RADIUS_MD))
                        .inner_margin(Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                theme::pill_badge(
                                    ui,
                                    &s.paper_code.to_uppercase(),
                                    theme::ACCENT_CYAN,
                                );
                                ui.label(RichText::new(&s.date).strong().size(14.5));
                                theme::pill_badge(
                                    ui,
                                    &format!("{} Pages", s.total_pages),
                                    theme::ACCENT_GOLD,
                                );
                                if is_active_setup(s, today) {
                                    theme::pill_badge(ui, "Active", theme::ACCENT_GREEN);
                                }
                                ui.label(
                                    RichText::new(&s.layout_name)
                                        .color(theme::TEXT_MUTED)
                                        .small(),
                                );

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if theme::danger_button(ui, "Delete").clicked() {
                                            action = ArchiveAction::Delete(s.id.clone());
                                        }
                                        if theme::secondary_button(ui, "Inspect").clicked() {
                                            state.inspect_setup = Some(s.clone());
                                        }
                                        if theme::primary_button(ui, "Load into Editor").clicked() {
                                            action = ArchiveAction::LoadIntoEditor(s.clone());
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(8.0);
                }
            });
    }

    // Inspect Modal
    if let Some(setup) = state.inspect_setup.clone() {
        let mut open = true;
        egui::Window::new(format!(
            "Inspect Setup — {} ({})",
            setup.paper_code.to_uppercase(),
            setup.date
        ))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(egui::vec2(620.0, 420.0))
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                theme::pill_badge(ui, &format!("{} Pages", setup.total_pages), theme::ACCENT_GOLD);
                ui.label(RichText::new(&setup.layout_name).color(theme::TEXT_MUTED));
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .id_source("inspect_setup_scroll")
                .show(ui, |ui| {
                    egui::Grid::new("inspect_table_grid")
                        .num_columns(5)
                        .spacing([20.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label(RichText::new("#").color(theme::TEXT_MUTED).small().strong());
                            ui.label(RichText::new("PAGE").color(theme::TEXT_MUTED).small().strong());
                            ui.label(RichText::new("SECTION").color(theme::TEXT_MUTED).small().strong());
                            ui.label(RichText::new("VARIANT").color(theme::TEXT_MUTED).small().strong());
                            ui.label(RichText::new("GROUP").color(theme::TEXT_MUTED).small().strong());
                            ui.end_row();
                            for (i, p) in setup.pages_config.iter().enumerate() {
                                ui.label(format!("{:02}", i + 1));
                                ui.label(RichText::new(&p.page).strong());
                                ui.label(&p.section);
                                ui.label(&p.variant);
                                theme::pill_badge(ui, &p.group, theme::group_color(&p.group));
                                ui.end_row();
                            }
                        });
                });
        });
        if !open {
            state.inspect_setup = None;
        }
    }

    action
}
