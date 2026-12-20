use crate::db::{self, Database};
use crate::liberty::hotkey::spawn_f4_hotkey_listener;
use crate::models::{AppLocalConfig, LayoutTemplate, PaperConfig, Setup, SystemSettings};
use crate::ui::export_modal::{show_export_modal, ExportModalState};
use crate::ui::liberty_view::{show_liberty_view, LibertyViewState};
use crate::ui::settings_view::{show_settings_view, SettingsViewState};
use crate::ui::setups_archive::{show_setups_archive, ArchiveAction, ArchiveState};
use crate::ui::template_manager::{
    show_template_manager, TemplateManagerAction, TemplateManagerState,
};
use crate::ui::theme;
use crate::updater::{
    check_latest_release, download_and_install_update, ReleaseInfo, UpdateEvent, CURRENT_VERSION,
};
use eframe::egui::{self, Margin, RichText, Rounding, Stroke};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    TemplateManager,
    LibertyImporter,
    AllSetupsArchive,
    Settings,
}

#[derive(Default)]
pub struct UpdateUiState {
    pub modal_open: bool,
    pub checking: bool,
    pub downloading: bool,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub available_release: Option<ReleaseInfo>,
    pub message: String,
    pub rx: Option<Receiver<UpdateEvent>>,
}

pub struct TemplateManagerApp {
    pub active_tab: ActiveTab,
    pub local_config: AppLocalConfig,
    pub config_path: PathBuf,
    pub db: Option<Database>,
    pub db_error: Option<String>,
    pub papers: Vec<PaperConfig>,
    pub setups: Vec<Setup>,
    pub layouts: Vec<LayoutTemplate>,
    pub system_settings: SystemSettings,
    pub tm_state: TemplateManagerState,
    pub liberty_state: LibertyViewState,
    pub archive_state: ArchiveState,
    pub settings_state: SettingsViewState,
    pub export_modal: ExportModalState,
    pub update_state: UpdateUiState,
    pub f4_triggered: Arc<AtomicBool>,
    pub status_message: String,
}

impl TemplateManagerApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let config_path = exe_dir.join("config.json");
        let local_config = AppLocalConfig::load_from(&config_path);

        let db_path = if PathBuf::from(&local_config.db_path).is_absolute() {
            PathBuf::from(&local_config.db_path)
        } else {
            exe_dir.join(&local_config.db_path)
        };

        let tm_state = TemplateManagerState::new(&local_config);
        let f4_triggered = Arc::new(AtomicBool::new(false));
        spawn_f4_hotkey_listener(f4_triggered.clone());

        let mut app = Self {
            active_tab: ActiveTab::TemplateManager,
            local_config,
            config_path,
            db: None,
            db_error: None,
            papers: Vec::new(),
            setups: Vec::new(),
            layouts: Vec::new(),
            system_settings: SystemSettings::default(),
            tm_state,
            liberty_state: LibertyViewState::default(),
            archive_state: ArchiveState::default(),
            settings_state: SettingsViewState::default(),
            export_modal: ExportModalState::default(),
            update_state: UpdateUiState::default(),
            f4_triggered,
            status_message: "Ready".to_string(),
        };

        match Database::open(&db_path) {
            Ok(database) => {
                app.papers = db::papers_repo::list_papers(&database.conn).unwrap_or_default();
                app.setups = db::setups_repo::list_all_setups(&database.conn).unwrap_or_default();
                app.system_settings =
                    db::settings_repo::load_system_settings(&database.conn).unwrap_or_default();
                if let Some(first) = app.papers.first() {
                    app.settings_state.selected_paper_id = Some(first.id.clone());
                    app.tm_state.selected_paper_id = Some(first.id.clone());
                }
                app.layouts.clear();
                for p in &app.papers {
                    if let Ok(mut ls) =
                        db::layouts_repo::list_layouts_for_paper(&database.conn, &p.id)
                    {
                        app.layouts.append(&mut ls);
                    }
                }
                app.status_message = format!("SQLite DB Connected • {}", db_path.display());
                app.db = Some(database);
            }
            Err(e) => {
                app.db_error = Some(e.to_string());
                app.status_message = format!("DB Error: {}", e);
            }
        }

        if app.local_config.auto_check_updates {
            app.start_update_check(false);
        }

        app
    }

    fn start_update_check(&mut self, open_modal: bool) {
        if self.update_state.checking || self.update_state.downloading {
            if open_modal {
                self.update_state.modal_open = true;
            }
            return;
        }
        let repo = self.local_config.github_repo.clone();
        let token = self.local_config.github_token.clone();
        let (tx, rx) = mpsc::channel();
        self.update_state.checking = true;
        self.update_state.rx = Some(rx);
        self.update_state.message = format!("Checking GitHub ({})...", repo);
        if open_modal {
            self.update_state.modal_open = true;
        }
        thread::spawn(move || {
            let res = check_latest_release(&repo, &token);
            let _ = tx.send(UpdateEvent::CheckResult(res));
        });
    }

    fn start_update_download(&mut self, release: ReleaseInfo) {
        if self.update_state.downloading {
            return;
        }
        let token = self.local_config.github_token.clone();
        let (tx, rx) = mpsc::channel();
        self.update_state.downloading = true;
        self.update_state.downloaded_bytes = 0;
        self.update_state.total_bytes = release.asset_size;
        self.update_state.rx = Some(rx);
        self.update_state.message = format!("Downloading {}...", release.asset_name);
        thread::spawn(move || {
            download_and_install_update(release, token, tx);
        });
    }

    fn poll_updater(&mut self, ctx: &egui::Context) {
        let mut clear_rx = false;
        if let Some(rx) = &self.update_state.rx {
            while let Ok(evt) = rx.try_recv() {
                match evt {
                    UpdateEvent::CheckResult(Ok(Some(rel))) => {
                        self.update_state.checking = false;
                        self.update_state.message = format!("New version v{} available!", rel.version);
                        self.status_message = format!("Update available: v{}", rel.version);
                        self.update_state.available_release = Some(rel);
                        clear_rx = true;
                    }
                    UpdateEvent::CheckResult(Ok(None)) => {
                        self.update_state.checking = false;
                        self.update_state.available_release = None;
                        self.update_state.message =
                            format!("You are up to date (v{}).", CURRENT_VERSION);
                        clear_rx = true;
                    }
                    UpdateEvent::CheckResult(Err(err)) => {
                        self.update_state.checking = false;
                        self.update_state.message = err;
                        clear_rx = true;
                    }
                    UpdateEvent::DownloadProgress { downloaded, total } => {
                        self.update_state.downloaded_bytes = downloaded;
                        self.update_state.total_bytes = total;
                    }
                    UpdateEvent::ReadyToRestart => {
                        self.update_state.downloading = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        std::process::exit(0);
                    }
                    UpdateEvent::Error(err) => {
                        self.update_state.downloading = false;
                        self.update_state.checking = false;
                        self.update_state.message = format!("Update failed: {}", err);
                        clear_rx = true;
                    }
                }
            }
        }
        if clear_rx {
            self.update_state.rx = None;
        }
    }

    fn load_setup_into_editor(&mut self, setup: Setup) {
        self.tm_state.date = setup.date.clone();
        self.tm_state.selected_layout_name = setup.layout_name.clone();
        self.tm_state.pages = setup.pages_config.clone();
        self.tm_state.vol_override = None;
        self.tm_state.issue_override = None;
        if let Some(p) = self
            .papers
            .iter()
            .find(|p| p.prefix.trim().eq_ignore_ascii_case(&setup.paper_code))
        {
            self.tm_state.selected_paper_id = Some(p.id.clone());
        }
        self.active_tab = ActiveTab::TemplateManager;
        self.status_message = format!(
            "Loaded setup {} ({}) into editor.",
            setup.paper_code.to_uppercase(),
            setup.date
        );
    }

    fn refresh_setups(&mut self) {
        if let Some(d) = self.db.as_ref() {
            self.setups = db::setups_repo::list_all_setups(&d.conn).unwrap_or_default();
        }
    }
}

impl eframe::App for TemplateManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Poll global F4 hotkey & background updater
        if self.f4_triggered.swap(false, Ordering::Relaxed) {
            self.active_tab = ActiveTab::LibertyImporter;
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        self.poll_updater(ctx);
        if self.update_state.checking || self.update_state.downloading {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(350));
        }

        // Modern Top Navigation Bar with Centered Segmented Pill Tabs
        egui::TopBottomPanel::top("top_nav")
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(18.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Left: Brand Mark
                    let (icon_rect, _) =
                        ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        icon_rect,
                        Rounding::same(7.0),
                        egui::Color32::from_rgba_unmultiplied(
                            theme::ACCENT_CYAN.r(),
                            theme::ACCENT_CYAN.g(),
                            theme::ACCENT_CYAN.b(),
                            36,
                        ),
                    );
                    ui.painter().rect_stroke(
                        icon_rect,
                        Rounding::same(7.0),
                        Stroke::new(1.2, theme::ACCENT_CYAN),
                    );
                    ui.painter().text(
                        icon_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "E",
                        egui::FontId::proportional(15.0),
                        theme::ACCENT_CYAN,
                    );

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(
                                RichText::new("EDORA")
                                    .size(16.0)
                                    .strong()
                                    .color(theme::TEXT_PRIMARY),
                            );
                            ui.label(
                                RichText::new("SUITE")
                                    .size(12.0)
                                    .strong()
                                    .color(theme::ACCENT_CYAN),
                            );
                        });
                        ui.label(
                            RichText::new(format!("v{} • Native Desktop", CURRENT_VERSION))
                                .size(10.0)
                                .color(theme::TEXT_MUTED),
                        );
                    });

                    ui.add_space(24.0);

                    // Segmented Pill Switcher
                    egui::Frame::none()
                        .fill(theme::BG_INPUT)
                        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::same(3.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let tabs = [
                                    (ActiveTab::TemplateManager, "Template Manager"),
                                    (ActiveTab::LibertyImporter, "Liberty Importer"),
                                    (ActiveTab::AllSetupsArchive, "All Setups Archive"),
                                    (ActiveTab::Settings, "Settings & Layouts"),
                                ];
                                for (tab, label) in tabs {
                                    let selected = self.active_tab == tab;
                                    let text = if selected {
                                        RichText::new(label)
                                            .color(theme::BG_BASE)
                                            .size(12.5)
                                            .strong()
                                    } else {
                                        RichText::new(label)
                                            .color(theme::TEXT_SECONDARY)
                                            .size(12.5)
                                    };
                                    let btn = egui::Button::new(text)
                                        .fill(if selected {
                                            theme::ACCENT_CYAN
                                        } else {
                                            egui::Color32::TRANSPARENT
                                        })
                                        .stroke(Stroke::NONE)
                                        .rounding(Rounding::same(7.0));
                                    if ui.add(btn).clicked() {
                                        self.active_tab = tab;
                                    }
                                }
                            });
                        });

                    // Right: DB Status Pill + Update Pill
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.db_error.is_some() {
                            theme::status_dot_pill(ui, "DB Error", theme::ACCENT_PINK);
                        } else {
                            theme::status_dot_pill(ui, "DB Connected", theme::ACCENT_GREEN);
                        }

                        if let Some(rel) = &self.update_state.available_release {
                            let btn = egui::Button::new(
                                RichText::new(format!("Update v{}", rel.version))
                                    .color(theme::BG_BASE)
                                    .size(11.5)
                                    .strong(),
                            )
                            .fill(theme::ACCENT_GOLD)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(99.0));
                            if ui.add(btn).clicked() {
                                self.update_state.modal_open = true;
                            }
                        } else {
                            let btn = egui::Button::new(
                                RichText::new("Check Update")
                                    .color(theme::TEXT_SECONDARY)
                                    .size(11.5),
                            )
                            .fill(theme::BG_ELEVATED)
                            .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                            .rounding(Rounding::same(99.0));
                            if ui.add(btn).clicked() {
                                self.start_update_check(true);
                            }
                        }
                    });
                });
            });

        // Slim Bottom Status Bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::none()
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(18.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let color = if self.db_error.is_some() {
                        theme::ACCENT_PINK
                    } else {
                        theme::TEXT_MUTED
                    };
                    ui.label(RichText::new(&self.status_message).color(color).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Papers: {}   •   Layouts: {}   •   Setups: {}   •   F4: Liberty   •   Edora v{}",
                                self.papers.len(),
                                self.layouts.len(),
                                self.setups.len(),
                                CURRENT_VERSION
                            ))
                            .color(theme::TEXT_MUTED)
                            .small(),
                        );
                    });
                });
            });

        match self.active_tab {
            ActiveTab::TemplateManager => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(theme::BG_BASE))
                    .show(ctx, |ui| {
                        match show_template_manager(
                            ctx,
                            ui,
                            &mut self.tm_state,
                            &self.papers,
                            &self.layouts,
                            &self.setups,
                            &mut self.local_config,
                            &self.config_path,
                        ) {
                            TemplateManagerAction::None => {}
                            TemplateManagerAction::SaveSetup(setup) => {
                                if let Some(d) = self.db.as_ref() {
                                    match db::setups_repo::upsert_setup(&d.conn, &setup) {
                                        Ok(_) => {
                                            self.status_message = format!(
                                                "Saved setup {} ({}, {} pages).",
                                                setup.paper_code.to_uppercase(),
                                                setup.date,
                                                setup.total_pages
                                            );
                                            self.refresh_setups();
                                        }
                                        Err(e) => {
                                            self.status_message = format!("Save error: {}", e);
                                        }
                                    }
                                }
                            }
                            TemplateManagerAction::DeleteSetup(id) => {
                                if let Some(d) = self.db.as_ref() {
                                    let _ = db::setups_repo::delete_setup(&d.conn, &id);
                                    self.refresh_setups();
                                    self.status_message = "Deleted setup.".to_string();
                                }
                            }
                            TemplateManagerAction::LoadSetup(setup) => {
                                self.load_setup_into_editor(setup);
                            }
                            TemplateManagerAction::OpenArchive => {
                                self.active_tab = ActiveTab::AllSetupsArchive;
                            }
                            TemplateManagerAction::OpenExport(setup) => {
                                if let Some(paper) = self
                                    .papers
                                    .iter()
                                    .find(|p| {
                                        p.prefix.trim().eq_ignore_ascii_case(&setup.paper_code)
                                    })
                                    .cloned()
                                {
                                    self.export_modal.open_for(paper, setup);
                                } else {
                                    self.status_message = format!(
                                        "No matching paper config found for '{}'.",
                                        setup.paper_code
                                    );
                                }
                            }
                            TemplateManagerAction::Notify(msg) => {
                                self.status_message = msg;
                            }
                        }
                    });
            }
            ActiveTab::LibertyImporter => {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(theme::BG_BASE)
                            .inner_margin(Margin::same(18.0)),
                    )
                    .show(ctx, |ui| {
                        show_liberty_view(ctx, ui, &mut self.liberty_state, &self.papers);
                    });
            }
            ActiveTab::AllSetupsArchive => {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(theme::BG_BASE)
                            .inner_margin(Margin::same(18.0)),
                    )
                    .show(ctx, |ui| {
                        match show_setups_archive(
                            ctx,
                            ui,
                            &mut self.archive_state,
                            &self.setups,
                            &self.papers,
                        ) {
                            ArchiveAction::None => {}
                            ArchiveAction::LoadIntoEditor(setup) => {
                                self.load_setup_into_editor(setup);
                            }
                            ArchiveAction::Delete(id) => {
                                if let Some(d) = self.db.as_ref() {
                                    let _ = db::setups_repo::delete_setup(&d.conn, &id);
                                    self.refresh_setups();
                                    self.status_message = "Deleted setup from archive.".to_string();
                                }
                            }
                        }
                    });
            }
            ActiveTab::Settings => {
                let mut trigger_check = false;
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(theme::BG_BASE))
                    .show(ctx, |ui| {
                        trigger_check = show_settings_view(
                            ui,
                            &mut self.settings_state,
                            &mut self.papers,
                            &mut self.layouts,
                            &mut self.system_settings,
                            &mut self.local_config,
                            &self.config_path,
                            &mut self.db,
                            &mut self.status_message,
                        );
                    });
                if trigger_check {
                    self.start_update_check(true);
                }
            }
        }

        // Export Modal + Liberty Auto-Chain
        if let Some(chain) = show_export_modal(
            ctx,
            &mut self.export_modal,
            &self.system_settings.export_config,
            &self.local_config.designcraft_path,
        ) {
            if let Some(paper) = self.papers.iter().find(|p| p.id == chain.paper_id).cloned() {
                let sen = self
                    .papers
                    .iter()
                    .find(|p| p.prefix.trim().eq_ignore_ascii_case("sen"))
                    .cloned();
                self.export_modal.open = false;
                self.liberty_state.selected_paper_id = Some(paper.id.clone());
                self.liberty_state.date_ymd = chain.date_ymd;
                if let (Some(&min_p), Some(&max_p)) =
                    (chain.pages.iter().min(), chain.pages.iter().max())
                {
                    self.liberty_state.start_page = min_p;
                    self.liberty_state.end_page = max_p;
                }
                self.liberty_state.start_import(paper, sen, chain.pages);
                self.active_tab = ActiveTab::LibertyImporter;
                self.status_message = "Auto-chained into Liberty Get Page Importer!".to_string();
            }
        }

        // GitHub Releases Update Modal
        if self.update_state.modal_open {
            let mut open = self.update_state.modal_open;
            let mut close_clicked = false;
            let mut start_dl: Option<ReleaseInfo> = None;
            let mut recheck = false;

            egui::Window::new("Edora Software Update")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .fixed_size(egui::vec2(460.0, 260.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        theme::pill_badge(
                            ui,
                            &format!("Installed: v{}", CURRENT_VERSION),
                            theme::TEXT_SECONDARY,
                        );
                        ui.label(
                            RichText::new(&self.local_config.github_repo)
                                .color(theme::TEXT_MUTED)
                                .small(),
                        );
                    });
                    ui.add_space(10.0);

                    if self.update_state.checking {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(20.0).color(theme::ACCENT_CYAN));
                            ui.label(&self.update_state.message);
                        });
                    } else if self.update_state.downloading {
                        ui.label(
                            RichText::new(&self.update_state.message)
                                .color(theme::ACCENT_CYAN)
                                .strong(),
                        );
                        ui.add_space(6.0);
                        let frac = if self.update_state.total_bytes > 0 {
                            self.update_state.downloaded_bytes as f32
                                / self.update_state.total_bytes as f32
                        } else {
                            0.0
                        };
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .show_percentage()
                                .animate(true),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "{:.2} MB / {:.2} MB — Edora will restart automatically.",
                                self.update_state.downloaded_bytes as f64 / 1_048_576.0,
                                self.update_state.total_bytes as f64 / 1_048_576.0
                            ))
                            .color(theme::TEXT_MUTED)
                            .small(),
                        );
                    } else if let Some(rel) = self.update_state.available_release.clone() {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Edora v{} is ready!", rel.version))
                                    .size(16.0)
                                    .strong()
                                    .color(theme::ACCENT_GOLD),
                            );
                            theme::pill_badge(
                                ui,
                                &format!("{:.2} MB", rel.asset_size as f64 / 1_048_576.0),
                                theme::ACCENT_CYAN,
                            );
                        });
                        if !rel.notes.trim().is_empty() {
                            ui.add_space(6.0);
                            egui::ScrollArea::vertical()
                                .max_height(100.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&rel.notes)
                                            .color(theme::TEXT_SECONDARY)
                                            .small(),
                                    );
                                });
                        }
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if theme::primary_button(ui, "Download & Restart Now").clicked() {
                                start_dl = Some(rel);
                            }
                            if theme::secondary_button(ui, "Later").clicked() {
                                close_clicked = true;
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new(&self.update_state.message).color(theme::TEXT_SECONDARY),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if theme::secondary_button(ui, "Check Again").clicked() {
                                recheck = true;
                            }
                            if theme::secondary_button(ui, "Close").clicked() {
                                close_clicked = true;
                            }
                        });
                    }
                });

            self.update_state.modal_open = open && !close_clicked;
            if let Some(rel) = start_dl {
                self.start_update_download(rel);
            } else if recheck {
                self.start_update_check(true);
            }
        }
    }
}
