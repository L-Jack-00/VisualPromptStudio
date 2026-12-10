//! 2.5D Pose Skeleton Canvas (Undo/Redo, Mirror, Bone-Length Lock, Whole Move/Scale, Wheel Z) & Expression Sketch Pad.

use crate::model::{
    builtin_pose_presets, depth_scale, joint_label_ko, shade_rgb_by_depth, Joint3D, ProjectData,
    SkeletonPose, SketchStroke,
};
use crate::ui::draw_texture_fit;
use crate::ui::theme::{pill_chip, section_title, studio_card, sub_card, BORDER_SUBTLE, SUB_FONT_PX, TEXT_MUTED};
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, TextureHandle, Ui, Vec2};

pub struct SkeletonUiState {
    pub selected_joint: Option<String>,
    pub dragging_joint: Option<String>,
    pub dragging_whole: bool,
    pub keep_bone_length: bool,
    pub dark_pose_canvas: bool,
    pub show_torso_silhouette: bool,
    pub show_ref: bool,
    pub show_onion: bool,
    pub ref_opacity: f32,
    pub preset_name_input: String,
    pub undo_stack: Vec<SkeletonPose>,
    pub redo_stack: Vec<SkeletonPose>,
    pub expr_color: [u8; 3],
    pub expr_width: f32,
    pub expr_eraser: bool,
    pub expr_focus_head: bool,
    pub active_expr_stroke: Option<SketchStroke>,
}

impl Default for SkeletonUiState {
    fn default() -> Self {
        Self {
            selected_joint: Some("right_wrist".into()),
            dragging_joint: None,
            dragging_whole: false,
            keep_bone_length: true,
            dark_pose_canvas: false,
            show_torso_silhouette: true,
            show_ref: true,
            show_onion: true,
            ref_opacity: 0.28,
            preset_name_input: String::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            expr_color: [30, 36, 52],
            expr_width: 4.0,
            expr_eraser: false,
            expr_focus_head: true,
            active_expr_stroke: None,
        }
    }
}

impl SkeletonUiState {
    pub fn push_undo(&mut self, current: &SkeletonPose) {
        self.undo_stack.push(current.clone());
        if self.undo_stack.len() > 40 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, pose: &mut SkeletonPose) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(pose.clone());
            *pose = prev;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self, pose: &mut SkeletonPose) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(pose.clone());
            *pose = next;
            true
        } else {
            false
        }
    }
}

const EXPR_TAGS: [&str; 10] = [
    "미소",
    "환한 웃음",
    "화남",
    "깜짝 놀람",
    "윙크",
    "울먹임",
    "당황(땀)",
    "진지함",
    "볼터치",
    "멍함",
];

const EXPR_COLORS: [(&str, [u8; 3]); 4] = [
    ("선화", [30, 36, 52]),
    ("홍조", [255, 92, 138]),
    ("땀·눈물", [56, 189, 248]),
    ("반짝임", [250, 204, 21]),
];

pub fn show_pose_and_expression(
    ui: &mut Ui,
    project: &mut ProjectData,
    state: &mut SkeletonUiState,
    base_tex: Option<&TextureHandle>,
    onion_tex: Option<&TextureHandle>,
) -> bool {
    let mut changed = false;

    // Keyboard Undo/Redo for Pose
    if !ui.ctx().wants_keyboard_input() {
        let undo_hit = ui.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z));
        let redo_hit = ui.input(|i| {
            (i.modifiers.ctrl && i.key_pressed(egui::Key::Y))
                || (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Z))
        });
        if undo_hit && state.undo(&mut project.active_pose) {
            changed = true;
        }
        if redo_hit && state.redo(&mut project.active_pose) {
            changed = true;
        }
    }

    ui.columns(2, |cols| {
        // Left: 2.5D Pose Skeleton
        studio_card(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                section_title(ui, "2.5D 포즈", "");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("깊이 0").on_hover_text("모든 관절 앞/뒤 초기화").clicked() {
                        state.push_undo(&project.active_pose);
                        for j in project.active_pose.joints.values_mut() {
                            j.z = 0.0;
                        }
                        changed = true;
                    }
                    if ui.button("좌우 반전").clicked() {
                        state.push_undo(&project.active_pose);
                        project.active_pose.mirror_horizontal();
                        changed = true;
                    }
                    if ui
                        .add_enabled(!state.redo_stack.is_empty(), egui::Button::new("↷"))
                        .on_hover_text("다시 실행 (Ctrl+Y)")
                        .clicked()
                    {
                        if state.redo(&mut project.active_pose) {
                            changed = true;
                        }
                    }
                    if ui
                        .add_enabled(!state.undo_stack.is_empty(), egui::Button::new("↶"))
                        .on_hover_text("되돌리기 (Ctrl+Z)")
                        .clicked()
                    {
                        if state.undo(&mut project.active_pose) {
                            changed = true;
                        }
                    }
                });
            });
            ui.label(
                egui::RichText::new("좌드래그: 관절 · 우드래그: 전체 이동 · 휠: 앞/뒤(Z) · Shift+휠: 미세 · Alt+드래그: 하위 관절")
                    .size(SUB_FONT_PX)
                    .color(TEXT_MUTED),
            );

            ui.horizontal_wrapped(|ui| {
                for preset in builtin_pose_presets()
                    .into_iter()
                    .chain(project.custom_presets.clone().into_iter())
                {
                    let active = project.active_pose.id == preset.id;
                    if pill_chip(ui, active, &preset.name).clicked() {
                        state.push_undo(&project.active_pose);
                        project.active_pose = preset;
                        changed = true;
                    }
                }
            });

            let side = ui.available_width().clamp(280.0, 445.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
            let painter = ui.painter_at(rect);

            let dark = state.dark_pose_canvas;
            painter.rect_filled(
                rect,
                8.0,
                if dark { Color32::from_rgb(16, 21, 34) } else { Color32::from_rgb(248, 250, 253) },
            );
            painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, BORDER_SUBTLE));
            let grid_stroke = Stroke::new(
                1.0_f32,
                if dark { Color32::from_rgba_unmultiplied(255, 255, 255, 14) } else { Color32::from_rgb(226, 232, 240) },
            );
            for i in 1..10 {
                let t = i as f32 / 10.0;
                painter.line_segment(
                    [Pos2::new(rect.min.x + rect.width() * t, rect.min.y), Pos2::new(rect.min.x + rect.width() * t, rect.max.y)],
                    grid_stroke,
                );
                painter.line_segment(
                    [Pos2::new(rect.min.x, rect.min.y + rect.height() * t), Pos2::new(rect.max.x, rect.min.y + rect.height() * t)],
                    grid_stroke,
                );
            }

            if state.show_ref {
                if let Some(tex) = base_tex {
                    draw_texture_fit(&painter, rect.shrink(14.0), tex, (state.ref_opacity * 255.0) as u8);
                }
            }
            if state.show_onion {
                if let Some(tex) = onion_tex {
                    draw_texture_fit(&painter, rect.shrink(14.0), tex, 68);
                }
            }

            let gy = rect.min.y + project.active_pose.ground_y * rect.height();
            painter.line_segment(
                [Pos2::new(rect.min.x + 12.0, gy), Pos2::new(rect.max.x - 12.0, gy)],
                Stroke::new(1.5_f32, Color32::from_rgb(2, 132, 199)),
            );
            painter.text(
                Pos2::new(rect.min.x + 16.0, gy - 12.0),
                egui::Align2::LEFT_BOTTOM,
                "발바닥 기준선",
                FontId::proportional(11.0),
                Color32::from_rgb(3, 105, 161),
            );

            let find_joint_at = |pos: Pos2, pose: &SkeletonPose| -> Option<String> {
                let nx = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                let ny = ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                let mut best: Option<(String, f32)> = None;
                for (jid, j) in &pose.joints {
                    let dist = (j.x - nx).hypot(j.y - ny);
                    if dist <= 0.052 {
                        let score = dist - j.z * 0.008;
                        if best.as_ref().map_or(true, |b| score < b.1) {
                            best = Some((jid.clone(), score));
                        }
                    }
                }
                best.map(|(k, _)| k)
            };

            let hovered_joint = response
                .hover_pos()
                .and_then(|p| find_joint_at(p, &project.active_pose));

            // Right-button drag moves the whole skeleton; left-button drag moves a joint.
            if response.drag_started_by(egui::PointerButton::Secondary) {
                state.push_undo(&project.active_pose);
                state.dragging_whole = true;
            }
            if state.dragging_whole && response.dragged_by(egui::PointerButton::Secondary) {
                let d = response.drag_delta();
                project.active_pose.translate_all(d.x / rect.width(), d.y / rect.height());
                changed = true;
            }
            if response.drag_stopped_by(egui::PointerButton::Secondary) {
                state.dragging_whole = false;
            }

            if response.drag_started_by(egui::PointerButton::Primary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    if let Some(hit) = find_joint_at(pos, &project.active_pose) {
                        state.push_undo(&project.active_pose);
                        state.selected_joint = Some(hit.clone());
                        state.dragging_joint = Some(hit);
                    }
                }
            }
            if response.dragged_by(egui::PointerButton::Primary) {
                if let (Some(jid), Some(pos)) = (state.dragging_joint.clone(), response.interact_pointer_pos()) {
                    let nx = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                    let ny = ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                    let move_children = ui.input(|i| i.modifiers.alt);
                    project.active_pose.move_joint(&jid, nx, ny, state.keep_bone_length, move_children);
                    changed = true;
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                state.dragging_joint = None;
            }

            if response.double_clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    if let Some(hit) = find_joint_at(pos, &project.active_pose) {
                        state.push_undo(&project.active_pose);
                        if let Some(j) = project.active_pose.joints.get_mut(&hit) {
                            j.z = 0.0;
                            changed = true;
                        }
                    }
                }
            }

            if response.hovered() {
                let (scroll_y, shift) = ui.input(|i| (i.raw_scroll_delta.y, i.modifiers.shift));
                if scroll_y.abs() > 0.1 {
                    let target_id = hovered_joint.clone().or_else(|| state.selected_joint.clone());
                    if let Some(jid) = target_id {
                        let step = if shift { 0.05 } else { 0.15 };
                        let dir = if scroll_y > 0.0 { 1.0 } else { -1.0 };
                        if let Some(j) = project.active_pose.joints.get_mut(&jid) {
                            j.z = ((j.z + dir * step).clamp(-1.0, 1.0) * 100.0).round() / 100.0;
                            state.selected_joint = Some(jid);
                            changed = true;
                        }
                    }
                }
            }

            if ui.input(|i| i.key_pressed(egui::Key::R)) && !ui.ctx().wants_keyboard_input() {
                if let Some(jid) = state.selected_joint.clone() {
                    state.push_undo(&project.active_pose);
                    if let Some(j) = project.active_pose.joints.get_mut(&jid) {
                        j.z = 0.0;
                        changed = true;
                    }
                }
            }

            // Optional translucent torso silhouette quad for immediate front/back posture clarity.
            if state.show_torso_silhouette {
                if let (Some(ls), Some(rs), Some(rh), Some(lh)) = (
                    project.active_pose.joints.get("left_shoulder"),
                    project.active_pose.joints.get("right_shoulder"),
                    project.active_pose.joints.get("right_hip"),
                    project.active_pose.joints.get("left_hip"),
                ) {
                    let pts = vec![
                        Pos2::new(rect.min.x + ls.x * rect.width(), rect.min.y + ls.y * rect.height()),
                        Pos2::new(rect.min.x + rs.x * rect.width(), rect.min.y + rs.y * rect.height()),
                        Pos2::new(rect.min.x + rh.x * rect.width(), rect.min.y + rh.y * rect.height()),
                        Pos2::new(rect.min.x + lh.x * rect.width(), rect.min.y + lh.y * rect.height()),
                    ];
                    let fill = if dark {
                        Color32::from_rgba_unmultiplied(148, 163, 184, 56)
                    } else {
                        Color32::from_rgba_unmultiplied(59, 130, 246, 36)
                    };
                    let stroke = if dark {
                        Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 90))
                    } else {
                        Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(59, 130, 246, 82))
                    };
                    painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
                }
            }

            // Draw bones back-to-front using confirmed dimensions (bone 7.5px, outline 1.75px, vivid light palette).
            let vivid_bone_rgb = |from: &str, to: &str, is_gaze: bool, fallback: [u8; 3]| -> [u8; 3] {
                if dark {
                    return fallback;
                }
                if is_gaze {
                    [234, 179, 8]
                } else if to == "head" {
                    [217, 119, 6]
                } else if to.starts_with("left_") && (to.contains("shoulder") || to.contains("elbow") || to.contains("wrist")) {
                    [2, 132, 199]
                } else if to.starts_with("right_") && (to.contains("shoulder") || to.contains("elbow") || to.contains("wrist")) {
                    [225, 29, 72]
                } else if to.starts_with("left_") {
                    [79, 70, 229]
                } else if to.starts_with("right_") {
                    [5, 150, 105]
                } else if from == "pelvis" || from == "mid_spine" || from == "chest" {
                    [71, 85, 105]
                } else {
                    fallback
                }
            };

            let base_w = 7.5_f32;
            let outline_w = 1.75_f32;
            for (bone, avg_z) in project.active_pose.sorted_bones() {
                let a = &project.active_pose.joints[bone.from];
                let b = &project.active_pose.joints[bone.to];
                let pa = Pos2::new(rect.min.x + a.x * rect.width(), rect.min.y + a.y * rect.height());
                let pb = Pos2::new(rect.min.x + b.x * rect.width(), rect.min.y + b.y * rect.height());
                let w = base_w * depth_scale(avg_z) * if bone.is_gaze { 0.5 } else { 1.0 };
                let base_rgb = vivid_bone_rgb(bone.from, bone.to, bone.is_gaze, bone.rgb);
                let rgb = shade_rgb_by_depth(base_rgb, avg_z);
                let alpha = if avg_z < -0.25 { 175 } else { 255 };
                painter.line_segment(
                    [pa, pb],
                    Stroke::new(w + outline_w * 2.0, Color32::from_rgba_unmultiplied(15, 23, 42, alpha)),
                );
                painter.line_segment(
                    [pa, pb],
                    Stroke::new(w, Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], alpha)),
                );
            }

            // Draw joints back-to-front with confirmed 7.5px radius & collision-free Z badges.
            let mut joints_sorted: Vec<(&String, &Joint3D)> = project.active_pose.joints.iter().collect();
            joints_sorted.sort_by(|a, b| a.1.z.partial_cmp(&b.1.z).unwrap_or(std::cmp::Ordering::Equal));
            let mut placed_badges: Vec<Rect> = Vec::new();
            let base_joint_r = 7.5_f32;

            for (jid, j) in joints_sorted {
                let p = Pos2::new(rect.min.x + j.x * rect.width(), rect.min.y + j.y * rect.height());
                let sc = depth_scale(j.z);
                let r = if jid == "head" {
                    (base_joint_r * 2.0) * sc
                } else if jid == "gaze_target" {
                    (base_joint_r * 0.65) * sc
                } else {
                    base_joint_r * sc
                };
                let is_sel = state.selected_joint.as_deref() == Some(jid.as_str());
                let is_hov = hovered_joint.as_deref() == Some(jid.as_str());

                if j.z.abs() >= 0.25 {
                    let ring_col = if j.z > 0.0 {
                        Color32::from_rgb(37, 99, 235)
                    } else {
                        Color32::from_rgba_unmultiplied(100, 116, 139, 175)
                    };
                    painter.circle_stroke(p, r + 4.0, Stroke::new(if j.z > 0.0 { 2.2_f32 } else { 1.4_f32 }, ring_col));
                }

                let base_rgb = if dark {
                    if jid == "head" {
                        [255, 224, 150]
                    } else if jid == "gaze_target" {
                        [253, 224, 71]
                    } else if jid.starts_with("left_") {
                        [56, 189, 248]
                    } else if jid.starts_with("right_") {
                        [251, 113, 133]
                    } else {
                        [226, 232, 240]
                    }
                } else if jid == "head" {
                    [217, 119, 6]
                } else if jid == "gaze_target" {
                    [234, 179, 8]
                } else if jid.starts_with("left_") && (jid.contains("shoulder") || jid.contains("elbow") || jid.contains("wrist")) {
                    [2, 132, 199]
                } else if jid.starts_with("right_") && (jid.contains("shoulder") || jid.contains("elbow") || jid.contains("wrist")) {
                    [225, 29, 72]
                } else if jid.starts_with("left_") {
                    [79, 70, 229]
                } else if jid.starts_with("right_") {
                    [5, 150, 105]
                } else {
                    [71, 85, 105]
                };
                let rgb = shade_rgb_by_depth(base_rgb, j.z);
                painter.circle_filled(p, r, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                painter.circle_stroke(
                    p,
                    r,
                    Stroke::new(
                        if is_sel { 2.8_f32 } else if is_hov { 2.2_f32 } else { outline_w * 0.85 },
                        if is_sel {
                            if dark { Color32::WHITE } else { Color32::from_rgb(29, 78, 216) }
                        } else if is_hov {
                            Color32::from_rgb(234, 179, 8)
                        } else {
                            Color32::from_rgb(15, 23, 42)
                        },
                    ),
                );

                if is_sel || is_hov || j.z.abs() >= 0.45 {
                    let z_txt = if j.z > 0.04 {
                        format!("+{:.2} 앞", j.z)
                    } else if j.z < -0.04 {
                        format!("{:.2} 뒤", j.z)
                    } else {
                        "0.00".into()
                    };
                    let txt = if is_sel || is_hov {
                        format!("{} {z_txt}", joint_label_ko(jid))
                    } else {
                        z_txt
                    };
                    let bw = (txt.chars().count() as f32 * 8.0 + 10.0).max(46.0);
                    let bh = 18.0;
                    let bx = (p.x + r + 6.0).clamp(rect.min.x + 4.0, rect.max.x - bw - 4.0);
                    let mut by = (p.y - r - bh).max(rect.min.y + 4.0);
                    for _ in 0..4 {
                        let cand = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(bw, bh));
                        if !placed_badges.iter().any(|b| b.intersects(cand)) {
                            break;
                        }
                        by = if by + bh + 4.0 < rect.max.y - bh {
                            by + bh + 4.0
                        } else {
                            (by - bh - 4.0).max(rect.min.y + 4.0)
                        };
                    }
                    let badge_rect = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(bw, bh));
                    placed_badges.push(badge_rect);
                    painter.rect_filled(badge_rect, 4.0, Color32::from_rgba_unmultiplied(10, 14, 24, 225));
                    painter.text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        txt,
                        FontId::proportional(11.0),
                        if j.z > 0.04 {
                            Color32::from_rgb(125, 211, 252)
                        } else {
                            Color32::from_rgb(226, 232, 240)
                        },
                    );
                }
            }

            ui.add_space(6.0);
            sub_card(ui, |ui| {
                if let Some(jid) = state.selected_joint.clone() {
                    if let Some(j) = project.active_pose.joints.get_mut(&jid) {
                        ui.horizontal(|ui| {
                            ui.strong(format!("{} 앞/뒤(Z)", joint_label_ko(&jid)));
                            if ui.add(egui::Slider::new(&mut j.z, -1.0..=1.0).step_by(0.05)).changed() {
                                changed = true;
                            }
                        });
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut state.keep_bone_length, "뼈 길이 고정");
                    ui.checkbox(&mut state.show_torso_silhouette, "몸통 실루엣");
                    ui.checkbox(&mut state.dark_pose_canvas, "어두운 캔버스");
                    ui.separator();
                    ui.label("크기");
                    if ui.small_button("−").clicked() {
                        state.push_undo(&project.active_pose);
                        project.active_pose.scale_uniform(0.92);
                        changed = true;
                    }
                    if ui.small_button("+").clicked() {
                        state.push_undo(&project.active_pose);
                        project.active_pose.scale_uniform(1.08);
                        changed = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut state.show_ref, "기준 투영");
                    if state.show_ref {
                        ui.add(egui::Slider::new(&mut state.ref_opacity, 0.05..=0.75).show_value(false));
                    }
                    ui.checkbox(&mut state.show_onion, "어니언 스킨");
                });
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut state.preset_name_input).hint_text("포즈 이름").desired_width(140.0));
                    if ui.button("프리셋 저장").clicked() && !state.preset_name_input.trim().is_empty() {
                        let mut saved = project.active_pose.clone();
                        saved.id = format!("custom_{}", project.custom_presets.len() + 1);
                        saved.name = state.preset_name_input.trim().to_string();
                        project.custom_presets.push(saved.clone());
                        project.active_pose = saved;
                        state.preset_name_input.clear();
                        changed = true;
                    }
                });
            });
        });

        // Right: Expression Sketch Pad
        studio_card(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                section_title(ui, "표정 스케치", "");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.checkbox(&mut state.expr_focus_head, "얼굴 확대");
                });
            });
            ui.label(
                egui::RichText::new("눈·눈썹·입·홍조를 간단히 그리거나 아래 표정 태그를 고르세요.")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );

            ui.horizontal_wrapped(|ui| {
                for (name, rgb) in EXPR_COLORS {
                    let active = !state.expr_eraser && state.expr_color == rgb;
                    let text_col = if active { Color32::WHITE } else { Color32::from_rgb(30, 41, 59) };
                    let btn = egui::Button::new(egui::RichText::new(name).color(text_col)).fill(if active {
                        Color32::from_rgb(rgb[0], rgb[1], rgb[2])
                    } else {
                        Color32::from_rgb(237, 242, 248)
                    });
                    if ui.add(btn).clicked() {
                        state.expr_eraser = false;
                        state.expr_color = rgb;
                    }
                }
                if pill_chip(ui, state.expr_eraser, "지우개").clicked() {
                    state.expr_eraser = !state.expr_eraser;
                }
                if ui.button("↶").on_hover_text("되돌리기").clicked() {
                    project.expression_strokes.pop();
                    changed = true;
                }
                if ui.button("비우기").clicked() {
                    project.expression_strokes.clear();
                    changed = true;
                }
            });

            ui.horizontal(|ui| {
                ui.label("굵기");
                ui.add(egui::Slider::new(&mut state.expr_width, 2.0..=14.0));
            });

            let side = ui.available_width().clamp(240.0, 350.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::drag());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 8.0, Color32::from_rgb(248, 250, 252));

            if let Some(tex) = base_tex {
                if state.expr_focus_head {
                    painter.image(
                        tex.id(),
                        rect,
                        Rect::from_min_max(Pos2::new(0.22, 0.0), Pos2::new(0.78, 0.48)),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 85),
                    );
                } else {
                    draw_texture_fit(&painter, rect, tex, 85);
                }
            } else {
                painter.circle_stroke(rect.center(), rect.width() * 0.30, Stroke::new(1.5_f32, Color32::from_rgb(203, 213, 225)));
            }

            if response.drag_started() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let nx = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                    let ny = ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                    state.active_expr_stroke = Some(SketchStroke {
                        rgb: state.expr_color,
                        width: if state.expr_eraser { state.expr_width * 3.0 } else { state.expr_width },
                        is_eraser: state.expr_eraser,
                        points: vec![[nx, ny]],
                    });
                }
            }
            if response.dragged() {
                if let (Some(stroke), Some(pos)) = (state.active_expr_stroke.as_mut(), response.interact_pointer_pos()) {
                    let nx = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                    let ny = ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                    stroke.points.push([nx, ny]);
                }
            }
            if response.drag_stopped() {
                if let Some(done) = state.active_expr_stroke.take() {
                    project.expression_strokes.push(done);
                    project.included.expression = true;
                    changed = true;
                }
            }

            let draw_stroke = |s: &SketchStroke| {
                let col = if s.is_eraser {
                    Color32::from_rgb(248, 250, 252)
                } else {
                    Color32::from_rgb(s.rgb[0], s.rgb[1], s.rgb[2])
                };
                for win in s.points.windows(2) {
                    let p0 = Pos2::new(rect.min.x + win[0][0] * rect.width(), rect.min.y + win[0][1] * rect.height());
                    let p1 = Pos2::new(rect.min.x + win[1][0] * rect.width(), rect.min.y + win[1][1] * rect.height());
                    painter.line_segment([p0, p1], Stroke::new(s.width, col));
                }
            };
            for s in &project.expression_strokes {
                draw_stroke(s);
            }
            if let Some(s) = &state.active_expr_stroke {
                draw_stroke(s);
            }

            ui.add_space(6.0);
            sub_card(ui, |ui| {
                ui.strong("표정 태그");
                ui.horizontal_wrapped(|ui| {
                    for tag in EXPR_TAGS {
                        let selected = project.expression_tags.iter().any(|t| t == tag);
                        if pill_chip(ui, selected, tag).clicked() {
                            if selected {
                                project.expression_tags.retain(|t| t != tag);
                            } else {
                                project.expression_tags.push(tag.to_string());
                                project.included.expression = true;
                            }
                            changed = true;
                        }
                    }
                });
            });
        });
    });

    changed
}
