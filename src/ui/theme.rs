//! Clean light studio theme calibrated to user-confirmed visibility parameters (v1.2.0).

use egui::{Color32, FontFamily, FontId, Frame, Margin, RichText, Rounding, Stroke, TextStyle, Ui, Vec2};

// Calibrated from confirmed tuner values:
// bg_depth_pct = 50 -> rgb(237, 241, 247)
// border_contrast_pct = 50 -> rgb(187, 198, 212)
// card_shadow_pct = 100 -> offset(0, 4), blur 12, alpha 0.14 (36/255)
pub const BG_APP: Color32 = Color32::from_rgb(237, 241, 247);
pub const BG_PANEL: Color32 = Color32::from_rgb(245, 248, 252);
pub const BG_CARD: Color32 = Color32::from_rgb(255, 255, 255);
pub const BG_SUBCARD: Color32 = Color32::from_rgb(244, 247, 251);
pub const BG_INPUT: Color32 = Color32::from_rgb(255, 255, 255);
pub const BG_HOVER: Color32 = Color32::from_rgb(230, 238, 250);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(187, 198, 212);
pub const BORDER_ACCENT: Color32 = Color32::from_rgb(59, 130, 246);
pub const ACCENT: Color32 = Color32::from_rgb(37, 99, 235);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(224, 236, 255);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(29, 78, 216);
pub const MINT: Color32 = Color32::from_rgb(13, 150, 104);
pub const ROSE: Color32 = Color32::from_rgb(220, 58, 90);
pub const TEXT_MAIN: Color32 = Color32::from_rgb(24, 32, 50);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(88, 102, 128);

pub const BODY_FONT_PX: f32 = 13.0;
pub const SUB_FONT_PX: f32 = 10.5;

pub fn bold_family() -> FontFamily {
    FontFamily::Name("korean_bold".into())
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

pub fn card_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: Vec2::new(0.0, 4.0),
        blur: 12.0,
        spread: 0.0,
        color: Color32::from_rgba_unmultiplied(15, 23, 42, 36),
    }
}

pub fn apply_studio_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.dark_mode = false;
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.faint_bg_color = BG_SUBCARD;
    visuals.override_text_color = Some(TEXT_MAIN);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.rounding = Rounding::same(7.0);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(241, 245, 250);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(244, 247, 252);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.rounding = Rounding::same(7.0);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);

    visuals.widgets.hovered.bg_fill = BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_ACCENT);
    visuals.widgets.hovered.rounding = Rounding::same(7.0);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);

    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.3_f32, ACCENT);
    visuals.widgets.active.rounding = Rounding::same(7.0);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, ACCENT_TEXT);

    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = Stroke::new(1.2_f32, ACCENT);
    visuals.window_rounding = Rounding::same(12.0);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.popup_shadow = card_shadow();
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(TextStyle::Body, FontId::proportional(BODY_FONT_PX));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(BODY_FONT_PX));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(SUB_FONT_PX));
    style.text_styles.insert(TextStyle::Heading, bold_font(15.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));
    style.spacing.item_spacing = Vec2::new(8.0, 7.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.spacing.window_margin = Margin::same(12.0);
    style.spacing.slider_width = 135.0;
    ctx.set_style(style);
}

pub fn studio_card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::same(10.0))
        .shadow(card_shadow())
        .inner_margin(Margin::same(12.0))
        .show(ui, add_contents)
        .inner
}

pub fn sub_card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::none()
        .fill(BG_SUBCARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(9.0))
        .show(ui, add_contents)
        .inner
}

pub fn primary_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).font(bold_font(BODY_FONT_PX)).color(Color32::WHITE))
            .fill(ACCENT)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(29, 78, 216)))
            .rounding(Rounding::same(7.0)),
    )
}

pub fn outline_accent_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).font(bold_font(BODY_FONT_PX)).color(ACCENT_TEXT))
            .fill(BG_CARD)
            .stroke(Stroke::new(1.2_f32, BORDER_ACCENT))
            .rounding(Rounding::same(7.0)),
    )
}

pub fn pill_chip(ui: &mut Ui, active: bool, label: &str) -> egui::Response {
    let fill = if active { ACCENT_SOFT } else { Color32::from_rgb(241, 245, 250) };
    let stroke = if active {
        Stroke::new(1.1_f32, BORDER_ACCENT)
    } else {
        Stroke::new(1.0_f32, BORDER_SUBTLE)
    };
    let text_col = if active { ACCENT_TEXT } else { Color32::from_rgb(71, 85, 105) };
    let font = if active { bold_font(11.5) } else { FontId::proportional(11.5) };
    ui.add(
        egui::Button::new(RichText::new(label).font(font).color(text_col))
            .fill(fill)
            .stroke(stroke)
            .rounding(Rounding::same(14.0)),
    )
}

pub fn nav_tab_button(ui: &mut Ui, active: bool, included_in_board: bool, label: &str) -> egui::Response {
    let text = if included_in_board {
        format!("● {label}")
    } else {
        label.to_string()
    };
    let fill = if active { ACCENT_SOFT } else { Color32::TRANSPARENT };
    let stroke = if active {
        Stroke::new(1.0_f32, BORDER_ACCENT)
    } else {
        Stroke::NONE
    };
    let text_col = if active {
        ACCENT_TEXT
    } else if included_in_board {
        MINT
    } else {
        TEXT_MUTED
    };
    let resp = ui.add(
        egui::Button::new(RichText::new(text).font(bold_font(BODY_FONT_PX)).color(text_col))
            .fill(fill)
            .stroke(stroke)
            .rounding(Rounding::same(8.0)),
    );
    if active {
        let r = resp.rect;
        ui.painter().line_segment(
            [
                egui::Pos2::new(r.min.x + 8.0, r.max.y - 1.5),
                egui::Pos2::new(r.max.x - 8.0, r.max.y - 1.5),
            ],
            Stroke::new(2.2_f32, ACCENT),
        );
    }
    resp
}

pub fn section_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).font(bold_font(14.5)).color(TEXT_MAIN));
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).size(SUB_FONT_PX).color(TEXT_MUTED));
    }
}
