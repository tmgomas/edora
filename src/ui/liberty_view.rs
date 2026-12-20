use crate::liberty::http_client::{fetch_liberty_pages, LibertyPageEntry};
use crate::liberty::runner::{
    detect_daily_news_false_cover, resolve_liberty_indd_path, run_liberty_import,
    ymd_to_dd_mm_yyyy, LibertyEvent, LibertyImportJob, LibertyReport,
};
use crate::models::PaperConfig;
use crate::ui::theme;
use chrono::{Duration, Local};
use eframe::egui::{self, Margin, RichText, Rounding, Stroke};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

pub struct LibertyViewState {
    pub selected_paper_id: Option<String>,
    pub date_ymd: String,
    pub start_page: u32,
    pub end_page: u32,
    pub false_cover: bool,
    pub chain_senthuram: bool,
    pub fetched_pages: Vec<LibertyPageEntry>,
    pub fetch_status: String,
    pub running: bool,
    pub progress_current: usize,
    pub progress_total: usize,
    pub current_page: u32,
    pub logs: Vec<String>,
    pub cancel_flag: Arc<AtomicBool>,
    pub rx: Option<Receiver<LibertyEvent>>,
    pub last_report: Option<LibertyReport>,
}

impl Default for LibertyViewState {
    fn default() -> Self {
        let tomorrow = (Local::now().date_naive() + Duration::days(1))
            .format("%Y-%m-%d")
            .to_string();
        Self {
            selected_paper_id: None,
            date_ymd: tomorrow,
            start_page: 1,
            end_page: 24,
            false_cover: false,
            chain_senthuram: true,
            fetched_pages: Vec::new(),
            fetch_status: String::new(),
            running: false,
            progress_current: 0,
            progress_total: 0,
            current_page: 0,
            logs: Vec::new(),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            rx: None,
            last_report: None,
        }
    }
}

impl LibertyViewState {
    pub fn start_import(&mut self, paper: PaperConfig, senthuram: Option<PaperConfig>, pages: Vec<u32>) {
        if self.running || pages.is_empty() {
            return;
        }
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.running = true;
        self.progress_current = 0;
        self.progress_total = pages.len();
        self.current_page = pages[0];
        self.last_report = None;
        self.logs.clear();

        let job = LibertyImportJob {
            paper,
            senthuram_paper: senthuram,
            date_ymd: self.date_ymd.clone(),
            pages,
            false_cover: self.false_cover,
            chain_senthuram: self.chain_senthuram,
        };
        let cancel = self.cancel_flag.clone();
        thread::spawn(move || run_liberty_import(job, cancel, tx));
    }

    pub fn poll_worker(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(evt) = rx.try_recv() {
                match evt {
                    LibertyEvent::Log(line) => self.logs.push(line),
                    LibertyEvent::Progress {
                        current,
                        total,
                        page,
                    } => {
                        self.progress_current = current;
                        self.progress_total = total;
                        self.current_page = page;
                    }
                    LibertyEvent::Done(report) => {
                        self.running = false;
                        self.logs.push(format!(
                            "Finished — Imported: {} | Failed: {}{}",
                            report.imported.len(),
                            report.failed.len(),
                            if report.aborted { " (Aborted)" } else { "" }
                        ));
                        self.last_report = Some(report);
                        self.rx = None;
                        break;
                    }
                }
            }
        }
    }
}

pub fn show_liberty_view(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    state: &mut LibertyViewState,
    papers: &[PaperConfig],
) {
    state.poll_worker();
    if state.running {
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }

    let liberty_papers: Vec<&PaperConfig> = papers
        .iter()
        .filter(|p| p.liberty_config.enabled)
        .collect();
    let pool: Vec<&PaperConfig> = if liberty_papers.is_empty() {
        papers.iter().collect()
    } else {
        liberty_papers
    };

    if pool.is_empty() {
        theme::card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("No publications configured. Add publications in Settings & Layouts.")
                    .color(theme::TEXT_MUTED),
            );
        });
        return;
    }

    if state.selected_paper_id.is_none()
        || !pool
            .iter()
            .any(|p| Some(p.id.as_str()) == state.selected_paper_id.as_deref())
    {
        state.selected_paper_id = Some(pool[0].id.clone());
    }

    let paper = (*pool
        .iter()
        .find(|p| Some(p.id.as_str()) == state.selected_paper_id.as_deref())
        .unwrap())
    .clone();
    let senthuram = papers
        .iter()
        .find(|p| p.prefix.trim().eq_ignore_ascii_case("sen"))
        .cloned();

    ui.horizontal(|ui| {
        theme::section_title(
            ui,
            "Liberty Get Page Importer",
            "Native Win32 InDesign + Liberty automation — press F4 anytime to focus, ESC to emergency abort.",
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            theme::pill_badge(ui, "Hotkey: F4", theme::ACCENT_CYAN);
            theme::pill_badge(ui, "Abort: ESC", theme::ACCENT_PINK);
        });
    });

    ui.add_space(6.0);

    // 2-Column Layout
    egui::SidePanel::left("liberty_controls_panel")
        .resizable(true)
        .default_width(330.0)
        .min_width(290.0)
        .frame(theme::card_frame())
        .show_inside(ui, |ui| {
            ui.label(
                RichText::new("IMPORT PARAMETERS")
                    .color(theme::TEXT_MUTED)
                    .size(11.0)
                    .strong(),
            );
            ui.add_space(8.0);

            ui.label(RichText::new("Publication").color(theme::TEXT_SECONDARY).small());
            ui.add_enabled_ui(!state.running, |ui| {
                egui::ComboBox::from_id_source("liberty_paper_combo")
                    .selected_text(format!(
                        "{} ({})",
                        paper.name, paper.liberty_config.edition_str
                    ))
                    .width(ui.available_width() - 4.0)
                    .show_ui(ui, |ui| {
                        for p in &pool {
                            let lbl = format!("{} ({})", p.name, p.liberty_config.edition_str);
                            if ui
                                .selectable_label(
                                    state.selected_paper_id.as_deref() == Some(p.id.as_str()),
                                    lbl,
                                )
                                .clicked()
                            {
                                state.selected_paper_id = Some(p.id.clone());
                                state.fetched_pages.clear();
                                state.fetch_status.clear();
                            }
                        }
                    });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Date (YYYY-MM-DD)").color(theme::TEXT_SECONDARY).small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("Liberty: {}", ymd_to_dd_mm_yyyy(&state.date_ymd)))
                            .color(theme::ACCENT_CYAN)
                            .small(),
                    );
                });
            });
            ui.add_enabled_ui(!state.running, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.date_ymd).desired_width(f32::INFINITY),
                );
            });

            ui.add_space(10.0);
            ui.columns(2, |cols| {
                cols[0].label(RichText::new("Start Page").color(theme::TEXT_SECONDARY).small());
                cols[0].add_enabled_ui(!state.running, |ui| {
                    ui.add(egui::DragValue::new(&mut state.start_page).clamp_range(1..=200));
                });
                cols[1].label(RichText::new("End Page").color(theme::TEXT_SECONDARY).small());
                cols[1].add_enabled_ui(!state.running, |ui| {
                    ui.add(egui::DragValue::new(&mut state.end_page).clamp_range(1..=200));
                });
            });

            ui.add_space(10.0);
            if paper.prefix.trim().eq_ignore_ascii_case("cdn") {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!state.running, |ui| {
                        ui.checkbox(&mut state.false_cover, "False Cover (111 & 112)");
                    });
                    if theme::secondary_button(ui, "Auto-Detect").clicked() && !state.running {
                        state.false_cover =
                            detect_daily_news_false_cover(&paper.liberty_config, &state.date_ymd);
                        state.fetch_status = if state.false_cover {
                            "False Cover (111/112) detected!".to_string()
                        } else {
                            "No False Cover detected.".to_string()
                        };
                    }
                });
            }

            if paper.liberty_config.chain_senthuram {
                ui.add_enabled_ui(!state.running, |ui| {
                    ui.checkbox(
                        &mut state.chain_senthuram,
                        "Chain Senthuram (Pages 1–16) after VRMMain",
                    );
                });
            }

            ui.add_space(10.0);
            if theme::secondary_button(ui, "Fetch Liberty List (192.168.11.45)").clicked()
                && !state.running
            {
                let ddmm = ymd_to_dd_mm_yyyy(&state.date_ymd);
                match fetch_liberty_pages(&paper.liberty_config, &ddmm) {
                    Ok(list) => {
                        state.fetch_status = format!(
                            "Fetched {} pages from {}:{}",
                            list.len(),
                            paper.liberty_config.server_ip,
                            paper.liberty_config.server_port
                        );
                        if paper.prefix.trim().eq_ignore_ascii_case("cdn")
                            && list.iter().any(|e| e.page_num == Some(111))
                        {
                            state.false_cover = true;
                        }
                        state.fetched_pages = list;
                    }
                    Err(e) => {
                        state.fetch_status = format!("Liberty fetch error: {}", e);
                    }
                }
            }

            if !state.fetch_status.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&state.fetch_status)
                        .color(theme::ACCENT_CYAN)
                        .small(),
                );
            }

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(10.0);

            if !state.running {
                let s = state.start_page.min(state.end_page);
                let e = state.end_page.max(state.start_page);
                let pages: Vec<u32> = (s..=e).collect();
                if ui
                    .add_sized(
                        [ui.available_width(), 38.0],
                        egui::Button::new(
                            RichText::new(format!("Start Liberty Import ({} pages)", pages.len()))
                                .color(theme::BG_BASE)
                                .size(13.5)
                                .strong(),
                        )
                        .fill(theme::ACCENT_CYAN)
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(theme::RADIUS_SM)),
                    )
                    .clicked()
                {
                    state.start_import(paper.clone(), senthuram.clone(), pages);
                }
            } else {
                if ui
                    .add_sized(
                        [ui.available_width(), 38.0],
                        egui::Button::new(
                            RichText::new("STOP / ABORT IMPORT (ESC)")
                                .color(theme::TEXT_PRIMARY)
                                .size(13.0)
                                .strong(),
                        )
                        .fill(theme::ACCENT_PINK)
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(theme::RADIUS_SM)),
                    )
                    .clicked()
                {
                    state.cancel_flag.store(true, Ordering::Relaxed);
                }
            }

            if let Some(report) = state.last_report.clone() {
                if !report.failed.is_empty() && !state.running {
                    ui.add_space(8.0);
                    if ui
                        .add_sized(
                            [ui.available_width(), 34.0],
                            egui::Button::new(
                                RichText::new(format!(
                                    "Retry Failed Pages Only ({})",
                                    report.failed.len()
                                ))
                                .color(theme::ACCENT_GOLD)
                                .strong(),
                            )
                            .fill(theme::BG_ELEVATED)
                            .stroke(Stroke::new(1.0, theme::ACCENT_GOLD))
                            .rounding(Rounding::same(theme::RADIUS_SM)),
                        )
                        .clicked()
                    {
                        state.start_import(paper.clone(), senthuram.clone(), report.failed);
                    }
                }
            }
        });

    // Right Column: Disk Pre-Check & Live Console
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(theme::BG_BASE).inner_margin(Margin {
            left: 14.0,
            right: 0.0,
            top: 0.0,
            bottom: 0.0,
        }))
        .show_inside(ui, |ui| {
            // Progress Card
            theme::card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Live Import Progress").size(15.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if state.running {
                            theme::pill_badge(
                                ui,
                                &format!("Importing Pg {:02}", state.current_page),
                                theme::ACCENT_CYAN,
                            );
                        } else if let Some(rep) = &state.last_report {
                            theme::pill_badge(
                                ui,
                                &format!("Imported: {}", rep.imported.len()),
                                theme::ACCENT_GREEN,
                            );
                            if !rep.failed.is_empty() {
                                theme::pill_badge(
                                    ui,
                                    &format!("Failed: {}", rep.failed.len()),
                                    theme::ACCENT_PINK,
                                );
                            }
                        } else {
                            theme::pill_badge(ui, "Idle", theme::TEXT_MUTED);
                        }
                    });
                });
                ui.add_space(8.0);
                let frac = if state.progress_total > 0 {
                    state.progress_current as f32 / state.progress_total as f32
                } else {
                    0.0
                };
                ui.add(egui::ProgressBar::new(frac).show_percentage());
            });

            ui.add_space(12.0);

            // Pre-flight disk check strip
            let s = state.start_page.min(state.end_page);
            let e = state.end_page.max(state.start_page).min(s + 80);
            let existing_count = (s..=e)
                .filter(|&pg| resolve_liberty_indd_path(&paper.liberty_config, &state.date_ymd, pg).exists())
                .count();
            let total_range = (e - s + 1) as usize;

            theme::toolbar_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Disk Pre-Check:").color(theme::TEXT_MUTED).small());
                    theme::pill_badge(
                        ui,
                        &format!("{}/{} .indd files found", existing_count, total_range),
                        if existing_count == total_range {
                            theme::ACCENT_GREEN
                        } else {
                            theme::ACCENT_GOLD
                        },
                    );
                    ui.label(
                        RichText::new(format!("Base: {}", paper.liberty_config.base_path))
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                });
            });

            ui.add_space(12.0);

            // Live Console Log
            theme::card_frame().show(ui, |ui| {
                ui.label(RichText::new("Console Log").size(13.5).strong());
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .id_source("liberty_console_scroll")
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if state.logs.is_empty() {
                            ui.label(
                                RichText::new(
                                    "Ready. Open Adobe InDesign, verify your page range, and click 'Start Liberty Import'.",
                                )
                                .color(theme::TEXT_MUTED)
                                .small(),
                            );
                        } else {
                            for line in &state.logs {
                                let col = if line.contains('❌') || line.contains("ABORTED") {
                                    theme::ACCENT_PINK
                                } else if line.contains('✅') {
                                    theme::ACCENT_GREEN
                                } else if line.contains('⚠') {
                                    theme::ACCENT_GOLD
                                } else {
                                    theme::TEXT_SECONDARY
                                };
                                ui.label(RichText::new(line).color(col).monospace().size(12.0));
                            }
                        }
                    });
            });
        });
}
