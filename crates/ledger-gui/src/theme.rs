use egui::{Color32, Context, CornerRadius, Frame, Margin, RichText, Stroke, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

pub const EMERALD: Color32 = Color32::from_rgb(16, 185, 129);
pub const EMERALD_LIGHT: Color32 = Color32::from_rgb(110, 231, 183);
pub const SKY: Color32 = Color32::from_rgb(56, 189, 248);
pub const AMBER: Color32 = Color32::from_rgb(251, 191, 36);
pub const ROSE: Color32 = Color32::from_rgb(244, 63, 94);
pub const PURPLE: Color32 = Color32::from_rgb(168, 85, 247);

pub fn apply_theme(ctx: &Context, mode: ThemeMode) {
    let mut visuals = match mode {
        ThemeMode::Dark => Visuals::dark(),
        ThemeMode::Light => Visuals::light(),
    };

    match mode {
        ThemeMode::Dark => {
            visuals.panel_fill = Color32::from_rgb(9, 14, 26); // slate-950
            visuals.window_fill = Color32::from_rgb(15, 23, 42); // slate-900
            visuals.extreme_bg_color = Color32::from_rgb(2, 6, 23);
            visuals.faint_bg_color = Color32::from_rgb(20, 30, 52);
            visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(16, 185, 129, 60);
            visuals.selection.stroke = Stroke::new(1.0, EMERALD_LIGHT);
            visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(15, 23, 42);
            visuals.widgets.noninteractive.bg_stroke =
                Stroke::new(1.0, Color32::from_rgb(30, 41, 59));
            visuals.widgets.noninteractive.fg_stroke =
                Stroke::new(1.0, Color32::from_rgb(226, 232, 240));
            visuals.widgets.inactive.bg_fill = Color32::from_rgb(30, 41, 59);
            visuals.widgets.inactive.bg_stroke =
                Stroke::new(1.0, Color32::from_rgb(51, 65, 85));
            visuals.widgets.inactive.fg_stroke =
                Stroke::new(1.0, Color32::from_rgb(226, 232, 240));
            visuals.widgets.hovered.bg_fill = Color32::from_rgb(51, 65, 85);
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, EMERALD);
            visuals.widgets.active.bg_fill = EMERALD;
            visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::from_rgb(2, 6, 23));
        }
        ThemeMode::Light => {
            visuals.panel_fill = Color32::from_rgb(248, 250, 252);
            visuals.window_fill = Color32::from_rgb(255, 255, 255);
            visuals.extreme_bg_color = Color32::from_rgb(255, 255, 255);
            visuals.faint_bg_color = Color32::from_rgb(241, 245, 249);
            visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(16, 185, 129, 45);
            visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(5, 150, 105));
        }
    }

    ctx.set_visuals(visuals);
}

pub fn card_frame(mode: ThemeMode) -> Frame {
    let (bg, border) = match mode {
        ThemeMode::Dark => (
            Color32::from_rgb(15, 23, 42),
            Color32::from_rgb(30, 41, 59),
        ),
        ThemeMode::Light => (
            Color32::from_rgb(255, 255, 255),
            Color32::from_rgb(203, 213, 225),
        ),
    };
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
}

pub fn sub_card_frame(mode: ThemeMode) -> Frame {
    let (bg, border) = match mode {
        ThemeMode::Dark => (
            Color32::from_rgb(9, 14, 26),
            Color32::from_rgb(30, 41, 59),
        ),
        ThemeMode::Light => (
            Color32::from_rgb(248, 250, 252),
            Color32::from_rgb(226, 232, 240),
        ),
    };
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(8))
}

pub fn format_cents(cents: i64) -> String {
    let negative = cents < 0;
    let abs = cents.unsigned_abs();
    let dollars = abs / 100;
    let rem = abs % 100;

    let s = dollars.to_string();
    let mut with_commas = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            with_commas.push(',');
        }
        with_commas.push(ch);
    }
    let formatted_dollars: String = with_commas.chars().rev().collect();
    if negative {
        format!("-${}.{:02}", formatted_dollars, rem)
    } else {
        format!("${}.{:02}", formatted_dollars, rem)
    }
}

pub fn parse_dollars_to_cents(raw: &str) -> Option<i64> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| *c != '$' && *c != ',' && *c != ' ')
        .collect();
    if cleaned.is_empty() {
        return Some(0);
    }
    let val: f64 = cleaned.parse().ok()?;
    Some((val * 100.0).round() as i64)
}

pub fn badge(ui: &mut egui::Ui, label: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 35);
    let border = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 95);
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(10.5).strong().color(color));
        });
}

