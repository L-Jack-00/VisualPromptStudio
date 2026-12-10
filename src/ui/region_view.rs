//! Multi-Color Localized Region Markup & Reference Image Pinning canvas.

use crate::model::{MarkupOp, ProjectData, RegionColor};
use crate::ui::{draw_checkerboard, draw_texture_fit};
use crate::ui::theme::{pill_chip, section_title, studio_card, sub_card};
use egui::{Color32, Pos2, Rect, Sense, Stroke, TextureHandle, Ui, Vec2};
use std::collections::HashMap;

pub struct RegionUiState {
    pub active_color: RegionColor,
    pub tool_box: bool,
    pub tool_erase: bool,
    pub brush_size: f32,
    pub draft_op: Option<MarkupOp>,
}

impl Default for RegionUiState {
    fn default() -> Self {
        Self {
            active_color: RegionColor::Red,
            tool_box: false,
            tool_erase: false,
            brush_size: 26.0,
            draft_op: None,
        }
    }
}

pub enum RegionAction {
    None,
    PickRefImage(RegionColor),
    ClearRefImage(RegionColor),
}

pub fn show_region_and_refs(
    ui: &mut Ui,
    project: &mut ProjectData,
    state: &mut RegionUiState,
    base_tex: Option<&TextureHandle>,
    ref_textures: &HashMap<String, TextureHandle>,
) -> (bool, RegionAction) {
    let mut changed = false;
    let mut action = RegionAction::None;

    studio_card(ui, |ui| {
        ui.horizontal(|ui| {
            section_title(ui, "부분 수정 · 참고 연결", "");
            ui.separator();
            for c in RegionColor::ALL {
                let rgb = c.rgb();
                let active = !state.tool_erase && state.active_color == c;
                let txt_col = if active { Color32::WHITE } else { Color32::from_rgb(30, 41, 59) };
                let btn = egui::Button::new(egui::RichText::new(c.label_ko()).color(txt_col)).fill(if active {
                    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
                } else {
                    Color32::from_rgb(237, 242, 248)
                });
                if ui.add(btn).clicked() {
                    state.active_color = c;
                    state.tool_erase = false;
                }
            }
            ui.separator();
            if pill_chip(ui, !state.tool_box && !state.tool_erase, "브러시").clicked() {
                state.tool_box = false;
                state.tool_erase = false;
            }
            if pill_chip(ui, state.tool_box && !state.tool_erase, "박스").clicked() {
                state.tool_box = true;
                state.tool_erase = false;
            }
            if pill_chip(ui, state.tool_erase, "지우개").clicked() {
                state.tool_erase = !state.tool_erase;
            }
            ui.add(egui::Slider::new(&mut state.brush_size, 8.0..=64.0).show_value(false));
            if ui.button("↶").on_hover_text("되돌리기").clicked() {
                project.region_ops.pop();
                changed = true;
            }
            if ui.button("비우기").clicked() {
                project.region_ops.clear();
                changed = true;
            }
        });

        ui.label(
            egui::RichText::new("바꿀 부위만 색으로 칠하고, 오른쪽에 수정 내용이나 참고 이미지를 연결하세요.")
                .small()
                .color(Color32::from_rgb(148, 163, 184)),
        );

        ui.horizontal_top(|ui| {
            let side = (ui.available_width() - 270.0).clamp(300.0, 480.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::drag());
            let painter = ui.painter_at(rect);
            draw_checkerboard(&painter, rect, 14.0);
            if let Some(tex) = base_tex {
                draw_texture_fit(&painter, rect, tex, 255);
            } else {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "상단에서 기준 이미지를 먼저 올려주세요",
                    egui::FontId::proportional(13.0),
                    Color32::from_rgb(148, 163, 184),
                );
            }

            if response.drag_started() {
                if let Some(p) = response.interact_pointer_pos() {
                    let nx = ((p.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                    let ny = ((p.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                    state.draft_op = Some(MarkupOp {
                        color: state.active_color,
                        is_box: state.tool_box,
                        is_erase: state.tool_erase,
                        size: state.brush_size,
                        points: vec![[nx, ny]],
                    });
                }
            }
            if response.dragged() {
                if let (Some(op), Some(p)) = (state.draft_op.as_mut(), response.interact_pointer_pos()) {
                    let nx = ((p.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                    let ny = ((p.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                    if op.is_box {
                        if op.points.len() == 1 {
                            op.points.push([nx, ny]);
                        } else {
                            op.points[1] = [nx, ny];
                        }
                    } else {
                        op.points.push([nx, ny]);
                    }
                }
            }
            if response.drag_stopped() {
                if let Some(done) = state.draft_op.take() {
                    project.region_ops.push(done);
                    project.included.region_edit = true;
                    changed = true;
                }
            }

            let draw_op = |op: &MarkupOp| {
                if op.is_erase || op.points.is_empty() {
                    return;
                }
                let rgb = op.color.rgb();
                let fill = Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 115);
                let stroke = Stroke::new(2.0_f32, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                if op.is_box && op.points.len() >= 2 {
                    let p0 = Pos2::new(rect.min.x + op.points[0][0] * rect.width(), rect.min.y + op.points[0][1] * rect.height());
                    let p1 = Pos2::new(rect.min.x + op.points[1][0] * rect.width(), rect.min.y + op.points[1][1] * rect.height());
                    let br = Rect::from_two_pos(p0, p1);
                    painter.rect_filled(br, 3.0, fill);
                    painter.rect_stroke(br, 3.0, stroke);
                } else {
                    for win in op.points.windows(2) {
                        let p0 = Pos2::new(rect.min.x + win[0][0] * rect.width(), rect.min.y + win[0][1] * rect.height());
                        let p1 = Pos2::new(rect.min.x + win[1][0] * rect.width(), rect.min.y + win[1][1] * rect.height());
                        painter.line_segment([p0, p1], Stroke::new(op.size, fill));
                    }
                }
            };
            for op in &project.region_ops {
                draw_op(op);
            }
            if let Some(op) = &state.draft_op {
                draw_op(op);
            }

            // Side region instructions + reference pins
            ui.vertical(|ui| {
                ui.set_min_width(245.0);
                for slot in &mut project.region_slots {
                    let rgb = slot.color.rgb();
                    let painted = project.region_ops.iter().any(|o| !o.is_erase && o.color == slot.color);
                    sub_card(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(dot_rect.center(), 5.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                            ui.strong(format!("{} 영역", slot.color.label_ko()));
                            if painted {
                                ui.label(egui::RichText::new("칠해짐").small().color(Color32::from_rgb(13, 150, 104)));
                            }
                        });
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut slot.instruction)
                                    .hint_text("예: 눈 감고 미소 / 검 대신 지팡이")
                                    .desired_width(220.0),
                            )
                            .changed()
                        {
                            project.included.region_edit = true;
                            changed = true;
                        }
                        ui.horizontal(|ui| {
                            if ui.button("참고 이미지 연결").clicked() {
                                action = RegionAction::PickRefImage(slot.color);
                            }
                            if let Some(fname) = &slot.ref_image_file {
                                if let Some(rtex) = ref_textures.get(fname) {
                                    ui.image((rtex.id(), Vec2::splat(26.0)));
                                }
                                if ui.button("해제").clicked() {
                                    action = RegionAction::ClearRefImage(slot.color);
                                }
                            }
                        });
                    });
                }
            });
        });
    });

    (changed, action)
}
