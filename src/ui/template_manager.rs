use crate::core::numbering::get_next_page_number;
use crate::core::variants::get_default_variant_for_page;
use crate::core::volume::calculate_volume_issue;
use crate::models::{AppLocalConfig, LayoutTemplate, PageConfig, PaperConfig, Setup};
use crate::ui::bulk_add_modal::{show_bulk_add_modal, BulkAddAction, BulkAddModalState};
use crate::ui::logos::LogoCache;
use crate::ui::matrix_widget::{show_page_matrix, BulkAssignState};
use crate::ui::theme;
use chrono::{Datelike, Duration, Local, NaiveDate, Weekday};
use eframe::egui::{self, Color32, Margin, RichText, Rounding, Stroke};
use std::path::Path;
use uuid::Uuid;

pub struct TemplateManagerState {
    pub date: String,
    pub calendar_open: bool,
    pub calendar_year: i32,
    pub calendar_month: u32,
    pub selected_paper_id: Option<String>,
    pub selected_layout_name: String,
    pub vol_override: Option<i32>,
    pub issue_override: Option<i32>,
    pub pages: Vec<PageConfig>,
    pub bulk_assign: BulkAssignState,
    pub bulk_modal: BulkAddModalState,
    pub show_right_panel: bool,
}

impl TemplateManagerState {
    pub fn new(local_config: &AppLocalConfig) -> Self {
        let today = Local::now().date_naive();
        Self {
            date: today.format("%Y-%m-%d").to_string(),
            calendar_open: false,
            calendar_year: today.year(),
            calendar_month: today.month(),
            selected_paper_id: None,
            selected_layout_name: "-- Custom / Blank --".to_string(),
            vol_override: None,
            issue_override: None,
            pages: Vec::new(),
            bulk_assign: BulkAssignState::default(),
            bulk_modal: BulkAddModalState::from_defaults(&local_config.bulk_add_defaults),
            show_right_panel: true,
        }
    }

    /// Loads saved setup for `(date, paper)` if found; otherwise auto-loads the paper's first Standard Layout.
    pub fn auto_load_for_paper(
        &mut self,
        paper: &PaperConfig,
        layouts: &[LayoutTemplate],
        setups: &[Setup],
    ) {
        if let Some(existing) = setups.iter().find(|s| {
            s.date.trim() == self.date.trim()
                && s.paper_code.trim().eq_ignore_ascii_case(paper.prefix.trim())
        }) {
            self.selected_layout_name = existing.layout_name.clone();
            self.pages = existing.pages_config.clone();
            return;
        }
        if let Some(first_layout) = layouts.iter().find(|l| l.paper_id == paper.id) {
            self.selected_layout_name = first_layout.layout_name.clone();
            self.pages = first_layout.pages_config.clone();
        } else {
            self.selected_layout_name = "-- Custom / Blank --".to_string();
            self.pages.clear();
        }
    }
}

pub enum TemplateManagerAction {
    None,
    SaveSetup(Setup),
    DeleteSetup(String),
    LoadSetup(Setup),
    OpenArchive,
    OpenExport(Setup),
    Notify(String),
}

fn is_sunday_paper(prefix: &str) -> bool {
    matches!(
        prefix.trim().to_ascii_lowercase().as_str(),
        "suo" | "sil" | "vrm"
    )
}

fn active_setup_badge(setup: &Setup) -> Option<(u8, &'static str, Color32)> {
    let today = Local::now().date_naive();
    let tomorrow = today + Duration::days(1);
    let d = NaiveDate::parse_from_str(&setup.date, "%Y-%m-%d").ok()?;

    if d == tomorrow {
        return Some((0, "Tomorrow", theme::ACCENT_CYAN));
    }
    if d == today {
        return Some((1, "Today", theme::ACCENT_GREEN));
    }
    if is_sunday_paper(&setup.paper_code) && d > today && d.weekday() == Weekday::Sun {
        return Some((2, "Upcoming Sun", theme::ACCENT_GOLD));
    }
    None
}

/// Orders publications into the exact 2-column layout requested:
/// Row 1: Daily News (cdn)   | Sunday Observer (suo)
/// Row 2: Dinamina (din)     | Silumina (sil)
/// Row 3: Thinakaran (tkn)   | Varamanjari (vrm)
/// Row 4+: Remaining papers (ras, sen, etc.)
fn ordered_publications<'a>(papers: &'a [PaperConfig]) -> Vec<&'a PaperConfig> {
    let priority = ["cdn", "suo", "din", "sil", "tkn", "vrm"];
    let mut ordered = Vec::with_capacity(papers.len());
    for code in priority {
        if let Some(p) = papers
            .iter()
            .find(|p| p.prefix.trim().eq_ignore_ascii_case(code))
        {
            ordered.push(p);
        }
    }
    for p in papers {
        if !ordered.iter().any(|x| x.id == p.id) {
            ordered.push(p);
        }
    }
    ordered
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let next = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap();
    (next - first).num_days() as u32
}

fn next_sunday(from: NaiveDate) -> NaiveDate {
    let mut d = from;
    while d.weekday() != Weekday::Sun {
        d += Duration::days(1);
    }
    d
}

pub fn show_template_manager(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    state: &mut TemplateManagerState,
    papers: &[PaperConfig],
    layouts: &[LayoutTemplate],
    setups: &[Setup],
    local_config: &mut AppLocalConfig,
    config_path: &Path,
    logo_cache: &mut LogoCache,
) -> TemplateManagerAction {
    let mut action = TemplateManagerAction::None;

    if papers.is_empty() {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme::BG_BASE).inner_margin(Margin::same(24.0)))
            .show_inside(ui, |ui| {
                theme::card_frame().show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(24.0);
                        ui.label(
                            RichText::new("Welcome to Edora")
                                .size(20.0)
                                .strong()
                                .color(theme::ACCENT_CYAN),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("No publications configured yet. Open Settings (Gear icon) → + New Paper.")
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(24.0);
                    });
                });
            });
        return action;
    }

    let ordered_papers = ordered_publications(papers);
    if state.selected_paper_id.is_none()
        || !papers
            .iter()
            .any(|p| Some(p.id.as_str()) == state.selected_paper_id.as_deref())
    {
        let first = ordered_papers[0];
        state.selected_paper_id = Some(first.id.clone());
        state.auto_load_for_paper(first, layouts, setups);
    }

    let paper = papers
        .iter()
        .find(|p| Some(p.id.as_str()) == state.selected_paper_id.as_deref())
        .unwrap()
        .clone();

    let build_setup = |st: &TemplateManagerState| -> Setup {
        Setup {
            id: Uuid::new_v4().to_string(),
            date: st.date.trim().to_string(),
            paper_code: paper.prefix.trim().to_ascii_lowercase(),
            layout_name: st.selected_layout_name.clone(),
            pages_config: st.pages.clone(),
            total_pages: st.pages.len() as i32,
            created_at: String::new(),
            updated_at: String::new(),
        }
    };

    // =========================================================================
    // LEFT PANEL: Publication Logo Grid, Date Selector, Vol/Issue, Layout & Add
    // =========================================================================
    egui::SidePanel::left("tm_left_controls")
        .resizable(true)
        .default_width(276.0)
        .min_width(248.0)
        .max_width(330.0)
        .frame(theme::subtle_panel_frame())
        .show_inside(ui, |ui| {
            // Pinned bottom CTA buttons
            egui::TopBottomPanel::bottom("tm_left_ctas")
                .frame(egui::Frame::none().inner_margin(Margin {
                    left: 0.0,
                    right: 0.0,
                    top: 10.0,
                    bottom: 0.0,
                }))
                .show_inside(ui, |ui| {
                    if ui
                        .add_sized(
                            [ui.available_width(), 36.0],
                            egui::Button::new(
                                RichText::new("Save Setup to DB")
                                    .color(Color32::WHITE)
                                    .size(13.0)
                                    .strong(),
                            )
                            .fill(theme::ACCENT_BLUE_DEEP)
                            .stroke(Stroke::new(1.0, theme::ACCENT_CYAN))
                            .rounding(Rounding::same(theme::RADIUS_SM)),
                        )
                        .clicked()
                    {
                        action = TemplateManagerAction::SaveSetup(build_setup(state));
                    }

                    ui.add_space(6.0);
                    if ui
                        .add_sized(
                            [ui.available_width(), 36.0],
                            egui::Button::new(
                                RichText::new("Create in InDesign / DesignCraft")
                                    .color(theme::TEXT_PRIMARY)
                                    .size(12.5)
                                    .strong(),
                            )
                            .fill(theme::BG_CARD)
                            .stroke(Stroke::new(1.0, theme::ACCENT_CYAN))
                            .rounding(Rounding::same(theme::RADIUS_SM)),
                        )
                        .clicked()
                    {
                        action = TemplateManagerAction::OpenExport(build_setup(state));
                    }
                });

            egui::ScrollArea::vertical()
                .id_source("tm_left_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // 1. Ordered 2-Column Publication Logo Grid (Daily | Sunday)
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("DAILY")
                                .color(theme::TEXT_MUTED)
                                .size(10.0)
                                .strong(),
                        );
                        ui.add_space((ui.available_width() / 2.0 - 28.0).max(10.0));
                        ui.label(
                            RichText::new("SUNDAY")
                                .color(theme::TEXT_MUTED)
                                .size(10.0)
                                .strong(),
                        );
                    });
                    ui.add_space(4.0);

                    let mut clicked_paper_id: Option<String> = None;
                    egui::Grid::new("tm_pub_logo_grid")
                        .num_columns(2)
                        .spacing([6.0, 6.0])
                        .show(ui, |ui| {
                            let card_w = ((ui.available_width() - 6.0) / 2.0).max(115.0);
                            for (i, p) in ordered_papers.iter().enumerate() {
                                let is_sel =
                                    state.selected_paper_id.as_deref() == Some(p.id.as_str());
                                let accent =
                                    theme::parse_hex_color(&p.logo_color, theme::ACCENT_CYAN);
                                let bg = if is_sel {
                                    Color32::from_rgba_unmultiplied(
                                        theme::ACCENT_CYAN.r(),
                                        theme::ACCENT_CYAN.g(),
                                        theme::ACCENT_CYAN.b(),
                                        38,
                                    )
                                } else {
                                    theme::BG_CARD
                                };
                                let border = if is_sel {
                                    Stroke::new(1.6, theme::ACCENT_CYAN)
                                } else {
                                    Stroke::new(1.0, theme::BORDER_SUBTLE)
                                };

                                let frame_resp = egui::Frame::none()
                                    .fill(bg)
                                    .stroke(border)
                                    .rounding(Rounding::same(theme::RADIUS_SM))
                                    .inner_margin(Margin::same(5.0))
                                    .show(ui, |ui| {
                                        ui.set_width(card_w - 12.0);
                                        ui.set_min_height(46.0);
                                        ui.vertical_centered(|ui| {
                                            if let Some(tex) = logo_cache.get_for_paper(ctx, p) {
                                                egui::Frame::none()
                                                    .fill(Color32::from_rgb(0xF5, 0xF7, 0xFB))
                                                    .rounding(Rounding::same(2.0))
                                                    .inner_margin(Margin::symmetric(4.0, 3.0))
                                                    .show(ui, |ui| {
                                                        let max_w = (card_w - 24.0).max(74.0);
                                                        let max_h = 28.0;
                                                        let sz = tex.size_vec2();
                                                        let scale = (max_w / sz.x)
                                                            .min(max_h / sz.y)
                                                            .min(1.0);
                                                        ui.add(
                                                            egui::Image::new(tex)
                                                                .fit_to_exact_size(sz * scale),
                                                        );
                                                    });
                                            } else {
                                                let txt_col = theme::parse_hex_color(
                                                    &p.logo_text_color,
                                                    Color32::WHITE,
                                                );
                                                egui::Frame::none()
                                                    .fill(accent)
                                                    .rounding(Rounding::same(2.0))
                                                    .inner_margin(Margin::symmetric(6.0, 5.0))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new(&p.name)
                                                                .color(txt_col)
                                                                .size(11.0)
                                                                .strong(),
                                                        );
                                                    });
                                            }
                                            ui.add_space(2.0);
                                            ui.label(
                                                RichText::new(p.prefix.to_uppercase())
                                                    .color(if is_sel {
                                                        theme::ACCENT_CYAN
                                                    } else {
                                                        theme::TEXT_MUTED
                                                    })
                                                    .size(9.5)
                                                    .strong(),
                                            );
                                        });
                                    });

                                let click = ui.interact(
                                    frame_resp.response.rect,
                                    ui.id().with(("pub_logo_card", &p.id)),
                                    egui::Sense::click(),
                                );
                                if click.clicked() {
                                    clicked_paper_id = Some(p.id.clone());
                                }
                                click.on_hover_text(format!(
                                    "{} ({})",
                                    p.name,
                                    p.prefix.to_uppercase()
                                ));

                                if i % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });

                    if let Some(new_pid) = clicked_paper_id {
                        if state.selected_paper_id.as_deref() != Some(new_pid.as_str()) {
                            state.selected_paper_id = Some(new_pid.clone());
                            state.vol_override = None;
                            state.issue_override = None;
                            if let Some(p) = papers.iter().find(|x| x.id == new_pid) {
                                state.auto_load_for_paper(p, layouts, setups);
                            }
                        }
                    }

                    ui.add_space(10.0);

                    // 2. Modern Publication Date Selector + Popup Calendar
                    egui::Frame::none()
                        .fill(theme::BG_CARD)
                        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                        .rounding(Rounding::same(theme::RADIUS_SM))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("PUBLICATION DATE")
                                        .color(theme::TEXT_MUTED)
                                        .size(10.0)
                                        .strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if let Ok(d) =
                                            NaiveDate::parse_from_str(state.date.trim(), "%Y-%m-%d")
                                        {
                                            ui.label(
                                                RichText::new(d.format("%a, %d %b").to_string())
                                                    .color(theme::ACCENT_CYAN)
                                                    .size(10.5)
                                                    .strong(),
                                            );
                                        }
                                    },
                                );
                            });
                            ui.add_space(5.0);

                            let mut date_changed = false;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if theme::secondary_button(ui, "◀").clicked() {
                                    if let Ok(d) =
                                        NaiveDate::parse_from_str(state.date.trim(), "%Y-%m-%d")
                                    {
                                        state.date =
                                            (d - Duration::days(1)).format("%Y-%m-%d").to_string();
                                        date_changed = true;
                                    }
                                }
                                let edit_w = (ui.available_width() - 78.0).max(100.0);
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut state.date)
                                            .desired_width(edit_w)
                                            .hint_text("YYYY-MM-DD"),
                                    )
                                    .changed()
                                {
                                    date_changed = true;
                                }
                                if theme::secondary_button(ui, "▶").clicked() {
                                    if let Ok(d) =
                                        NaiveDate::parse_from_str(state.date.trim(), "%Y-%m-%d")
                                    {
                                        state.date =
                                            (d + Duration::days(1)).format("%Y-%m-%d").to_string();
                                        date_changed = true;
                                    }
                                }
                                if theme::primary_button(ui, "Cal").clicked() {
                                    state.calendar_open = !state.calendar_open;
                                    if let Ok(d) =
                                        NaiveDate::parse_from_str(state.date.trim(), "%Y-%m-%d")
                                    {
                                        state.calendar_year = d.year();
                                        state.calendar_month = d.month();
                                    }
                                }
                            });

                            ui.add_space(5.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let today = Local::now().date_naive();
                                for (lbl, target) in [
                                    ("Today", today),
                                    ("Tomorrow", today + Duration::days(1)),
                                    ("Next Sun", next_sunday(today)),
                                ] {
                                    let tstr = target.format("%Y-%m-%d").to_string();
                                    let is_cur = state.date == tstr;
                                    let btn = egui::Button::new(
                                        RichText::new(lbl)
                                            .size(10.5)
                                            .color(if is_cur {
                                                Color32::WHITE
                                            } else {
                                                theme::TEXT_SECONDARY
                                            }),
                                    )
                                    .fill(if is_cur {
                                        theme::ACCENT_BLUE_DEEP
                                    } else {
                                        theme::BG_ELEVATED
                                    })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if is_cur {
                                            theme::ACCENT_CYAN
                                        } else {
                                            theme::BORDER_SUBTLE
                                        },
                                    ))
                                    .rounding(Rounding::same(theme::RADIUS_SM));
                                    if ui.add(btn).clicked() {
                                        state.date = tstr;
                                        date_changed = true;
                                    }
                                }
                            });

                            // Inline expandable calendar grid
                            if state.calendar_open {
                                ui.add_space(6.0);
                                ui.separator();
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if ui.small_button("◀").clicked() {
                                        if state.calendar_month == 1 {
                                            state.calendar_month = 12;
                                            state.calendar_year -= 1;
                                        } else {
                                            state.calendar_month -= 1;
                                        }
                                    }
                                    let mname = NaiveDate::from_ymd_opt(
                                        state.calendar_year,
                                        state.calendar_month,
                                        1,
                                    )
                                    .map(|d| d.format("%B %Y").to_string())
                                    .unwrap_or_default();
                                    ui.with_layout(
                                        egui::Layout::centered_and_justified(
                                            egui::Direction::LeftToRight,
                                        ),
                                        |ui| {
                                            ui.label(RichText::new(mname).strong().size(11.5));
                                        },
                                    );
                                    if ui.small_button("▶").clicked() {
                                        if state.calendar_month == 12 {
                                            state.calendar_month = 1;
                                            state.calendar_year += 1;
                                        } else {
                                            state.calendar_month += 1;
                                        }
                                    }
                                });

                                let first = NaiveDate::from_ymd_opt(
                                    state.calendar_year,
                                    state.calendar_month,
                                    1,
                                )
                                .unwrap();
                                let start_col = first.weekday().num_days_from_sunday() as usize;
                                let total_days =
                                    days_in_month(state.calendar_year, state.calendar_month);
                                let sel_date =
                                    NaiveDate::parse_from_str(state.date.trim(), "%Y-%m-%d").ok();

                                egui::Grid::new("tm_inline_calendar")
                                    .num_columns(7)
                                    .spacing([2.0, 2.0])
                                    .show(ui, |ui| {
                                        for h in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] {
                                            ui.label(
                                                RichText::new(h)
                                                    .size(10.0)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                        }
                                        ui.end_row();
                                        let mut col = 0usize;
                                        for _ in 0..start_col {
                                            ui.label("");
                                            col += 1;
                                        }
                                        for day in 1..=total_days {
                                            let d = NaiveDate::from_ymd_opt(
                                                state.calendar_year,
                                                state.calendar_month,
                                                day,
                                            )
                                            .unwrap();
                                            let is_sel = sel_date == Some(d);
                                            let btn = egui::Button::new(
                                                RichText::new(format!("{:2}", day))
                                                    .size(10.5)
                                                    .color(if is_sel {
                                                        Color32::WHITE
                                                    } else if d.weekday() == Weekday::Sun {
                                                        theme::ACCENT_GOLD
                                                    } else {
                                                        theme::TEXT_PRIMARY
                                                    }),
                                            )
                                            .fill(if is_sel {
                                                theme::ACCENT_CYAN
                                            } else {
                                                theme::BG_ELEVATED
                                            })
                                            .stroke(Stroke::NONE)
                                            .rounding(Rounding::same(2.0));
                                            if ui.add_sized([28.0, 22.0], btn).clicked() {
                                                state.date = d.format("%Y-%m-%d").to_string();
                                                state.calendar_open = false;
                                                date_changed = true;
                                            }
                                            col += 1;
                                            if col == 7 {
                                                ui.end_row();
                                                col = 0;
                                            }
                                        }
                                    });
                            }

                            if date_changed {
                                state.vol_override = None;
                                state.issue_override = None;
                                state.auto_load_for_paper(&paper, layouts, setups);
                            }
                        });

                    ui.add_space(8.0);

                    // 3. Modern Vol & Issue KPI Tiles
                    let calc = calculate_volume_issue(
                        &paper.prefix,
                        &state.date,
                        &paper.volume_config,
                        &paper.skip_dates,
                    );
                    if let Some(res) = calc {
                        if let Some(banner) = res.skip_banner {
                            let bg = Color32::from_rgba_unmultiplied(
                                theme::ACCENT_GOLD.r(),
                                theme::ACCENT_GOLD.g(),
                                theme::ACCENT_GOLD.b(),
                                28,
                            );
                            egui::Frame::none()
                                .fill(bg)
                                .stroke(Stroke::new(1.0, theme::ACCENT_GOLD))
                                .rounding(Rounding::same(theme::RADIUS_SM))
                                .inner_margin(Margin::symmetric(8.0, 5.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!("⚠  {}", banner))
                                            .color(theme::ACCENT_GOLD)
                                            .size(11.0)
                                            .strong(),
                                    );
                                });
                            ui.add_space(6.0);
                        }

                        let mut vol = state.vol_override.unwrap_or(res.volume);
                        let mut iss = state.issue_override.unwrap_or(res.issue);
                        ui.columns(2, |cols| {
                            egui::Frame::none()
                                .fill(theme::BG_CARD)
                                .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                                .rounding(Rounding::same(theme::RADIUS_SM))
                                .inner_margin(Margin::symmetric(10.0, 8.0))
                                .show(&mut cols[0], |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("VOLUME")
                                                .color(theme::TEXT_MUTED)
                                                .size(9.5)
                                                .strong(),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let tag = if state.vol_override.is_some() {
                                                    "EDIT"
                                                } else {
                                                    "AUTO"
                                                };
                                                ui.label(
                                                    RichText::new(tag)
                                                        .color(theme::ACCENT_CYAN)
                                                        .size(9.0)
                                                        .strong(),
                                                );
                                            },
                                        );
                                    });
                                    if ui
                                        .add(egui::DragValue::new(&mut vol).speed(0.5))
                                        .changed()
                                    {
                                        state.vol_override = Some(vol);
                                    }
                                });
                            egui::Frame::none()
                                .fill(theme::BG_CARD)
                                .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                                .rounding(Rounding::same(theme::RADIUS_SM))
                                .inner_margin(Margin::symmetric(10.0, 8.0))
                                .show(&mut cols[1], |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("ISSUE")
                                                .color(theme::TEXT_MUTED)
                                                .size(9.5)
                                                .strong(),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let tag = if state.issue_override.is_some() {
                                                    "EDIT"
                                                } else {
                                                    "AUTO"
                                                };
                                                ui.label(
                                                    RichText::new(tag)
                                                        .color(theme::ACCENT_CYAN)
                                                        .size(9.0)
                                                        .strong(),
                                                );
                                            },
                                        );
                                    });
                                    if ui
                                        .add(egui::DragValue::new(&mut iss).speed(0.5))
                                        .changed()
                                    {
                                        state.issue_override = Some(iss);
                                    }
                                });
                        });
                    }

                    ui.add_space(8.0);

                    // 4. Modern Standard Layout & Quick Page Add Card
                    egui::Frame::none()
                        .fill(theme::BG_CARD)
                        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                        .rounding(Rounding::same(theme::RADIUS_SM))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("STANDARD LAYOUT")
                                    .color(theme::TEXT_MUTED)
                                    .size(10.0)
                                    .strong(),
                            );
                            ui.add_space(4.0);

                            let paper_layouts: Vec<&LayoutTemplate> =
                                layouts.iter().filter(|l| l.paper_id == paper.id).collect();
                            egui::ComboBox::from_id_source("tm_layout_apply")
                                .selected_text(&state.selected_layout_name)
                                .width(ui.available_width() - 4.0)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            state.selected_layout_name == "-- Custom / Blank --",
                                            "-- Custom / Blank --",
                                        )
                                        .clicked()
                                    {
                                        state.selected_layout_name =
                                            "-- Custom / Blank --".to_string();
                                        state.pages.clear();
                                    }
                                    for l in &paper_layouts {
                                        let label = format!(
                                            "{} ({}p)",
                                            l.layout_name,
                                            l.pages_config.len()
                                        );
                                        if ui
                                            .selectable_label(
                                                state.selected_layout_name == l.layout_name,
                                                label,
                                            )
                                            .clicked()
                                        {
                                            state.selected_layout_name = l.layout_name.clone();
                                            state.pages = l.pages_config.clone();
                                            action = TemplateManagerAction::Notify(format!(
                                                "Applied '{}' ({}p)",
                                                l.layout_name,
                                                l.pages_config.len()
                                            ));
                                        }
                                    }
                                });

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("QUICK PAGE ADD")
                                    .color(theme::TEXT_MUTED)
                                    .size(10.0)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                for n in [1usize, 4, 8] {
                                    if theme::secondary_button(ui, &format!("+{}", n)).clicked() {
                                        let sec = paper
                                            .sections
                                            .first()
                                            .cloned()
                                            .unwrap_or_else(|| "News".to_string());
                                        let grp = state
                                            .pages
                                            .last()
                                            .map(|p| p.group.clone())
                                            .unwrap_or_else(|| "Main".to_string());
                                        let vars = paper
                                            .variant_map
                                            .get(&sec)
                                            .cloned()
                                            .unwrap_or_default();
                                        for _ in 0..n {
                                            let pg = get_next_page_number(&state.pages, &grp);
                                            let var = get_default_variant_for_page(&pg, &vars, false);
                                            state.pages.push(PageConfig {
                                                page: pg,
                                                section: sec.clone(),
                                                variant: var,
                                                group: grp.clone(),
                                            });
                                        }
                                    }
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Bulk Add...")
                                                .color(theme::ACCENT_CYAN)
                                                .strong(),
                                        )
                                        .fill(theme::BG_ELEVATED)
                                        .stroke(Stroke::new(1.0, theme::ACCENT_CYAN))
                                        .rounding(Rounding::same(theme::RADIUS_SM)),
                                    )
                                    .clicked()
                                {
                                    state.bulk_modal.open = true;
                                }
                            });
                        });
                });
        });

    // =========================================================================
    // RIGHT PANEL: Active Setups in DB (Collapsible)
    // =========================================================================
    if state.show_right_panel {
        egui::SidePanel::right("tm_right_setups")
            .resizable(true)
            .default_width(230.0)
            .min_width(195.0)
            .max_width(285.0)
            .frame(theme::subtle_panel_frame())
            .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ACTIVE SETUPS")
                        .color(theme::TEXT_MUTED)
                        .size(10.5)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("Archive ({}) →", setups.len()))
                                    .color(theme::ACCENT_CYAN)
                                    .size(11.0),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        action = TemplateManagerAction::OpenArchive;
                    }
                });
            });
            ui.add_space(8.0);

            let mut active: Vec<(&Setup, u8, &'static str, Color32)> = setups
                .iter()
                .filter_map(|s| active_setup_badge(s).map(|(prio, lbl, col)| (s, prio, lbl, col)))
                .collect();
            active.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.date.cmp(&b.0.date)));

            if active.is_empty() {
                theme::card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new("No active setups for Today, Tomorrow or Upcoming Sunday.")
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                });
            } else {
                egui::ScrollArea::vertical()
                    .id_source("tm_active_setups_scroll")
                    .show(ui, |ui| {
                        for (s, prio, badge, col) in active {
                            let is_today = prio == 1;
                            egui::Frame::none()
                                .fill(theme::BG_CARD)
                                .stroke(Stroke::new(
                                    1.0,
                                    if is_today {
                                        theme::ACCENT_CYAN
                                    } else {
                                        theme::BORDER_SUBTLE
                                    },
                                ))
                                .rounding(Rounding::same(theme::RADIUS_SM))
                                .inner_margin(Margin::same(10.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        theme::pill_badge(ui, badge, col);
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                theme::pill_badge(
                                                    ui,
                                                    &format!("{}p", s.total_pages),
                                                    theme::TEXT_SECONDARY,
                                                );
                                            },
                                        );
                                    });
                                    ui.add_space(5.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{}  •  {}",
                                                s.paper_code.to_uppercase(),
                                                s.date
                                            ))
                                            .size(13.0)
                                            .strong(),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("×")
                                                                .color(theme::TEXT_MUTED)
                                                                .small(),
                                                        )
                                                        .frame(false),
                                                    )
                                                    .clicked()
                                                {
                                                    action = TemplateManagerAction::DeleteSetup(
                                                        s.id.clone(),
                                                    );
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(7.0);
                                    ui.columns(2, |cols| {
                                        let load_btn = if is_today {
                                            egui::Button::new(
                                                RichText::new("Load")
                                                    .color(Color32::WHITE)
                                                    .strong(),
                                            )
                                            .fill(theme::ACCENT_BLUE_DEEP)
                                            .stroke(Stroke::new(1.0, theme::ACCENT_CYAN))
                                            .rounding(Rounding::same(theme::RADIUS_SM))
                                        } else {
                                            egui::Button::new(
                                                RichText::new("Load").color(theme::TEXT_PRIMARY),
                                            )
                                            .fill(theme::BG_ELEVATED)
                                            .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                                            .rounding(Rounding::same(theme::RADIUS_SM))
                                        };
                                        if cols[0]
                                            .add_sized([cols[0].available_width(), 26.0], load_btn)
                                            .clicked()
                                        {
                                            action = TemplateManagerAction::LoadSetup(s.clone());
                                        }
                                        let exp_btn = egui::Button::new(
                                            RichText::new("Export").color(theme::TEXT_PRIMARY),
                                        )
                                        .fill(theme::BG_ELEVATED)
                                        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                                        .rounding(Rounding::same(theme::RADIUS_SM));
                                        if cols[1]
                                            .add_sized([cols[1].available_width(), 26.0], exp_btn)
                                            .clicked()
                                        {
                                            action = TemplateManagerAction::OpenExport(s.clone());
                                        }
                                    });
                                });
                            ui.add_space(8.0);
                        }
                    });
            }
        });
    }

    // =========================================================================
    // CENTER PANEL: Modern Page Configuration Matrix
    // =========================================================================
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(theme::BG_BASE)
                .inner_margin(Margin::same(14.0)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}  —  {}", paper.name, state.date))
                        .size(19.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                if state.selected_layout_name != "-- Custom / Blank --" {
                    theme::pill_badge(ui, &state.selected_layout_name, theme::ACCENT_CYAN);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let toggle_lbl = if state.show_right_panel {
                        "Hide Setups ⟩"
                    } else {
                        "⟨ Active Setups"
                    };
                    if theme::secondary_button(ui, toggle_lbl).clicked() {
                        state.show_right_panel = !state.show_right_panel;
                    }
                    theme::pill_badge(
                        ui,
                        &format!("{} Pages", state.pages.len()),
                        theme::ACCENT_GOLD,
                    );
                });
            });
            ui.add_space(10.0);
            show_page_matrix(
                ui,
                "template_manager",
                &mut state.pages,
                &paper,
                &mut state.bulk_assign,
            );
        });

    // Bulk Add Modal
    match show_bulk_add_modal(
        ctx,
        &mut state.bulk_modal,
        &mut state.pages,
        &paper,
        local_config,
        config_path,
    ) {
        BulkAddAction::None => {}
        BulkAddAction::Added(n) => {
            action = TemplateManagerAction::Notify(format!("Added {} pages.", n));
        }
        BulkAddAction::SavedDefaults => {
            action = TemplateManagerAction::Notify(
                "Saved Bulk-Add defaults to config.json.".to_string(),
            );
        }
    }

    action
}
