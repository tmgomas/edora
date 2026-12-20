use eframe::egui::{self, Color32, Margin, RichText, Rounding, Stroke, Visuals};

// Deep Obsidian / Linear-inspired Pro Dark Palette
pub const BG_BASE: Color32 = Color32::from_rgb(0x09, 0x0B, 0x10);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x11, 0x15, 0x1F);
pub const BG_CARD: Color32 = Color32::from_rgb(0x16, 0x1B, 0x26);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x1E, 0x25, 0x34);
pub const BG_INPUT: Color32 = Color32::from_rgb(0x0C, 0x0F, 0x16);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x23, 0x2B, 0x3C);
pub const BORDER_FOCUS: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);
pub const ACCENT_PINK: Color32 = Color32::from_rgb(0xEC, 0x48, 0x99);
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
pub const ACCENT_PURPLE: Color32 = Color32::from_rgb(0xA7, 0x8B, 0xFA);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xB8, 0xC2, 0xD4);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x7B, 0x87, 0x9E);

pub fn apply_pro_dark_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_BASE;
    visuals.faint_bg_color = BG_PANEL;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.window_rounding = Rounding::same(12.0);
    visuals.window_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.menu_rounding = Rounding::same(8.0);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x26, 0x2F, 0x42);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x26, 0x2F, 0x42);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.active.bg_fill = ACCENT_CYAN;
    visuals.widgets.active.weak_bg_fill = ACCENT_CYAN;
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, BG_BASE);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.active.rounding = Rounding::same(8.0);

    visuals.widgets.open.bg_fill = BG_ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_FOCUS);
    visuals.widgets.open.rounding = Rounding::same(8.0);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x38, 0xBD, 0xF8, 0x45);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_CYAN);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(13.0, 7.0);
    style.spacing.window_margin = Margin::same(16.0);
    style.spacing.interact_size.y = 30.0;
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(16.0))
}

pub fn subtle_panel_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(0.0))
        .inner_margin(Margin::same(14.0))
}

pub fn toolbar_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(14.0, 9.0))
}

pub fn pill_badge(ui: &mut egui::Ui, label: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32);
    egui::Frame::none()
        .fill(bg)
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 115),
        ))
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(label).color(color).size(11.5).strong());
        });
}

pub fn status_dot_pill(ui: &mut egui::Ui, label: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
    egui::Frame::none()
        .fill(bg)
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 110),
        ))
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(11.0, 4.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.5, color);
                ui.label(RichText::new(label).color(color).size(11.5).strong());
            });
        });
}

pub fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).color(BG_BASE).strong())
        .fill(ACCENT_CYAN)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(8.0));
    ui.add(btn)
}

pub fn danger_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let bg = Color32::from_rgba_unmultiplied(ACCENT_PINK.r(), ACCENT_PINK.g(), ACCENT_PINK.b(), 30);
    let btn = egui::Button::new(RichText::new(label).color(ACCENT_PINK).strong())
        .fill(bg)
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(ACCENT_PINK.r(), ACCENT_PINK.g(), ACCENT_PINK.b(), 105),
        ))
        .rounding(Rounding::same(8.0));
    ui.add(btn)
}

pub fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).color(TEXT_PRIMARY))
        .fill(BG_ELEVATED)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(8.0));
    ui.add(btn)
}

pub fn section_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(20.0).strong().color(TEXT_PRIMARY));
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).size(12.5).color(TEXT_MUTED));
    }
    ui.add_space(6.0);
}

pub fn group_color(group: &str) -> Color32 {
    let g = group.to_lowercase();
    if g.contains("roman") {
        ACCENT_PURPLE
    } else if g.contains("junior") {
        ACCENT_GOLD
    } else if g.contains("business") || g.contains("3-") {
        ACCENT_GREEN
    } else if g.contains("insight") || g.contains("2-") || g.contains("feature") {
        ACCENT_PINK
    } else if g.contains("education") || g.contains("4-") || g.contains("supp") {
        ACCENT_CYAN
    } else if g.contains("emp") || g.contains("tender") || g.contains("5-") || g.contains("6-") {
        ACCENT_GOLD
    } else {
        ACCENT_CYAN
    }
}
