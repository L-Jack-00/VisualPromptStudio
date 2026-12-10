//! Real-time native Rust interactive Cutout Studio modal
//! Features: Zoom (wheel), Pan (right-drag), live brush circle & eyedropper swatch cursor,
//! step-by-step Ctrl+Z / Ctrl+Y undo stack, Enter to confirm, Esc to cancel.

use crate::clipboard_io::rgba_to_egui_color_image;
use crate::cutout::{apply_cutout, paint_mask_circle};
use crate::model::{rgb_to_hex, ChromaKey, CutoutSettings};
use crate::ui::draw_checkerboard;
use crate::ui::theme::{pill_chip, primary_button, sub_card, MINT, ROSE, TEXT_MUTED};
use egui::{Color32, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use image::{imageops::FilterType, RgbaImage};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CutoutTool {
    Eyedropper,
    Erase,
    Restore,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PreviewBackdrop {
    Checker,
    Dark,
    BlueCheck,
}

pub struct CutoutSession {
    pub edit_frame_id: Option<String>,
    pub title: String,
    pub label: String,
    pub raw_image: RgbaImage,
    pub work_image: RgbaImage,
    pub manual_mask: Vec<i8>,
    pub mask_undo: Vec<Vec<i8>>,
    pub mask_redo: Vec<Vec<i8>>,
    pub settings: CutoutSettings,
    pub tool: CutoutTool,
    pub brush_radius: f32,
    pub backdrop: PreviewBackdrop,
    pub show_original: bool,
    pub zoom: f32,
    pub pan: Vec2,
    pub preview_tex: Option<TextureHandle>,
    pub dirty: bool,
}

impl CutoutSession {
    pub fn new(
        edit_frame_id: Option<String>,
        title: String,
        label: String,
        raw_image: RgbaImage,
        settings: CutoutSettings,
    ) -> Self {
        let (w, h) = raw_image.dimensions();
        let max_dim = 900u32;
        let work_image = if w.max(h) > max_dim {
            let scale = max_dim as f32 / w.max(h) as f32;
            image::imageops::resize(
                &raw_image,
                ((w as f32 * scale).round() as u32).max(1),
                ((h as f32 * scale).round() as u32).max(1),
                FilterType::Triangle,
            )
        } else {
            raw_image.clone()
        };
        let total = (work_image.width() as usize) * (work_image.height() as usize);
        Self {
            edit_frame_id,
            title,
            label,
            raw_image,
            work_image,
            manual_mask: vec![0i8; total],
            mask_undo: Vec::new(),
            mask_redo: Vec::new(),
            settings,
            tool: CutoutTool::Eyedropper,
            brush_radius: 18.0,
            backdrop: PreviewBackdrop::BlueCheck,
            show_original: false,
            zoom: 1.0,
            pan: Vec2::ZERO,
            preview_tex: None,
            dirty: true,
        }
    }

    pub fn push_mask_snapshot(&mut self) {
        self.mask_undo.push(self.manual_mask.clone());
        if self.mask_undo.len() > 25 {
            self.mask_undo.remove(0);
        }
        self.mask_redo.clear();
    }

    pub fn undo_mask(&mut self) -> bool {
        if let Some(prev) = self.mask_undo.pop() {
            self.mask_redo.push(self.manual_mask.clone());
            self.manual_mask = prev;
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn redo_mask(&mut self) -> bool {
        if let Some(next) = self.mask_redo.pop() {
            self.mask_undo.push(self.manual_mask.clone());
            self.manual_mask = next;
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn render_final_image(&self) -> RgbaImage {
        let has_manual = self.manual_mask.iter().any(|&v| v != 0);
        if !has_manual && self.raw_image.dimensions() != self.work_image.dimensions() {
            apply_cutout(&self.raw_image, &self.settings, None)
        } else {
            apply_cutout(&self.work_image, &self.settings, Some(&self.manual_mask))
        }
    }
}

pub enum CutoutModalResult {
    KeepOpen,
    Cancel,
    Confirm,
}

pub fn show_cutout_modal(ctx: &egui::Context, session: &mut CutoutSession) -> CutoutModalResult {
    let mut result = CutoutModalResult::KeepOpen;

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return CutoutModalResult::Cancel;
    }
    if !ctx.wants_keyboard_input() {
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            return CutoutModalResult::Confirm;
        }
        if ctx.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z)) {
            session.undo_mask();
        }
        if ctx.input(|i| {
            (i.modifiers.ctrl && i.key_pressed(egui::Key::Y))
                || (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Z))
        }) {
            session.redo_mask();
        }
    }

    if session.dirty || session.preview_tex.is_none() {
        let shown = if session.show_original {
            session.work_image.clone()
        } else {
            apply_cutout(&session.work_image, &session.settings, Some(&session.manual_mask))
        };
        let ci = rgba_to_egui_color_image(&shown);
        session.preview_tex = Some(ctx.load_texture("cutout_preview_tex", ci, TextureOptions::LINEAR));
        session.dirty = false;
    }

    egui::Window::new(&session.title)
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_size(Vec2::new(960.0, 650.0))
        .show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                // Left: Interactive zoomable preview canvas
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        if pill_chip(ui, session.tool == CutoutTool::Eyedropper, "스포이드").clicked() {
                            session.tool = CutoutTool::Eyedropper;
                        }
                        if pill_chip(ui, session.tool == CutoutTool::Erase, "지우기").clicked() {
                            session.tool = CutoutTool::Erase;
                        }
                        if pill_chip(ui, session.tool == CutoutTool::Restore, "살리기").clicked() {
                            session.tool = CutoutTool::Restore;
                        }
                        if session.tool != CutoutTool::Eyedropper {
                            ui.add(egui::Slider::new(&mut session.brush_radius, 3.0..=64.0).text("크기"));
                        }
                        if ui
                            .add_enabled(!session.mask_undo.is_empty(), egui::Button::new("↶"))
                            .on_hover_text("브러시 되돌리기 (Ctrl+Z)")
                            .clicked()
                        {
                            session.undo_mask();
                        }
                        if ui
                            .add_enabled(!session.mask_redo.is_empty(), egui::Button::new("↷"))
                            .on_hover_text("다시 실행 (Ctrl+Y)")
                            .clicked()
                        {
                            session.redo_mask();
                        }
                        if ui.button("브러시 초기화").clicked() {
                            session.push_mask_snapshot();
                            session.manual_mask.fill(0);
                            session.dirty = true;
                        }
                    });

                    ui.horizontal(|ui| {
                        if pill_chip(ui, session.backdrop == PreviewBackdrop::Checker, "투명").clicked() {
                            session.backdrop = PreviewBackdrop::Checker;
                        }
                        if pill_chip(ui, session.backdrop == PreviewBackdrop::Dark, "다크").clicked() {
                            session.backdrop = PreviewBackdrop::Dark;
                        }
                        if pill_chip(ui, session.backdrop == PreviewBackdrop::BlueCheck, "누끼 검사").clicked() {
                            session.backdrop = PreviewBackdrop::BlueCheck;
                        }
                        if pill_chip(ui, session.show_original, "원본 비교").clicked() {
                            session.show_original = !session.show_original;
                            session.dirty = true;
                        }
                        ui.separator();
                        ui.label(egui::RichText::new(format!("{:.0}%", session.zoom * 100.0)).small().color(TEXT_MUTED));
                        if ui.small_button("1:1").on_hover_text("확대·위치 초기화").clicked() {
                            session.zoom = 1.0;
                            session.pan = Vec2::ZERO;
                        }
                    });

                    ui.label(
                        egui::RichText::new("휠: 확대/축소 · 우클릭 드래그: 화면 이동 · Enter: 저장 · Esc: 닫기")
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );

                    let side = 510.0;
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
                    let painter = ui.painter_at(rect);

                    // Wheel zoom & right-drag pan
                    if response.hovered() {
                        let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
                        if scroll_y.abs() > 0.1 {
                            let factor = if scroll_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
                            session.zoom = (session.zoom * factor).clamp(0.5, 6.0);
                        }
                    }
                    if response.dragged_by(egui::PointerButton::Secondary)
                        || response.dragged_by(egui::PointerButton::Middle)
                    {
                        session.pan += response.drag_delta();
                    }

                    match session.backdrop {
                        PreviewBackdrop::Checker => draw_checkerboard(&painter, rect, 14.0),
                        PreviewBackdrop::Dark => {
                            painter.rect_filled(rect, 6.0, Color32::from_rgb(13, 17, 26));
                        }
                        PreviewBackdrop::BlueCheck => {
                            painter.rect_filled(rect, 6.0, Color32::from_rgb(71, 155, 230));
                        }
                    }

                    let (iw, ih) = session.work_image.dimensions();
                    let fit_scale = (rect.width() / iw as f32).min(rect.height() / ih as f32);
                    let total_scale = fit_scale * session.zoom;
                    let draw_size = Vec2::new(iw as f32 * total_scale, ih as f32 * total_scale);
                    let img_rect = Rect::from_center_size(rect.center() + session.pan, draw_size);

                    if let Some(tex) = &session.preview_tex {
                        painter.image(
                            tex.id(),
                            img_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }

                    let map_to_px = |p: Pos2| -> Option<(u32, u32)> {
                        if !img_rect.contains(p) {
                            return None;
                        }
                        let x = (((p.x - img_rect.min.x) / img_rect.width()) * iw as f32)
                            .clamp(0.0, (iw - 1) as f32) as u32;
                        let y = (((p.y - img_rect.min.y) / img_rect.height()) * ih as f32)
                            .clamp(0.0, (ih - 1) as f32) as u32;
                        Some((x, y))
                    };

                    // Primary pointer tool actions
                    if session.tool == CutoutTool::Eyedropper && response.clicked_by(egui::PointerButton::Primary) {
                        if let Some((px, py)) = response.interact_pointer_pos().and_then(map_to_px) {
                            let c = session.work_image.get_pixel(px, py).0;
                            session.settings.enabled = true;
                            session.settings.chroma_key = ChromaKey::Custom;
                            session.settings.custom_rgb = [c[0], c[1], c[2]];
                            session.show_original = false;
                            session.dirty = true;
                        }
                    } else if session.tool != CutoutTool::Eyedropper {
                        if response.drag_started_by(egui::PointerButton::Primary)
                            || response.clicked_by(egui::PointerButton::Primary)
                        {
                            session.push_mask_snapshot();
                        }
                        if response.dragged_by(egui::PointerButton::Primary)
                            || response.clicked_by(egui::PointerButton::Primary)
                        {
                            if let Some((px, py)) = response.interact_pointer_pos().and_then(map_to_px) {
                                let val = if session.tool == CutoutTool::Restore { 1 } else { -1 };
                                paint_mask_circle(
                                    &mut session.manual_mask,
                                    iw,
                                    ih,
                                    px as f32,
                                    py as f32,
                                    session.brush_radius,
                                    val,
                                );
                                session.show_original = false;
                                session.dirty = true;
                            }
                        }
                    }

                    // Live brush circle / eyedropper swatch cursor on hover
                    if let Some(hover_p) = response.hover_pos() {
                        if rect.contains(hover_p) {
                            match session.tool {
                                CutoutTool::Eyedropper => {
                                    painter.line_segment(
                                        [Pos2::new(hover_p.x - 8.0, hover_p.y), Pos2::new(hover_p.x + 8.0, hover_p.y)],
                                        Stroke::new(1.4_f32, Color32::WHITE),
                                    );
                                    painter.line_segment(
                                        [Pos2::new(hover_p.x, hover_p.y - 8.0), Pos2::new(hover_p.x, hover_p.y + 8.0)],
                                        Stroke::new(1.4_f32, Color32::WHITE),
                                    );
                                    if let Some((px, py)) = map_to_px(hover_p) {
                                        let c = session.work_image.get_pixel(px, py).0;
                                        let swatch = Rect::from_min_size(hover_p + Vec2::new(12.0, 12.0), Vec2::splat(18.0));
                                        painter.rect_filled(swatch, 4.0, Color32::from_rgb(c[0], c[1], c[2]));
                                        painter.rect_stroke(swatch, 4.0, Stroke::new(1.5_f32, Color32::WHITE));
                                    }
                                }
                                CutoutTool::Erase | CutoutTool::Restore => {
                                    let screen_r = (session.brush_radius * total_scale).max(3.0);
                                    let ring_col = if session.tool == CutoutTool::Restore { MINT } else { ROSE };
                                    painter.circle_stroke(hover_p, screen_r + 1.0, Stroke::new(1.2_f32, Color32::from_rgb(10, 14, 22)));
                                    painter.circle_stroke(hover_p, screen_r, Stroke::new(1.8_f32, ring_col));
                                }
                            }
                        }
                    }
                });

                ui.add_space(10.0);

                // Right: Live Cutout Sliders
                ui.vertical(|ui| {
                    ui.set_min_width(350.0);
                    sub_card(ui, |ui| {
                        ui.strong("프레임 이름");
                        ui.text_edit_singleline(&mut session.label);
                    });

                    ui.add_space(4.0);
                    sub_card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong("빠른 프리셋");
                            if ui.checkbox(&mut session.settings.enabled, "누끼 켜기").changed() {
                                session.dirty = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            if pill_chip(ui, false, "약하게").clicked() {
                                session.settings.enabled = true;
                                session.settings.tolerance = 36;
                                session.settings.edge_softness = 12;
                                session.settings.edge_shrink = 0;
                                session.settings.despill = 0.55;
                                session.settings.remove_enclosed_pockets = false;
                                session.dirty = true;
                            }
                            if pill_chip(ui, false, "표준").clicked() {
                                session.settings.enabled = true;
                                session.settings.tolerance = 58;
                                session.settings.edge_softness = 18;
                                session.settings.edge_shrink = 0;
                                session.settings.despill = 0.75;
                                session.settings.remove_enclosed_pockets = true;
                                session.dirty = true;
                            }
                            if pill_chip(ui, false, "강하게").clicked() {
                                session.settings.enabled = true;
                                session.settings.tolerance = 88;
                                session.settings.edge_softness = 22;
                                session.settings.edge_shrink = 1;
                                session.settings.despill = 0.95;
                                session.settings.remove_enclosed_pockets = true;
                                session.dirty = true;
                            }
                        });
                    });

                    ui.add_space(4.0);
                    sub_card(ui, |ui| {
                        ui.strong("배경색");
                        ui.horizontal_wrapped(|ui| {
                            for ck in [
                                ChromaKey::Auto,
                                ChromaKey::Green,
                                ChromaKey::Magenta,
                                ChromaKey::Blue,
                                ChromaKey::White,
                                ChromaKey::Custom,
                            ] {
                                if pill_chip(ui, session.settings.chroma_key == ck, ck.label_ko()).clicked() {
                                    session.settings.enabled = true;
                                    session.settings.chroma_key = ck;
                                    session.dirty = true;
                                }
                            }
                        });
                        if session.settings.chroma_key == ChromaKey::Custom {
                            ui.horizontal(|ui| {
                                if ui.color_edit_button_srgb(&mut session.settings.custom_rgb).changed() {
                                    session.dirty = true;
                                }
                                ui.label(rgb_to_hex(session.settings.custom_rgb));
                            });
                        }
                    });

                    ui.add_space(4.0);
                    sub_card(ui, |ui| {
                        ui.label("누끼 강도 (허용 오차)");
                        if ui.add(egui::Slider::new(&mut session.settings.tolerance, 5..=160)).changed() {
                            session.settings.enabled = true;
                            session.dirty = true;
                        }

                        ui.label("경계 축소 / 확장 (테두리 깎기)");
                        if ui.add(egui::Slider::new(&mut session.settings.edge_shrink, -2..=4).suffix("px")).changed() {
                            session.dirty = true;
                        }

                        ui.label("경계 부드러움");
                        if ui.add(egui::Slider::new(&mut session.settings.edge_softness, 0..=40)).changed() {
                            session.dirty = true;
                        }

                        ui.label("색 번짐 제거 (디스필)");
                        if ui.add(egui::Slider::new(&mut session.settings.despill, 0.0..=1.0).step_by(0.05)).changed() {
                            session.dirty = true;
                        }

                        if ui
                            .checkbox(&mut session.settings.remove_enclosed_pockets, "내부 배경 포켓 제거 (팔·머리 사이)")
                            .changed()
                        {
                            session.dirty = true;
                        }

                        if ui.button("기본값 복원").clicked() {
                            session.settings = CutoutSettings::default();
                            session.dirty = true;
                        }
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("취소 (Esc)").clicked() {
                            result = CutoutModalResult::Cancel;
                        }
                        if primary_button(ui, "적용 · 저장 (Enter)").clicked() {
                            result = CutoutModalResult::Confirm;
                        }
                    });
                });
            });
        });

    result
}
