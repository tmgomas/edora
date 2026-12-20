use crate::core::numbering::get_next_page_number;
use crate::core::variants::get_default_variant_for_page;
use crate::core::volume::calculate_volume_issue;
use crate::models::{AppLocalConfig, LayoutTemplate, PageConfig, PaperConfig, Setup};
use crate::ui::bulk_add_modal::{show_bulk_add_modal, BulkAddAction, BulkAddModalState};
use crate::ui::logos::LogoCache;
use crate::ui::matrix_widget::{show_page_matrix, BulkAssignState};
use crate::ui::theme;
use chrono::{Datelike, Local, NaiveDate, Weekday};
use eframe::egui::{self, Color32, Margin, RichText, Rounding, Stroke};
use std::path::Path;
use uuid::Uuid;

pub struct TemplateManagerState {
    pub date: String,
    pub selected_paper_id: Option<String>,
    pub selected_layout_name: String,
    pub vol_override: Option<i32>,
    pub issue_override: Option<i32>,
    pub pages: Vec<PageConfig>,
    pub bulk_assign: BulkAssignState,
    pub bulk_modal: BulkAddModalState,
}

impl TemplateManagerState {
    pub fn new(local_config: &AppLocalConfig) -> Self {
        Self {
            date: Local::now().format("%Y-%m-%d").to_string(),
            selected_paper_id: None,
            selected_layout_name: "-- Custom / Blank --".to_string(),
            vol_override: None,
            issue_override: None,
            pages: Vec::new(),
            bulk_assign: BulkAssignState::default(),
            bulk_modal: BulkAddModalState::from_defaults(&local_config.bulk_add_defaults),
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
    let tomorrow = today + chrono::Duration::days(1);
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
            .frame(egui::Frame::none().fill(theme::BG_BASE).inner_margin(Margin::same(28.0)))
            .show_inside(ui, |ui| {
                theme::card_frame().show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(28.0);
                        ui.label(
                            RichText::new("Welcome to Edora")
                                .size(22.0)
                                .strong()
                                .color(theme::ACCENT_CYAN),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("No publications configured yet. Go to Settings & Layouts → + New Paper to get started.")
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(28.0);
                    });
                });
            });
        return action;
    }

    if state.selected_paper_id.is_none()
        || !papers
            .iter()
            .any(|p| Some(p.id.as_str()) == state.selected_paper_id.as_deref())
    {
        state.selected_paper_id = Some(papers[0].id.clone());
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

    // Left Panel: Daily Setup Controls + Pinned Bottom CTAs
    egui::SidePanel::left("tm_left_controls")
        .resizable(true)
        .default_width(290.0)
        .min_width(260.0)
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
                            [ui.available_width(), 38.0],
                            egui::Button::new(
                                RichText::new("Save Setup to DB")
                                    .color(theme::BG_BASE)
                                    .size(13.5)
                                    .strong(),
                            )
                            .fill(theme::ACCENT_CYAN)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(9.0)),
                        )
                        .clicked()
                    {
                        action = TemplateManagerAction::SaveSetup(build_setup(state));
                    }

                    ui.add_space(8.0);
                    if ui
                        .add_sized(
                            [ui.available_width(), 38.0],
                            egui::Button::new(
                                RichText::new("Create in InDesign / DesignCraft")
                                    .color(theme::TEXT_PRIMARY)
                                    .size(12.5)
                                    .strong(),
                            )
                            .fill(theme::BG_CARD)
                            .stroke(Stroke::new(1.2, theme::ACCENT_CYAN))
                            .rounding(Rounding::same(9.0)),
                        )
                        .clicked()
                    {
                        action = TemplateManagerAction::OpenExport(build_setup(state));
                    }
                });

            egui::ScrollArea::vertical()
                .id_source("tm_left_scroll")
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("SELECT PUBLICATION")
                            .color(theme::TEXT_MUTED)
                            .size(11.0)
                            .strong(),
                    );
                    ui.add_space(6.0);

                    // 2-Column Clickable Publication Logo Grid (No Dropdown!)
                    let mut clicked_paper_id: Option<String> = None;
                    egui::Grid::new("tm_pub_logo_grid")
                        .num_columns(2)
                        .spacing([8.0, 8.0])
                        .show(ui, |ui| {
                            let card_w = ((ui.available_width() - 8.0) / 2.0).max(112.0);
                            for (i, p) in papers.iter().enumerate() {
                                let is_sel =
                                    state.selected_paper_id.as_deref() == Some(p.id.as_str());
                                let accent = theme::parse_hex_color(&p.logo_color, theme::ACCENT_CYAN);
                                let bg = if is_sel {
                                    Color32::from_rgba_unmultiplied(
                                        theme::ACCENT_CYAN.r(),
                                        theme::ACCENT_CYAN.g(),
                                        theme::ACCENT_CYAN.b(),
                                        34,
                                    )
                                } else {
                                    theme::BG_CARD
                                };
                                let border = if is_sel {
                                    Stroke::new(1.8, theme::ACCENT_CYAN)
                                } else {
                                    Stroke::new(1.0, theme::BORDER_SUBTLE)
                                };

                                let frame_resp = egui::Frame::none()
                                    .fill(bg)
                                    .stroke(border)
                                    .rounding(Rounding::same(8.0))
                                    .inner_margin(Margin::same(6.0))
                                    .show(ui, |ui| {
                                        ui.set_width(card_w - 14.0);
                                        ui.set_min_height(50.0);
                                        ui.vertical_centered(|ui| {
                                            if let Some(tex) = logo_cache.get_for_paper(ctx, p) {
                                                // Clean frosted light container so masthead colors pop
                                                egui::Frame::none()
                                                    .fill(Color32::from_rgb(0xF5, 0xF7, 0xFB))
                                                    .rounding(Rounding::same(5.0))
                                                    .inner_margin(Margin::symmetric(5.0, 3.0))
                                                    .show(ui, |ui| {
                                                        let max_w = (card_w - 28.0).max(70.0);
                                                        let max_h = 30.0;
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
                                                // Styled masthead pill for papers without SVG yet
                                                let txt_col = theme::parse_hex_color(
                                                    &p.logo_text_color,
                                                    Color32::WHITE,
                                                );
                                                egui::Frame::none()
                                                    .fill(accent)
                                                    .rounding(Rounding::same(5.0))
                                                    .inner_margin(Margin::symmetric(6.0, 6.0))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new(&p.name)
                                                                .color(txt_col)
                                                                .size(11.5)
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
                                                    .size(10.0)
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
                                click.on_hover_text(format!("{} ({})", p.name, p.prefix.to_uppercase()));

                                if i % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });

                    if let Some(new_pid) = clicked_paper_id {
                        if state.selected_paper_id.as_deref() != Some(new_pid.as_str()) {
                            state.selected_paper_id = Some(new_pid);
                            state.vol_override = None;
                            state.issue_override = None;
                            state.selected_layout_name = "-- Custom / Blank --".to_string();
                        }
                    }

                    ui.add_space(10.0);
                    ui.label(RichText::new("Publication Date").color(theme::TEXT_SECONDARY).small());
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut state.date)
                                .desired_width(f32::INFINITY)
                                .hint_text("YYYY-MM-DD"),
                        )
                        .changed()
                    {
                        state.vol_override = None;
                        state.issue_override = None;
                    }

                    ui.add_space(10.0);

                    // Compact side-by-side Vol / Issue metric boxes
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
                                32,
                            );
                            egui::Frame::none()
                                .fill(bg)
                                .stroke(Stroke::new(1.0, theme::ACCENT_GOLD))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(10.0, 6.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!("⚠  {}", banner))
                                            .color(theme::ACCENT_GOLD)
                                            .size(11.5)
                                            .strong(),
                                    );
                                });
                            ui.add_space(8.0);
                        }

                        let mut vol = state.vol_override.unwrap_or(res.volume);
                        let mut iss = state.issue_override.unwrap_or(res.issue);
                        ui.columns(2, |cols| {
                            egui::Frame::none()
                                .fill(theme::BG_CARD)
                                .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(10.0, 7.0))
                                .show(&mut cols[0], |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("Vol:").color(theme::TEXT_MUTED).small());
                                        if ui.add(egui::DragValue::new(&mut vol)).changed() {
                                            state.vol_override = Some(vol);
                                        }
                                    });
                                });
                            egui::Frame::none()
                                .fill(theme::BG_CARD)
                                .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(10.0, 7.0))
                                .show(&mut cols[1], |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("Issue:").color(theme::TEXT_MUTED).small());
                                        if ui.add(egui::DragValue::new(&mut iss)).changed() {
                                            state.issue_override = Some(iss);
                                        }
                                    });
                                });
                        });
                    }

                    ui.add_space(12.0);
                    ui.label(RichText::new("Standard Layout").color(theme::TEXT_SECONDARY).small());
                    let paper_layouts: Vec<&LayoutTemplate> = layouts
                        .iter()
                        .filter(|l| l.paper_id == paper.id)
                        .collect();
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
                                state.selected_layout_name = "-- Custom / Blank --".to_string();
                            }
                            for l in &paper_layouts {
                                let label = format!("{} ({}p)", l.layout_name, l.pages_config.len());
                                if ui
                                    .selectable_label(state.selected_layout_name == l.layout_name, label)
                                    .clicked()
                                {
                                    state.selected_layout_name = l.layout_name.clone();
                                    state.pages = l.pages_config.clone();
                                    action = TemplateManagerAction::Notify(format!(
                                        "Applied layout '{}' ({} pages).",
                                        l.layout_name,
                                        l.pages_config.len()
                                    ));
                                }
                            }
                        });

                    ui.add_space(14.0);
                    ui.label(RichText::new("Quick Page Add").color(theme::TEXT_SECONDARY).small());
                    ui.horizontal(|ui| {
                        for n in [1usize, 4] {
                            let label = if n == 1 { "+1 pg" } else { "+4 pgs" };
                            if theme::secondary_button(ui, label).clicked() {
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
                                let vars =
                                    paper.variant_map.get(&sec).cloned().unwrap_or_default();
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
                        if theme::secondary_button(ui, "Bulk Add...").clicked() {
                            state.bulk_modal.open = true;
                        }
                    });
                });
        });

    // Right Panel: Active Setups in DB
    egui::SidePanel::right("tm_right_setups")
        .resizable(true)
        .default_width(275.0)
        .min_width(240.0)
        .frame(theme::subtle_panel_frame())
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ACTIVE SETUPS")
                        .color(theme::TEXT_MUTED)
                        .size(11.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("All Setups ({}) →", setups.len()))
                                    .color(theme::ACCENT_CYAN)
                                    .size(11.5),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        action = TemplateManagerAction::OpenArchive;
                    }
                });
            });
            ui.add_space(10.0);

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
                                        Color32::from_rgba_unmultiplied(
                                            theme::ACCENT_CYAN.r(),
                                            theme::ACCENT_CYAN.g(),
                                            theme::ACCENT_CYAN.b(),
                                            90,
                                        )
                                    } else {
                                        theme::BORDER_SUBTLE
                                    },
                                ))
                                .rounding(Rounding::same(10.0))
                                .inner_margin(Margin::same(12.0))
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
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{}  •  {}",
                                                s.paper_code.to_uppercase(),
                                                s.date
                                            ))
                                            .size(13.5)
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
                                    ui.add_space(8.0);
                                    ui.columns(2, |cols| {
                                        let load_btn = if is_today {
                                            egui::Button::new(
                                                RichText::new("Load")
                                                    .color(theme::BG_BASE)
                                                    .strong(),
                                            )
                                            .fill(theme::ACCENT_CYAN)
                                            .stroke(Stroke::NONE)
                                            .rounding(Rounding::same(7.0))
                                        } else {
                                            egui::Button::new(
                                                RichText::new("Load").color(theme::TEXT_PRIMARY),
                                            )
                                            .fill(theme::BG_ELEVATED)
                                            .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                                            .rounding(Rounding::same(7.0))
                                        };
                                        if cols[0]
                                            .add_sized([cols[0].available_width(), 28.0], load_btn)
                                            .clicked()
                                        {
                                            action = TemplateManagerAction::LoadSetup(s.clone());
                                        }
                                        let exp_btn = egui::Button::new(
                                            RichText::new("Export").color(theme::TEXT_PRIMARY),
                                        )
                                        .fill(theme::BG_ELEVATED)
                                        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                                        .rounding(Rounding::same(7.0));
                                        if cols[1]
                                            .add_sized([cols[1].available_width(), 28.0], exp_btn)
                                            .clicked()
                                        {
                                            action = TemplateManagerAction::OpenExport(s.clone());
                                        }
                                    });
                                });
                            ui.add_space(10.0);
                        }
                    });
            }
        });

    // Center Panel: Page Configuration Matrix
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(theme::BG_BASE)
                .inner_margin(Margin::same(18.0)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}  —  {}", paper.name, state.date))
                        .size(21.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
