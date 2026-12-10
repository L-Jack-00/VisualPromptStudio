//! Interactive 3D Camera Viewfinder & Real-Time Pixel-Shaded Lighting Sphere.

use crate::clipboard_io::rgba_to_egui_color_image;
use crate::guide_board::rasterize_light_sphere;
use crate::model::{
    builtin_camera_presets, builtin_lighting_presets, rgb_to_hex, LensType, ProjectData, ShotType,
};
use crate::ui::theme::{pill_chip, section_title, studio_card, sub_card, BORDER_SUBTLE};
use egui::{Color32, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Ui, Vec2};

pub struct CameraLightUiState {
    pub selected_light_id: String,
    pub light_tex: Option<TextureHandle>,
    pub light_dirty: bool,
}

impl Default for CameraLightUiState {
    fn default() -> Self {
        Self {
            selected_light_id: "key".into(),
            light_tex: None,
            light_dirty: true,
        }
    }
}

pub fn show_camera_and_light(
    ui: &mut Ui,
    project: &mut ProjectData,
    state: &mut CameraLightUiState,
) -> bool {
    let mut changed = false;

    ui.columns(2, |cols| {
        // Left: 3D Camera Viewfinder
        studio_card(&mut cols[0], |ui| {
            section_title(ui, "카메라 구도", "캔버스 드래그: 좌우·상하 앵글 회전");

            ui.horizontal_wrapped(|ui| {
                for (name, preset) in builtin_camera_presets() {
                    if pill_chip(ui, false, name).clicked() {
                        project.camera = preset;
                        project.included.camera = true;
                        changed = true;
                    }
                }
            });

            let side = ui.available_width().clamp(260.0, 380.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::new(side, side * 0.82), Sense::drag());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 8.0, Color32::from_rgb(244, 247, 252));
            painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, BORDER_SUBTLE));

            if response.dragged() {
                let d = response.drag_delta();
                project.camera.yaw = (project.camera.yaw + d.x * 0.7).clamp(-180.0, 180.0);
                project.camera.pitch = (project.camera.pitch + d.y * 0.5).clamp(-60.0, 60.0);
                project.included.camera = true;
                changed = true;
            }

            let cam = &project.camera;
            let fov = match cam.lens {
                LensType::Wide => 2.4,
                LensType::Standard => 4.2,
                LensType::Telephoto => 7.5,
            };
            let (shot_scale, offset_y) = match cam.shot {
                ShotType::Closeup => (1.85, 0.23),
                ShotType::Bust => (1.40, 0.14),
                ShotType::Waist => (1.05, 0.06),
                ShotType::Full => (0.72, 0.0),
                ShotType::Wide => (0.50, -0.01),
            };
            let scale = rect.height() * 0.36 * shot_scale;
            let cx = rect.center().x;
            let cy = rect.center().y + rect.height() * offset_y;

            let proj = |x: f32, y: f32, z: f32| -> Pos2 {
                let yr = cam.yaw.to_radians();
                let pr = cam.pitch.to_radians();
                let rr = cam.roll.to_radians();
                let x1 = x * yr.cos() + z * yr.sin();
                let z1 = -x * yr.sin() + z * yr.cos();
                let y2 = y * pr.cos() - z1 * pr.sin();
                let z2 = y * pr.sin() + z1 * pr.cos();
                let x3 = x1 * rr.cos() - y2 * rr.sin();
                let y3 = x1 * rr.sin() + y2 * rr.cos();
                let f = fov / (fov + z2).max(1.2);
                Pos2::new(cx + x3 * scale * f, cy + y3 * scale * f)
            };

            // Floor grid
            let g_stroke = Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225));
            for i in -3..=3 {
                let g = i as f32 * 0.4;
                painter.line_segment([proj(g, 0.85, -1.2), proj(g, 0.85, 1.2)], g_stroke);
                painter.line_segment([proj(-1.2, 0.85, g), proj(1.2, 0.85, g)], g_stroke);
            }

            // Stylized oriented figure
            painter.line_segment([proj(-0.14, 0.84, 0.0), proj(-0.14, 0.16, 0.0)], Stroke::new(8.0_f32, Color32::from_rgb(80, 96, 128)));
            painter.line_segment([proj(0.14, 0.84, 0.0), proj(0.14, 0.16, 0.0)], Stroke::new(8.0_f32, Color32::from_rgb(80, 96, 128)));
            painter.line_segment([proj(0.0, 0.16, 0.0), proj(0.0, -0.35, 0.0)], Stroke::new(20.0_f32, Color32::from_rgb(79, 134, 247)));
            painter.line_segment([proj(-0.24, -0.30, 0.0), proj(0.24, -0.30, 0.0)], Stroke::new(10.0_f32, Color32::from_rgb(96, 150, 255)));
            let head_p = proj(0.0, -0.58, 0.0);
            painter.circle_filled(head_p, (16.0 * shot_scale).min(30.0), Color32::from_rgb(252, 217, 182));
            let gaze_p = proj(0.0, -0.58, -0.45);
            painter.line_segment([head_p, gaze_p], Stroke::new(3.0_f32, Color32::from_rgb(250, 204, 21)));
            painter.circle_filled(gaze_p, 4.0, Color32::from_rgb(250, 204, 21));

            // Viewfinder thirds
            painter.rect_stroke(rect.shrink(10.0), 4.0, Stroke::new(1.0_f32, Color32::from_rgb(148, 163, 184)));

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("좌우");
                if ui.add(egui::Slider::new(&mut project.camera.yaw, -180.0..=180.0).suffix("°")).changed() {
                    project.included.camera = true;
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("상하");
                if ui.add(egui::Slider::new(&mut project.camera.pitch, -60.0..=60.0).suffix("°")).changed() {
                    project.included.camera = true;
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("기울기");
                if ui.add(egui::Slider::new(&mut project.camera.roll, -35.0..=35.0).suffix("°")).changed() {
                    project.included.camera = true;
                    changed = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                for shot in [ShotType::Closeup, ShotType::Bust, ShotType::Waist, ShotType::Full, ShotType::Wide] {
                    if ui.selectable_label(project.camera.shot == shot, shot.label_ko()).clicked() {
                        project.camera.shot = shot;
                        project.included.camera = true;
                        changed = true;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for lens in [LensType::Wide, LensType::Standard, LensType::Telephoto] {
                    if ui.selectable_label(project.camera.lens == lens, lens.label_ko()).clicked() {
                        project.camera.lens = lens;
                        project.included.camera = true;
                        changed = true;
                    }
                }
            });
        });

        // Right: Real-Time Lighting Sphere
        studio_card(&mut cols[1], |ui| {
            section_title(ui, "조명 방향·색감", "빛 핀 드래그: 위치 · 휠: 정면광(+)/역광(-)");

            ui.horizontal_wrapped(|ui| {
                for (name, preset) in builtin_lighting_presets() {
                    if pill_chip(ui, false, name).clicked() {
                        project.lighting = preset;
                        project.included.lighting = true;
                        state.light_dirty = true;
                        changed = true;
                    }
                }
            });

            if state.light_dirty || state.light_tex.is_none() {
                let rendered = rasterize_light_sphere(&project.lighting, 256);
                let ci = rgba_to_egui_color_image(&rendered);
                state.light_tex = Some(ui.ctx().load_texture("light_sphere_tex", ci, TextureOptions::LINEAR));
                state.light_dirty = false;
            }

            let side = ui.available_width().clamp(240.0, 320.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
            let painter = ui.painter_at(rect);

            if let Some(tex) = &state.light_tex {
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }

            // Interactive light pin dragging & wheel Z
            let cx = rect.center().x;
            let cy = rect.center().y;
            let orbit = rect.width() * 0.42;

            if response.drag_started() || response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    for l in &project.lighting.lights {
                        let lp = Pos2::new(cx + l.x * orbit, cy + l.y * orbit);
                        if lp.distance(pos) <= 22.0 {
                            state.selected_light_id = l.id.clone();
                            break;
                        }
                    }
                }
            }
            if response.dragged() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let nx = ((pos.x - cx) / orbit).clamp(-1.0, 1.0);
                    let ny = ((pos.y - cy) / orbit).clamp(-1.0, 1.0);
                    if let Some(l) = project.lighting.lights.iter_mut().find(|l| l.id == state.selected_light_id) {
                        l.x = (nx * 100.0).round() / 100.0;
                        l.y = (ny * 100.0).round() / 100.0;
                        project.included.lighting = true;
                        state.light_dirty = true;
                        changed = true;
                    }
                }
            }
            if response.hovered() {
                let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
                if scroll_y.abs() > 0.1 {
                    let step = if scroll_y > 0.0 { 0.14 } else { -0.14 };
                    if let Some(l) = project.lighting.lights.iter_mut().find(|l| l.id == state.selected_light_id) {
                        l.z = ((l.z + step).clamp(-1.0, 1.0) * 100.0).round() / 100.0;
                        project.included.lighting = true;
                        state.light_dirty = true;
                        changed = true;
                    }
                }
            }

            // Highlight selected pin
            for l in &project.lighting.lights {
                let lp = Pos2::new(cx + l.x * orbit, cy + l.y * orbit);
                let is_sel = l.id == state.selected_light_id;
                painter.circle_stroke(
                    lp,
                    if is_sel { 12.0 } else { 9.0 },
                    Stroke::new(if is_sel { 2.5 } else { 1.2_f32 }, if is_sel { Color32::WHITE } else { Color32::from_gray(160) }),
                );
            }

            ui.horizontal(|ui| {
                for l in &project.lighting.lights {
                    let active = state.selected_light_id == l.id;
                    let label = if l.enabled { l.name.clone() } else { format!("{}(끔)", l.name) };
                    if ui.selectable_label(active, label).clicked() {
                        state.selected_light_id = l.id.clone();
                    }
                }
            });

            sub_card(ui, |ui| {
                if let Some(l) = project.lighting.lights.iter_mut().find(|l| l.id == state.selected_light_id) {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut l.enabled, &l.name).changed() {
                            project.included.lighting = true;
                            state.light_dirty = true;
                            changed = true;
                        }
                        if ui.color_edit_button_srgb(&mut l.rgb).changed() {
                            project.included.lighting = true;
                            state.light_dirty = true;
                            changed = true;
                        }
                        ui.label(rgb_to_hex(l.rgb));
                    });
                    ui.horizontal(|ui| {
                        ui.label("앞/뒤(Z)");
                        if ui.add(egui::Slider::new(&mut l.z, -1.0..=1.0).step_by(0.05)).changed() {
                            project.included.lighting = true;
                            state.light_dirty = true;
                            changed = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("밝기");
                        if ui.add(egui::Slider::new(&mut l.intensity, 0.1..=1.5).step_by(0.05)).changed() {
                            project.included.lighting = true;
                            state.light_dirty = true;
                            changed = true;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("그림자 부드러움");
                    if ui.add(egui::Slider::new(&mut project.lighting.shadow_softness, 0.0..=1.0).step_by(0.05)).changed() {
                        project.included.lighting = true;
                        state.light_dirty = true;
                        changed = true;
                    }
                });
            });
        });
    });

    changed
}
