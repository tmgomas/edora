use crate::core::volume::calculate_volume_issue;
use crate::engine::{
    designcraft::run_designcraft_export, indesign::run_indesign_export, ExportEvent, ExportJob,
    ExportReport, ExportTarget,
};
use crate::models::{ExportConfig, PaperConfig, Setup};
use crate::ui::theme;
use eframe::egui::{self, RichText, Rounding, Stroke};
use std::collections::BTreeSet;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Debug, Clone)]
pub struct LibertyChainRequest {
    pub paper_id: String,
    pub date_ymd: String,
    pub pages: Vec<u32>,
}

pub struct ExportModalState {
    pub open: bool,
    pub target: ExportTarget,
    pub paper: Option<PaperConfig>,
    pub setup: Option<Setup>,
    pub selected: Vec<bool>,
    pub auto_run_liberty: bool,
    pub pending_liberty_chain: Option<LibertyChainRequest>,
    pub running: bool,
    pub progress_current: usize,
    pub progress_total: usize,
    pub progress_msg: String,
    pub rx: Option<Receiver<ExportEvent>>,
    pub report: Option<ExportReport>,
}

impl Default for ExportModalState {
    fn default() -> Self {
        Self {
            open: false,
            target: ExportTarget::InDesignCC,
            paper: None,
            setup: None,
            selected: Vec::new(),
            auto_run_liberty: false,
            pending_liberty_chain: None,
            running: false,
            progress_current: 0,
            progress_total: 0,
            progress_msg: String::new(),
            rx: None,
            report: None,
        }
    }
}

impl ExportModalState {
    pub fn open_for(&mut self, paper: PaperConfig, setup: Setup) {
        self.target = ExportTarget::default_for_paper(&paper);
        self.selected = vec![true; setup.pages_config.len()];
        self.auto_run_liberty = false;
        self.pending_liberty_chain = None;
        self.paper = Some(paper);
        self.setup = Some(setup);
        self.running = false;
        self.progress_current = 0;
        self.progress_total = 0;
        self.progress_msg.clear();
        self.rx = None;
        self.report = None;
        self.open = true;
    }

    pub fn poll_worker(&mut self) -> Option<LibertyChainRequest> {
        let mut chain_now = None;
        if let Some(rx) = &self.rx {
            while let Ok(evt) = rx.try_recv() {
                match evt {
                    ExportEvent::Progress {
                        current,
                        total,
                        message,
                    } => {
                        self.progress_current = current;
                        self.progress_total = total;
                        self.progress_msg = message;
                    }
                    ExportEvent::Done(report) => {
                        self.running = false;
                        self.progress_msg = "Completed.".to_string();
                        if report.created_count > 0 && self.auto_run_liberty {
                            chain_now = self.pending_liberty_chain.take();
                        }
                        self.report = Some(report);
                        self.rx = None;
                        break;
                    }
                }
            }
        }
        chain_now
    }
}

pub fn show_export_modal(
    ctx: &egui::Context,
    state: &mut ExportModalState,
    global_export_config: &ExportConfig,
    designcraft_dir: &str,
) -> Option<LibertyChainRequest> {
    if !state.open {
        return None;
    }

    let chained = state.poll_worker();
    if state.running {
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }

    let (Some(paper), Some(setup)) = (state.paper.clone(), state.setup.clone()) else {
        state.open = false;
        return chained;
    };

    let mut open = state.open;
    egui::Window::new(format!(
        "Generate Pages — {} ({})",
        paper.name, setup.date
    ))
    .open(&mut open)
    .collapsible(false)
    .resizable(false)
    .fixed_size(egui::vec2(720.0, 540.0))
    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
    .show(ctx, |ui| {
        ui.set_width(700.0);
        ui.set_max_width(700.0);
        // Target App Selector
        theme::subtle_panel_frame().show(ui, |ui| {
            ui.label(
                RichText::new("TARGET APPLICATION")
                    .color(theme::ACCENT_CYAN)
                    .size(11.0)
                    .strong(),
            );
            ui.horizontal(|ui| {
                for t in [
                    ExportTarget::DesignCraft,
                    ExportTarget::InDesignCS6,
                    ExportTarget::InDesignCC,
                ] {
                    ui.add_enabled_ui(!state.running, |ui| {
                        ui.radio_value(&mut state.target, t, t.label());
                    });
                }
            });
        });

        ui.add_space(8.0);

        let mut clear_report = false;
        if let Some(report) = &state.report {
            theme::card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Generation Complete").size(16.0).strong());
                    theme::pill_badge(
                        ui,
                        &format!("Created: {}", report.created_count),
                        theme::ACCENT_GREEN,
                    );
                    if !report.missing_templates.is_empty() {
                        theme::pill_badge(
                            ui,
                            &format!("Missing: {}", report.missing_templates.len()),
                            theme::ACCENT_GOLD,
                        );
                    }
                    if !report.errors.is_empty() {
                        theme::pill_badge(
                            ui,
                            &format!("Errors: {}", report.errors.len()),
                            theme::ACCENT_PINK,
                        );
                    }
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Output: {}", report.output_dir.display()))
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                    if theme::primary_button(ui, "Open Folder in Explorer").clicked() {
                        let _ = Command::new("explorer.exe")
                            .arg(&report.output_dir)
                            .spawn();
                    }
                });

                if !report.missing_templates.is_empty() || !report.errors.is_empty() {
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .show(ui, |ui| {
                            if !report.missing_templates.is_empty() {
                                ui.label(
                                    RichText::new("Missing Templates:")
                                        .color(theme::ACCENT_GOLD)
                                        .strong(),
                                );
                                for m in &report.missing_templates {
                                    ui.label(RichText::new(format!("• {}", m)).small());
                                }
                                ui.add_space(6.0);
                            }
                            if !report.errors.is_empty() {
                                ui.label(
                                    RichText::new("Errors:")
                                        .color(theme::ACCENT_PINK)
                                        .strong(),
                                );
                                for e in &report.errors {
                                    ui.label(RichText::new(format!("• {}", e)).small());
                                }
                            }
                        });
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if theme::secondary_button(ui, "Back to Selection").clicked() {
                        clear_report = true;
                    }
                    if theme::secondary_button(ui, "Close").clicked() {
                        state.open = false;
                    }
                });
            });
            if clear_report {
                state.report = None;
            }
            return;
        }

        if state.running {
            theme::card_frame().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(18.0);
                    ui.add(egui::Spinner::new().size(42.0).color(theme::ACCENT_CYAN));
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new("Generating Pages in Background...")
                            .size(18.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Page {} of {}  •  {}",
                            state.progress_current,
                            state.progress_total,
                            state.target.label()
                        ))
                        .color(theme::ACCENT_CYAN)
                        .size(13.0)
                        .strong(),
                    );
                    ui.add_space(14.0);
                });

                let frac = if state.progress_total > 0 {
                    state.progress_current as f32 / state.progress_total as f32
                } else {
                    0.0
                };
                ui.add(
                    egui::ProgressBar::new(frac)
                        .show_percentage()
                        .animate(true)
                        .desired_height(22.0),
                );

                ui.add_space(10.0);
                theme::toolbar_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        theme::pill_badge(ui, "LIVE", theme::ACCENT_GREEN);
                        ui.label(
                            RichText::new(&state.progress_msg)
                                .color(theme::TEXT_SECONDARY)
                                .monospace()
                                .size(12.0),
                        );
                    });
                });

                ui.add_space(14.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Running silently in background — no popup windows will interrupt your work.")
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                });
                ui.add_space(10.0);
            });
            return;
        }

        // Page Selection controls
        let selected_count = state.selected.iter().filter(|&&b| b).count();
        ui.horizontal(|ui| {
            if theme::secondary_button(ui, "Select All").clicked() {
                state.selected.fill(true);
            }
            if theme::secondary_button(ui, "Deselect All").clicked() {
                state.selected.fill(false);
            }
            ui.add_space(8.0);
            theme::pill_badge(
                ui,
                &format!("{} / {} selected", selected_count, setup.pages_config.len()),
                theme::ACCENT_CYAN,
            );
        });

        // Section Quick Select Chips
        let groups: BTreeSet<String> = setup
            .pages_config
            .iter()
            .map(|p| {
                if p.group.trim().is_empty() {
                    "Main".to_string()
                } else {
                    p.group.clone()
                }
            })
            .collect();
        if !groups.is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Groups:").color(theme::TEXT_MUTED).small());
                for g in &groups {
                    let all_on = setup
                        .pages_config
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.group == *g)
                        .all(|(i, _)| state.selected.get(i).copied().unwrap_or(false));
                    let col = theme::group_color(g);
                    let btn = egui::Button::new(
                        RichText::new(g)
                            .color(if all_on { theme::BG_BASE } else { col })
                            .size(11.5)
                            .strong(),
                    )
                    .fill(if all_on { col } else { theme::BG_ELEVATED })
                    .rounding(Rounding::same(theme::RADIUS_SM));
                    if ui.add(btn).clicked() {
                        for (i, p) in setup.pages_config.iter().enumerate() {
                            if p.group == *g {
                                if let Some(slot) = state.selected.get_mut(i) {
                                    *slot = !all_on;
                                }
                            }
                        }
                    }
                }
            });
        }

        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .id_source("export_pages_grid_scroll")
            .max_height(265.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("export_pages_4col_grid")
                    .num_columns(4)
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        for (i, p) in setup.pages_config.iter().enumerate() {
                            let sel = state.selected.get(i).copied().unwrap_or(false);
                            let stroke = if sel {
                                Stroke::new(1.5, theme::ACCENT_CYAN)
                            } else {
                                Stroke::new(1.0, theme::BORDER_SUBTLE)
                            };
                            let bg = if sel {
                                theme::BG_ELEVATED
                            } else {
                                theme::BG_PANEL
                            };
                            egui::Frame::none()
                                .fill(bg)
                                .stroke(stroke)
                                .rounding(Rounding::same(theme::RADIUS_SM))
                                .inner_margin(egui::Margin::same(8.0))
                                .show(ui, |ui| {
                                    ui.set_width(148.0);
                                    ui.set_min_height(42.0);
                                    ui.vertical(|ui| {
                                        if let Some(slot) = state.selected.get_mut(i) {
                                            ui.checkbox(
                                                slot,
                                                RichText::new(format!("Pg {}", p.page)).strong(),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(format!("{} / {}", p.section, p.variant))
                                                .color(theme::TEXT_MUTED)
                                                .size(10.5),
                                        );
                                    });
                                });
                            if i % 4 == 3 {
                                ui.end_row();
                            }
                        }
                    });
            });

        ui.add_space(10.0);
        if paper.liberty_config.enabled && state.target != ExportTarget::DesignCraft {
            ui.checkbox(
                &mut state.auto_run_liberty,
                "Auto-run Liberty Get Page after InDesign finishes",
            );
            ui.add_space(4.0);
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_run = selected_count > 0;
                ui.add_enabled_ui(can_run, |ui| {
                    if theme::primary_button(
                        ui,
                        &format!("Start Generation ({} pages)", selected_count),
                    )
                    .clicked()
                    {
                        let selected_indices: Vec<usize> = state
                            .selected
                            .iter()
                            .enumerate()
                            .filter_map(|(i, &b)| if b { Some(i) } else { None })
                            .collect();
                        let liberty_pages: Vec<u32> = selected_indices
                            .iter()
                            .filter_map(|&i| setup.pages_config.get(i))
                            .filter_map(|p| p.page.trim().parse::<u32>().ok())
                            .collect();
                        state.pending_liberty_chain = if state.auto_run_liberty && !liberty_pages.is_empty() {
                            Some(LibertyChainRequest {
                                paper_id: paper.id.clone(),
                                date_ymd: setup.date.clone(),
                                pages: liberty_pages,
                            })
                        } else {
                            None
                        };
                        let calc = calculate_volume_issue(
                            &paper.prefix,
                            &setup.date,
                            &paper.volume_config,
                            &paper.skip_dates,
                        );
                        let (vol, iss) = calc
                            .map(|r| (r.volume, r.issue))
                            .unwrap_or((paper.volume_config.base_volume, paper.volume_config.base_issue));
                        let exp_cfg = if paper.export_config.use_override {
                            let mut merged = paper.export_config.clone();
                            if merged.custom_replacements.is_empty() {
                                merged.custom_replacements =
                                    global_export_config.custom_replacements.clone();
                            } else {
                                for g in &global_export_config.custom_replacements {
                                    if !merged
                                        .custom_replacements
                                        .iter()
                                        .any(|p| p.tag.trim().eq_ignore_ascii_case(g.tag.trim()))
                                    {
                                        merged.custom_replacements.push(g.clone());
                                    }
                                }
                            }
                            merged
                        } else {
                            global_export_config.clone()
                        };

                        let job = ExportJob {
                            target: state.target,
                            paper: paper.clone(),
                            setup: setup.clone(),
                            selected_indices,
                            export_config: exp_cfg,
                            volume: vol,
                            issue: iss,
                            designcraft_dir: designcraft_dir.to_string(),
                        };

                        let (tx, rx) = mpsc::channel();
                        state.rx = Some(rx);
                        state.running = true;
                        state.progress_current = 0;
                        state.progress_total = job.selected_indices.len();
                        state.progress_msg = "Starting worker thread...".to_string();

                        thread::spawn(move || match job.target {
                            ExportTarget::DesignCraft => run_designcraft_export(job, &tx),
                            ExportTarget::InDesignCS6 | ExportTarget::InDesignCC => {
                                run_indesign_export(job, &tx)
                            }
                        });
                    }
                });
                if theme::secondary_button(ui, "Cancel").clicked() {
                    state.open = false;
                }
            });
        });
    });

    if !open {
        state.open = false;
    }

    chained
}
