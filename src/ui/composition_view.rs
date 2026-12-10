//! Scene Blocking (Drag move/resize + wheel foreground/background Z) & Flow Arrows canvas.

use crate::model::{FlowArrow, FlowArrowKind, ProjectData, SceneBlock};
use crate::ui::draw_texture_fit;
use crate::ui::theme::{pill_chip, section_title, studio_card, sub_card};
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, TextureHandle, Ui, Vec2};

pub struct CompositionUiState {
    pub tool_arrow: bool,
    pub arrow_kind: FlowArrowKind,
    pub selected_block_id: Option<String>,
    pub drag_mode_resize: bool,
    pub draft_arrow: Option<FlowArrow>,
}

impl Default for CompositionUiState {
    fn default() -> Self {
        Self {
            tool_arrow: false,
            arrow_kind: FlowArrowKind::Wind,
            selected_block_id: Some("blk_1".into()),
            drag_mode_resize: false,
            draft_arrow: None,
        }
    }
}

const BLOCK_PALETTE: [[u8; 3]; 6] = [
    [79, 134, 247],
    [139, 92, 246],
    [16, 185, 129],
    [245, 158, 11],
    [236, 72, 153],
    [6, 182, 212],
];

pub fn show_composition_and_flow(
    ui: &mut Ui,
    project: &mut ProjectData,
    state: &mut CompositionUiState,
    base_tex: Option<&TextureHandle>,
) -> bool {
    let mut changed = false;

    studio_card(ui, |ui| {
        ui.horizontal(|ui| {
            section_title(ui, "화면 배치 · 흐름 화살표", "");
            ui.separator();
            if pill_chip(ui, !state.tool_arrow, "배치 블록").clicked() {
                state.tool_arrow = false;
            }
            if pill_chip(ui, state.tool_arrow, "흐름 화살표").clicked() {
                state.tool_arrow = true;
            }
            if state.tool_arrow {
                ui.separator();
                for k in [FlowArrowKind::Wind, FlowArrowKind::Motion, FlowArrowKind::Gaze] {
                    if pill_chip(ui, state.arrow_kind == k, k.label_ko()).clicked() {
                        state.arrow_kind = k;
                    }
                }
                if ui.button("↶").on_hover_text("되돌리기").clicked() {
                    project.flow_arrows.pop();
                    changed = true;
                }
                if ui.button("비우기").clicked() {
                    project.flow_arrows.clear();
                    changed = true;
                }
            }
        });

        ui.label(
            egui::RichText::new("블록 드래그: 위치·우하단 크기 · 블록 위 휠: 전경/원경 · 화살표: 바람·액션·시선")
                .small()
                .color(Color32::from_rgb(148, 163, 184)),
        );

        ui.horizontal_top(|ui| {
            let canvas_w = (ui.available_width() - 220.0).clamp(320.0, 560.0);
            let canvas_h = canvas_w * 0.78;
            let (rect, response) = ui.allocate_exact_size(Vec2::new(canvas_w, canvas_h), Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 8.0, Color32::from_rgb(245, 248, 252));
            painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(213, 221, 233)));

            if let Some(tex) = base_tex {
                draw_texture_fit(&painter, rect.shrink(12.0), tex, 75);
            }

            // Thirds grid
            let g_stroke = Stroke::new(1.0_f32, Color32::from_rgb(220, 228, 239));
            for t in [1.0 / 3.0, 2.0 / 3.0] {
                painter.line_segment(
                    [Pos2::new(rect.min.x + rect.width() * t, rect.min.y), Pos2::new(rect.min.x + rect.width() * t, rect.max.y)],
                    g_stroke,
                );
                painter.line_segment(
                    [Pos2::new(rect.min.x, rect.min.y + rect.height() * t), Pos2::new(rect.max.x, rect.min.y + rect.height() * t)],
                    g_stroke,
                );
            }

            // Pointer interaction
            if state.tool_arrow {
                if response.drag_started() {
                    if let Some(p) = response.interact_pointer_pos() {
                        let nx = ((p.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                        let ny = ((p.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                        state.draft_arrow = Some(FlowArrow { kind: state.arrow_kind, points: vec![[nx, ny]] });
                    }
                }
                if response.dragged() {
                    if let (Some(arr), Some(p)) = (state.draft_arrow.as_mut(), response.interact_pointer_pos()) {
                        let nx = ((p.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                        let ny = ((p.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                        if arr.points.last().map_or(true, |l| (l[0] - nx).hypot(l[1] - ny) > 0.015) {
                            arr.points.push([nx, ny]);
                        }
                    }
                }
                if response.drag_stopped() {
                    if let Some(done) = state.draft_arrow.take() {
                        if done.points.len() >= 2 {
                            project.flow_arrows.push(done);
                            project.included.composition = true;
                            changed = true;
                        }
                    }
                }
            } else {
                if response.drag_started() || response.clicked() {
                    if let Some(p) = response.interact_pointer_pos() {
                        let nx = ((p.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                        let ny = ((p.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                        let mut sorted_idx: Vec<usize> = (0..project.scene_blocks.len()).collect();
                        sorted_idx.sort_by(|&a, &b| {
                            project.scene_blocks[b]
                                .z
                                .partial_cmp(&project.scene_blocks[a].z)
                                .unwrap_or(std::cmp::Ordering::Equal)
                        });
                        state.selected_block_id = None;
                        state.drag_mode_resize = false;
                        for idx in sorted_idx {
                            let b = &project.scene_blocks[idx];
                            if nx >= b.x && nx <= b.x + b.w && ny >= b.y && ny <= b.y + b.h {
                                state.selected_block_id = Some(b.id.clone());
                                state.drag_mode_resize =
                                    (nx - (b.x + b.w)).abs() < 0.05 && (ny - (b.y + b.h)).abs() < 0.05;
                                break;
                            }
                        }
                    }
                }
                if response.dragged() {
                    let d = response.drag_delta();
                    let dx = d.x / rect.width();
                    let dy = d.y / rect.height();
                    if let Some(sel_id) = &state.selected_block_id {
                        if let Some(b) = project.scene_blocks.iter_mut().find(|b| &b.id == sel_id) {
                            if state.drag_mode_resize {
                                b.w = (b.w + dx).clamp(0.08, 1.0 - b.x);
                                b.h = (b.h + dy).clamp(0.08, 1.0 - b.y);
                            } else {
                                b.x = (b.x + dx).clamp(0.0, 1.0 - b.w);
                                b.y = (b.y + dy).clamp(0.0, 1.0 - b.h);
                            }
                            project.included.composition = true;
                            changed = true;
                        }
                    }
                }
                if response.hovered() {
                    let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll_y.abs() > 0.1 {
                        if let Some(sel_id) = &state.selected_block_id {
                            if let Some(b) = project.scene_blocks.iter_mut().find(|b| &b.id == sel_id) {
                                let step = if scroll_y > 0.0 { 0.2 } else { -0.2 };
                                b.z = ((b.z + step).clamp(-1.0, 1.0) * 100.0).round() / 100.0;
                                project.included.composition = true;
                                changed = true;
                            }
                        }
                    }
                }
            }

            // Draw blocks sorted back-to-front
            let mut sorted_blocks = project.scene_blocks.clone();
            sorted_blocks.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));
            for b in &sorted_blocks {
                let brect = Rect::from_min_size(
                    Pos2::new(rect.min.x + b.x * rect.width(), rect.min.y + b.y * rect.height()),
                    Vec2::new(b.w * rect.width(), b.h * rect.height()),
                );
                let alpha = if b.z >= 0.35 { 105 } else if b.z <= -0.35 { 45 } else { 72 };
                let is_sel = state.selected_block_id.as_deref() == Some(b.id.as_str());
                painter.rect_filled(brect, 6.0, Color32::from_rgba_unmultiplied(b.rgb[0], b.rgb[1], b.rgb[2], alpha));
                painter.rect_stroke(
                    brect,
                    6.0,
                    Stroke::new(
                        if is_sel { 2.6_f32 } else { 1.6_f32 },
                        if is_sel { Color32::from_rgb(15, 23, 42) } else { Color32::from_rgb(b.rgb[0], b.rgb[1], b.rgb[2]) },
                    ),
                );
                let depth_lbl = if b.z >= 0.35 { "전경" } else if b.z <= -0.35 { "원경" } else { "중경" };
                let lbl_bg = Rect::from_min_size(Pos2::new(brect.min.x + 6.0, brect.min.y + 6.0), Vec2::new((brect.width() - 12.0).min(130.0), 20.0));
                painter.rect_filled(lbl_bg, 4.0, Color32::from_rgba_unmultiplied(15, 23, 42, 200));
                painter.text(
                    Pos2::new(brect.min.x + 11.0, brect.min.y + 9.0),
                    egui::Align2::LEFT_TOP,
                    format!("{} ({depth_lbl})", b.label),
                    FontId::proportional(11.5),
                    Color32::WHITE,
                );
                if is_sel {
                    let handle = Rect::from_min_size(Pos2::new(brect.max.x - 10.0, brect.max.y - 10.0), Vec2::splat(10.0));
                    painter.rect_filled(handle, 2.0, Color32::from_rgb(15, 23, 42));
                }
            }

            // Draw arrows
            let draw_arrow = |a: &FlowArrow| {
                if a.points.len() < 2 {
                    return;
                }
                let rgb = a.kind.rgb();
                let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                for win in a.points.windows(2) {
                    let p0 = Pos2::new(rect.min.x + win[0][0] * rect.width(), rect.min.y + win[0][1] * rect.height());
                    let p1 = Pos2::new(rect.min.x + win[1][0] * rect.width(), rect.min.y + win[1][1] * rect.height());
                    painter.line_segment([p0, p1], Stroke::new(3.5_f32, col));
                }
                let last = *a.points.last().unwrap();
                let prev = a.points[a.points.len().saturating_sub(3)];
                let ex = rect.min.x + last[0] * rect.width();
                let ey = rect.min.y + last[1] * rect.height();
                let ang = ((last[1] - prev[1]) * rect.height()).atan2((last[0] - prev[0]) * rect.width());
                let hlen = 13.0;
                let tip = Pos2::new(ex, ey);
                let p_left = Pos2::new(ex - hlen * (ang - 0.5).cos(), ey - hlen * (ang - 0.5).sin());
                let p_right = Pos2::new(ex - hlen * (ang + 0.5).cos(), ey - hlen * (ang + 0.5).sin());
                painter.add(egui::Shape::convex_polygon(vec![tip, p_left, p_right], col, Stroke::NONE));
            };
            for a in &project.flow_arrows {
                draw_arrow(a);
            }
            if let Some(a) = &state.draft_arrow {
                draw_arrow(a);
            }

            // Side inspector
            ui.vertical(|ui| {
                ui.set_min_width(195.0);
                if ui.button("+ 요소 추가").clicked() {
                    let idx = project.scene_blocks.len();
                    let id = format!("blk_{}", idx + 1);
                    project.scene_blocks.push(SceneBlock {
                        id: id.clone(),
                        label: format!("요소 {}", idx + 1),
                        x: 0.20 + (idx % 3) as f32 * 0.12,
                        y: 0.22 + (idx % 2) as f32 * 0.14,
                        w: 0.24,
                        h: 0.30,
                        z: 0.0,
                        rgb: BLOCK_PALETTE[idx % BLOCK_PALETTE.len()],
                    });
                    state.selected_block_id = Some(id);
                    state.tool_arrow = false;
                    project.included.composition = true;
                    changed = true;
                }

                ui.add_space(6.0);
                let mut remove_id: Option<String> = None;
                if let Some(sel_id) = state.selected_block_id.clone() {
                    if let Some(b) = project.scene_blocks.iter_mut().find(|b| b.id == sel_id) {
                        sub_card(ui, |ui| {
                            ui.strong("선택 요소");
                            if ui.text_edit_singleline(&mut b.label).changed() {
                                changed = true;
                            }
                            ui.label("원근 깊이");
                            if ui.add(egui::Slider::new(&mut b.z, -1.0..=1.0).step_by(0.1)).changed() {
                                project.included.composition = true;
                                changed = true;
                            }
                            if ui.button("삭제").clicked() {
                                remove_id = Some(sel_id);
                            }
                        });
                    }
                }
                if let Some(rid) = remove_id {
                    project.scene_blocks.retain(|b| b.id != rid);
                    state.selected_block_id = None;
                    changed = true;
                }

                ui.add_space(6.0);
                ui.strong(format!("배치 목록 ({})", project.scene_blocks.len()));
                for b in &project.scene_blocks {
                    let is_sel = state.selected_block_id.as_deref() == Some(b.id.as_str());
                    if ui.selectable_label(is_sel, &b.label).clicked() {
                        state.selected_block_id = Some(b.id.clone());
                    }
                }
            });
        });
    });

    changed
}
