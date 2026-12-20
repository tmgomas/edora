use eframe::egui::{self, Color32, Margin, RichText, Rounding, Stroke, Visuals};

// Edora Electric Blue + Deep Navy Obsidian Palette (matched to E Icon.webp)
pub const BG_BASE: Color32 = Color32::from_rgb(0x08, 0x0B, 0x14);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x0D, 0x12, 0x20);
pub const BG_CARD: Color32 = Color32::from_rgb(0x13, 0x1A, 0x2D);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x1A, 0x24, 0x3D);
pub const BG_INPUT: Color32 = Color32::from_rgb(0x0B, 0x0F, 0x1B);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x1E, 0x2B, 0x47);
pub const BORDER_FOCUS: Color32 = Color32::from_rgb(0x0E, 0x9B, 0xFF);

// Primary Accent: Electric Royal Blue from E Icon
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0x0E, 0x9B, 0xFF);
pub const ACCENT_BLUE_DEEP: Color32 = Color32::from_rgb(0x00, 0x66, 0xEB);
pub const ACCENT_PINK: Color32 = Color32::from_rgb(0xEC, 0x48, 0x99);
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
pub const ACCENT_PURPLE: Color32 = Color32::from_rgb(0x81, 0x8C, 0xF8);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF2, 0xF6, 0xFC);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xB4, 0xC2, 0xDC);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x74, 0x86, 0xA6);

// Sharp minimal corner radius (ArtCraft / Pro Studio aesthetic)
pub const RADIUS_SM: f32 = 3.0;
pub const RADIUS_MD: f32 = 4.0;

pub fn apply_pro_dark_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_BASE;
    visuals.faint_bg_color = BG_PANEL;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.window_rounding = Rounding::same(RADIUS_MD);
    visuals.window_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.menu_rounding = Rounding::same(RADIUS_SM);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.rounding = Rounding::same(RADIUS_SM);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.rounding = Rounding::same(RADIUS_SM);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x21, 0x2E, 0x4E);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x21, 0x2E, 0x4E);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.hovered.rounding = Rounding::same(RADIUS_SM);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.active.bg_fill = ACCENT_CYAN;
    visuals.widgets.active.weak_bg_fill = ACCENT_CYAN;
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.active.rounding = Rounding::same(RADIUS_SM);

    visuals.widgets.open.bg_fill = BG_ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_FOCUS);
    visuals.widgets.open.rounding = Rounding::same(RADIUS_SM);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x0E, 0x9B, 0xFF, 0x4A);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_CYAN);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(11.0, 6.0);
    style.spacing.window_margin = Margin::same(14.0);
    style.spacing.interact_size.y = 28.0;
    ctx.set_style(style);
}

pub fn parse_hex_color(hex: &str, fallback: Color32) -> Color32 {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    fallback
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(RADIUS_MD))
        .inner_margin(Margin::same(14.0))
}

pub fn subtle_panel_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::ZERO)
        .inner_margin(Margin::same(12.0))
}

pub fn toolbar_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(RADIUS_MD))
        .inner_margin(Margin::symmetric(12.0, 8.0))
}

pub fn pill_badge(ui: &mut egui::Ui, label: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 30);
    egui::Frame::none()
        .fill(bg)
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 110),
        ))
        .rounding(Rounding::same(RADIUS_SM))
        .inner_margin(Margin::symmetric(8.0, 2.5))
        .show(ui, |ui| {
            ui.label(RichText::new(label).color(color).size(11.0).strong());
        });
}

pub fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
        .fill(ACCENT_BLUE_DEEP)
        .stroke(Stroke::new(1.0, ACCENT_CYAN))
        .rounding(Rounding::same(RADIUS_SM));
    ui.add(btn)
}

pub fn danger_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let bg = Color32::from_rgba_unmultiplied(ACCENT_PINK.r(), ACCENT_PINK.g(), ACCENT_PINK.b(), 28);
    let btn = egui::Button::new(RichText::new(label).color(ACCENT_PINK).strong())
        .fill(bg)
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(ACCENT_PINK.r(), ACCENT_PINK.g(), ACCENT_PINK.b(), 105),
        ))
        .rounding(Rounding::same(RADIUS_SM));
    ui.add(btn)
}

pub fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).color(TEXT_PRIMARY))
        .fill(BG_ELEVATED)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(RADIUS_SM));
    ui.add(btn)
}

pub fn section_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(19.0).strong().color(TEXT_PRIMARY));
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).size(12.0).color(TEXT_MUTED));
    }
    ui.add_space(6.0);
}

pub fn group_color(group: &str) -> Color32 {
    let g = group.to_lowercase();
    if g.contains("page one") || g.contains("cover") || g.contains("junior") {
        ACCENT_GOLD
    } else if g.contains("roman") || g.contains("editorial") {
        ACCENT_PURPLE
    } else if g.contains("business") || g.contains("sport") || g.contains("3-") {
        ACCENT_GREEN
    } else if g.contains("insight") || g.contains("feature") || g.contains("2-") {
        ACCENT_PINK
    } else if g.contains("advertisement") || g.contains("emp") || g.contains("tender") || g.contains("5-") || g.contains("6-") {
        ACCENT_GOLD
    } else {
        ACCENT_CYAN
    }
}
