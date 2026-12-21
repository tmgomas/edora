use crate::db::{self, Database};
use crate::liberty::hotkey::spawn_f4_hotkey_listener;
use crate::models::{AppLocalConfig, LayoutTemplate, PaperConfig, Setup, SystemSettings};
use crate::ui::export_modal::{show_export_modal, ExportModalState};
use crate::ui::liberty_view::{show_liberty_view, LibertyViewState};
use crate::ui::logos::LogoCache;
use crate::ui::settings_view::{show_settings_view, SettingsViewState};
use crate::ui::setups_archive::{show_setups_archive, ArchiveAction, ArchiveState};
use crate::ui::template_manager::{
    show_template_manager, TemplateManagerAction, TemplateManagerState,
};
use crate::ui::theme;
use crate::updater::{
    check_latest_release, download_and_install_update, ReleaseInfo, UpdateEvent, CURRENT_VERSION,
};
use eframe::egui::{self, Color32, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

const URL_WEB: &str = "https://tmgomis.online";
const URL_GITHUB: &str = "https://github.com/tmgomas";
const URL_FACEBOOK: &str = "https://www.facebook.com/tmgomis/";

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
    pub logo_texture: Option<egui::TextureHandle>,
    pub logo_cache: LogoCache,
    pub global_search: String,
    pub is_maximized: bool,
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let bytes = include_bytes!("../assets/edora_logo.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("edora_logo", color_img, egui::TextureOptions::LINEAR))
}

impl TemplateManagerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
        let logo_texture = load_logo_texture(&cc.egui_ctx);
        let logo_cache = LogoCache::new(&cc.egui_ctx);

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
            status_message: "READY".to_string(),
            logo_texture,
            logo_cache,
            global_search: String::new(),
            is_maximized: true,
        };

        match Database::open(&db_path) {
            Ok(database) => {
                app.papers = db::papers_repo::list_papers(&database.conn).unwrap_or_default();
                app.setups = db::setups_repo::list_all_setups(&database.conn).unwrap_or_default();
                app.system_settings =
                    db::settings_repo::load_system_settings(&database.conn).unwrap_or_default();
                app.layouts.clear();
                for p in &app.papers {
                    if let Ok(mut ls) =
                        db::layouts_repo::list_layouts_for_paper(&database.conn, &p.id)
                    {
                        app.layouts.append(&mut ls);
                    }
                }
                if let Some(default_paper) = app
                    .papers
                    .iter()
                    .find(|p| p.prefix.trim().eq_ignore_ascii_case("cdn"))
                    .or_else(|| app.papers.first())
                    .cloned()
                {
                    app.settings_state.selected_paper_id = Some(default_paper.id.clone());
                    app.tm_state.selected_paper_id = Some(default_paper.id.clone());
                    app.tm_state
                        .auto_load_for_paper(&default_paper, &app.layouts, &app.setups);
                }
                app.status_message = "SQLITE DB CONNECTED".to_string();
                app.db = Some(database);
            }
            Err(e) => {
                app.db_error = Some(e.to_string());
                app.status_message = format!("DB ERROR: {}", e);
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
                        self.status_message = format!("UPDATE AVAILABLE: V{}", rel.version);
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
            "LOADED {} ({})",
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

/// Draws a flat ArtCraft-style top navigation tab with a bottom active accent line.
fn artcraft_tab(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let desired = Vec2::new(if label.len() > 14 { 132.0 } else { 104.0 }, 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hovered = resp.hovered();

    let bg = if selected {
        Color32::from_rgb(0x16, 0x18, 0x24)
    } else if hovered {
        Color32::from_rgb(0x13, 0x15, 0x20)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, Rounding::same(3.0), bg);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(3.0),
        Stroke::new(1.0, Color32::from_rgb(0x1E, 0x22, 0x30)),
    );

    if selected {
        let bar = Rect::from_min_max(
            Pos2::new(rect.left(), rect.bottom() - 2.0),
            Pos2::new(rect.right(), rect.bottom()),
        );
        ui.painter()
            .rect_filled(bar, Rounding::ZERO, theme::ACCENT_CYAN);
    }

    let txt_col = if selected {
        theme::TEXT_PRIMARY
    } else if hovered {
        theme::TEXT_SECONDARY
    } else {
        theme::TEXT_MUTED
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.5),
        txt_col,
    );
    resp
}

/// Draws a crisp square bordered icon button in the ArtCraft title bar.
fn icon_box_button(
    ui: &mut egui::Ui,
    active: bool,
    dot_color: Option<Color32>,
    draw_icon: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(32.0, 32.0), Sense::click());
    let hovered = resp.hovered();
    let bg = if active {
        Color32::from_rgb(0x1C, 0x20, 0x32)
    } else if hovered {
        Color32::from_rgb(0x18, 0x1B, 0x28)
    } else {
        Color32::from_rgb(0x12, 0x14, 0x1D)
    };
    let border = if active {
        theme::ACCENT_CYAN
    } else if hovered {
        theme::BORDER_FOCUS
    } else {
        Color32::from_rgb(0x1E, 0x2B, 0x47)
    };
    ui.painter().rect_filled(rect, Rounding::same(4.0), bg);
    ui.painter()
        .rect_stroke(rect, Rounding::same(4.0), Stroke::new(1.0, border));

    let col = if active || hovered {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_SECONDARY
    };
    draw_icon(ui.painter(), rect, col);

    if let Some(dc) = dot_color {
        ui.painter()
            .circle_filled(Pos2::new(rect.right() - 6.0, rect.top() + 6.0), 3.5, dc);
    }
    resp
}

fn draw_bell_icon(p: &egui::Painter, r: Rect, col: Color32) {
    let c = r.center();
    let stroke = Stroke::new(1.4, col);
    // Dome
    p.circle_stroke(Pos2::new(c.x, c.y - 2.0), 4.5, stroke);
    // Base bar
    p.line_segment(
        [Pos2::new(c.x - 6.0, c.y + 3.0), Pos2::new(c.x + 6.0, c.y + 3.0)],
        stroke,
    );
    // Clapper
    p.circle_filled(Pos2::new(c.x, c.y + 5.5), 1.4, col);
}

fn draw_gear_icon(p: &egui::Painter, r: Rect, col: Color32) {
    let c = r.center();
    let stroke = Stroke::new(1.4, col);
    p.circle_stroke(c, 5.2, stroke);
    p.circle_stroke(c, 2.0, stroke);
    for i in 0..6 {
        let ang = (i as f32) * std::f32::consts::TAU / 6.0;
        let a = Pos2::new(c.x + ang.cos() * 5.5, c.y + ang.sin() * 5.5);
        let b = Pos2::new(c.x + ang.cos() * 7.6, c.y + ang.sin() * 7.6);
        p.line_segment([a, b], Stroke::new(1.6, col));
    }
}

fn draw_window_control(
    ui: &mut egui::Ui,
    kind: char,
    is_close: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 32.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        let bg = if is_close {
            Color32::from_rgb(0xDC, 0x26, 0x26)
        } else {
            Color32::from_rgb(0x1E, 0x22, 0x30)
        };
        ui.painter().rect_filled(rect, Rounding::same(4.0), bg);
    }
    let col = if hovered {
        Color32::WHITE
    } else {
        theme::TEXT_SECONDARY
    };
    let c = rect.center();
    let stroke = Stroke::new(1.3, col);
    match kind {
        '-' => {
            ui.painter().line_segment(
                [Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x + 5.0, c.y)],
                stroke,
            );
        }
        '#' => {
            ui.painter().rect_stroke(
                Rect::from_center_size(c, Vec2::splat(9.5)),
                Rounding::same(1.0),
                stroke,
            );
        }
        _ => {
            ui.painter().line_segment(
                [Pos2::new(c.x - 4.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y + 4.5)],
                stroke,
            );
            ui.painter().line_segment(
                [Pos2::new(c.x + 4.5, c.y - 4.5), Pos2::new(c.x - 4.5, c.y + 4.5)],
                stroke,
            );
        }
    }
    resp
}

fn footer_social_icon(
    ui: &mut egui::Ui,
    tooltip: &str,
    draw: impl FnOnce(&egui::Painter, Pos2, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(24.0, 22.0), Sense::click());
    let col = if resp.hovered() {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_MUTED
    };
    draw(ui.painter(), rect.center(), col);
    resp.on_hover_text(tooltip)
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
        } else if ctx.input(|i| {
            i.pointer.any_pressed() || i.pointer.any_released() || i.pointer.any_down()
        }) {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(350));
        }

        // Ctrl+K focuses global search
        let focus_search = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K));

        // ============================================================
        // ARTCRAFT-STYLE CUSTOM FRAMELESS TOP TITLE BAR
        // ============================================================
        egui::TopBottomPanel::top("artcraft_titlebar")
            .exact_height(50.0)
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(0x0D, 0x0F, 0x14))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0x1B, 0x1F, 0x2C)))
                    .inner_margin(Margin::symmetric(14.0, 8.0)),
            )
            .show(ctx, |ui| {
                let title_rect = ui.max_rect();
                let mut any_title_widget_hovered = false;

                ui.horizontal_centered(|ui| {
                    // 1. Left: Edora Logo (from edora.webp -> assets/edora_logo.png)
                    if let Some(tex) = &self.logo_texture {
                        let logo_size = Vec2::new(112.0, 24.0);
                        ui.add(egui::Image::new(tex).fit_to_exact_size(logo_size));
                    } else {
                        ui.label(
                            RichText::new("EDORA")
                                .size(17.0)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                    }

                    ui.add_space(18.0);

                    // 2. ArtCraft Flat Underlined Tabs
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let r_tm = artcraft_tab(
                        ui,
                        "Template Manager",
                        self.active_tab == ActiveTab::TemplateManager,
                    );
                    if r_tm.hovered() {
                        any_title_widget_hovered = true;
                    }
                    if r_tm.clicked() {
                        self.active_tab = ActiveTab::TemplateManager;
                    }
                    let r_lib = artcraft_tab(
                        ui,
                        "Liberty Importer",
                        self.active_tab == ActiveTab::LibertyImporter,
                    );
                    if r_lib.hovered() {
                        any_title_widget_hovered = true;
                    }
                    if r_lib.clicked() {
                        self.active_tab = ActiveTab::LibertyImporter;
                    }
                    let r_arc = artcraft_tab(
                        ui,
                        "Archive",
                        self.active_tab == ActiveTab::AllSetupsArchive,
                    );
                    if r_arc.hovered() {
                        any_title_widget_hovered = true;
                    }
                    if r_arc.clicked() {
                        self.active_tab = ActiveTab::AllSetupsArchive;
                    }

                    ui.add_space(24.0);

                    // 3. Center Search Bar (with Ctrl+K hint)
                    let search_w = (ui.available_width() - 250.0).clamp(180.0, 340.0);
                    let search_frame_resp = egui::Frame::none()
                        .fill(Color32::from_rgb(0x12, 0x14, 0x1D))
                        .stroke(Stroke::new(1.0, Color32::from_rgb(0x23, 0x27, 0x36)))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.set_width(search_w);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("🔍")
                                        .color(theme::TEXT_MUTED)
                                        .size(12.0),
                                );
                                let edit = ui.add(
                                    egui::TextEdit::singleline(&mut self.global_search)
                                        .frame(false)
                                        .desired_width(search_w - 64.0)
                                        .hint_text("Search setups, papers..."),
                                );
                                if focus_search {
                                    edit.request_focus();
                                }
                                if edit.changed() {
                                    self.archive_state.search = self.global_search.clone();
                                }
                                if edit.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                    && !self.global_search.trim().is_empty()
                                {
                                    self.archive_state.search = self.global_search.clone();
                                    self.active_tab = ActiveTab::AllSetupsArchive;
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new("Ctrl+K")
                                                .color(theme::TEXT_MUTED)
                                                .size(11.0),
                                        );
                                    },
                                );
                            });
                        })
                        .response;
                    if search_frame_resp.hovered() {
                        any_title_widget_hovered = true;
                    }

                    // 4. Right: Bell (Updates) + Gear (Settings) + Divider + Window Controls
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        let r_close = draw_window_control(ui, 'x', true);
                        if r_close.hovered() {
                            any_title_widget_hovered = true;
                        }
                        if r_close.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        let r_max = draw_window_control(ui, '#', false);
                        if r_max.hovered() {
                            any_title_widget_hovered = true;
                        }
                        if r_max.clicked() {
                            self.is_maximized = !self.is_maximized;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(
                                self.is_maximized,
                            ));
                        }
                        let r_min = draw_window_control(ui, '-', false);
                        if r_min.hovered() {
                            any_title_widget_hovered = true;
                        }
                        if r_min.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        // Subtle vertical divider
                        let (div_rect, _) =
                            ui.allocate_exact_size(Vec2::new(12.0, 20.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(div_rect.center().x, div_rect.top()),
                                Pos2::new(div_rect.center().x, div_rect.bottom()),
                            ],
                            Stroke::new(1.0, Color32::from_rgb(0x23, 0x27, 0x36)),
                        );

                        // Settings Gear button
                        let r_set = icon_box_button(
                            ui,
                            self.active_tab == ActiveTab::Settings,
                            None,
                            draw_gear_icon,
                        )
                        .on_hover_text("Settings & Layouts");
                        if r_set.hovered() {
                            any_title_widget_hovered = true;
                        }
                        if r_set.clicked() {
                            self.active_tab = ActiveTab::Settings;
                        }

                        // Updates Bell button
                        let update_dot = if self.update_state.available_release.is_some() {
                            Some(theme::ACCENT_GOLD)
                        } else {
                            None
                        };
                        let bell_tip = if let Some(rel) = &self.update_state.available_release {
                            format!("Update v{} available — Click to install", rel.version)
                        } else {
                            "Check for Updates (GitHub Releases)".to_string()
                        };
                        let r_bell = icon_box_button(
                            ui,
                            self.update_state.modal_open,
                            update_dot,
                            draw_bell_icon,
                        )
                        .on_hover_text(bell_tip);
                        if r_bell.hovered() {
                            any_title_widget_hovered = true;
                        }
                        if r_bell.clicked() {
                            if self.update_state.available_release.is_some() {
                                self.update_state.modal_open = true;
                            } else {
                                self.start_update_check(true);
                            }
                        }
                    });
                });

                // Only allow dragging/double-clicking on empty titlebar space (never steal clicks from buttons/tabs)
                if !any_title_widget_hovered && !ctx.wants_pointer_input() {
                    let drag_resp = ui.interact(
                        title_rect,
                        ui.id().with("titlebar_drag"),
                        Sense::click_and_drag(),
                    );
                    if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if drag_resp.double_clicked() {
                        self.is_maximized = !self.is_maximized;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(self.is_maximized));
                    }
                }
            });

        // ============================================================
        // ARTCRAFT-STYLE SLIM FOOTER WITH SOCIAL LINKS
        // ============================================================
        egui::TopBottomPanel::bottom("artcraft_footer")
            .exact_height(30.0)
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(0x0B, 0x0D, 0x12))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0x1B, 0x1F, 0x2C)))
                    .inner_margin(Margin::symmetric(16.0, 4.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let status_col = if self.db_error.is_some() {
                        theme::ACCENT_PINK
                    } else {
                        theme::TEXT_MUTED
                    };
                    let footer_left = format!(
                        "DEVELOPED BY THARINDU GOMIS  •  LAKE HOUSE  •  PRODUCTION PLANNING EXECUTIVE   |   {}   •   V{}",
                        self.status_message.to_uppercase(),
                        CURRENT_VERSION
                    );
                    ui.label(
                        RichText::new(footer_left)
                            .color(status_col)
                            .size(10.5)
                            .monospace(),
                    );

                    // Right: Clickable Social Icons (Web, GitHub, Facebook)
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // Facebook icon
                        if footer_social_icon(ui, "Facebook — facebook.com/tmgomis", |p, c, col| {
                            p.circle_stroke(c, 7.5, Stroke::new(1.2, col));
                            p.text(
                                Pos2::new(c.x + 0.5, c.y + 0.5),
                                egui::Align2::CENTER_CENTER,
                                "f",
                                egui::FontId::proportional(11.5),
                                col,
                            );
                        })
                        .clicked()
                        {
                            ctx.open_url(egui::OpenUrl::new_tab(URL_FACEBOOK));
                        }

                        // GitHub icon
                        if footer_social_icon(ui, "GitHub — github.com/tmgomas", |p, c, col| {
                            p.circle_stroke(c, 7.5, Stroke::new(1.2, col));
                            // Minimalist cat-ears silhouette / GH mark
                            p.circle_filled(Pos2::new(c.x, c.y + 1.0), 3.4, col);
                            p.circle_filled(Pos2::new(c.x - 2.4, c.y - 2.6), 1.4, col);
                            p.circle_filled(Pos2::new(c.x + 2.4, c.y - 2.6), 1.4, col);
                        })
                        .clicked()
                        {
                            ctx.open_url(egui::OpenUrl::new_tab(URL_GITHUB));
                        }

                        // Web Globe icon (tmgomis.online)
                        if footer_social_icon(ui, "Website — tmgomis.online", |p, c, col| {
                            let st = Stroke::new(1.2, col);
                            p.circle_stroke(c, 7.5, st);
                            p.line_segment(
                                [Pos2::new(c.x - 7.0, c.y), Pos2::new(c.x + 7.0, c.y)],
                                st,
                            );
                            p.line_segment(
                                [Pos2::new(c.x, c.y - 7.0), Pos2::new(c.x, c.y + 7.0)],
                                st,
                            );
                            p.rect_stroke(
                                Rect::from_center_size(c, Vec2::new(6.5, 13.5)),
                                Rounding::same(3.5),
                                st,
                            );
                        })
                        .clicked()
                        {
                            ctx.open_url(egui::OpenUrl::new_tab(URL_WEB));
                        }
                    });
                });
            });

        // ============================================================
        // MAIN WORKSPACE
        // ============================================================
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
                            &mut self.logo_cache,
                        ) {
                            TemplateManagerAction::None => {}
                            TemplateManagerAction::SaveSetup(setup) => {
                                if let Some(d) = self.db.as_ref() {
                                    match db::setups_repo::upsert_setup(&d.conn, &setup) {
                                        Ok(_) => {
                                            self.status_message = format!(
                                                "SAVED {} ({}, {} PAGES)",
                                                setup.paper_code.to_uppercase(),
                                                setup.date,
                                                setup.total_pages
                                            );
                                            self.refresh_setups();
                                        }
                                        Err(e) => {
                                            self.status_message = format!("SAVE ERROR: {}", e);
                                        }
                                    }
                                }
                            }
                            TemplateManagerAction::DeleteSetup(id) => {
                                if let Some(d) = self.db.as_ref() {
                                    let _ = db::setups_repo::delete_setup(&d.conn, &id);
                                    self.refresh_setups();
                                    self.status_message = "DELETED SETUP".to_string();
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
                                        "NO PAPER CONFIG FOR '{}'",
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
                                    self.status_message = "DELETED SETUP FROM ARCHIVE".to_string();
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
                self.status_message = "AUTO-CHAINED TO LIBERTY IMPORTER".to_string();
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
