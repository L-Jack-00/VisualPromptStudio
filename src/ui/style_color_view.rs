//! Color Ratio Palette (60/30/10 HEX bar) & Interactive 2D Style Matrix Pad.

use crate::model::{builtin_palette_presets, builtin_style_presets, rgb_to_hex, ColorSwatch, ProjectData};
use crate::ui::theme::{pill_chip, section_title, studio_card};
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn show_style_and_color(ui: &mut Ui, project: &mut ProjectData) -> bool {
    let mut changed = false;

    ui.columns(2, |cols| {
        // Left: Color Palette Ratio Bar
        studio_card(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                section_title(ui, "색감 배분 (HEX)", "");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if project.swatches.len() < 5 && ui.button("+ 색 추가").clicked() {
                        project.swatches.push(ColorSwatch {
                            role: "보조색".into(),
                            rgb: [125, 211, 252],
                            ratio: 15,
                        });
                        project.included.color_style = true;
                        changed = true;
                    }
                });
            });

            ui.horizontal_wrapped(|ui| {
                for (name, preset) in builtin_palette_presets() {
                    if pill_chip(ui, false, name).clicked() {
                        project.swatches = preset;
                        project.included.color_style = true;
                        changed = true;
                    }
                }
            });

            // Live proportional ratio bar
            let total: f32 = project.swatches.iter().map(|s| s.ratio.max(1) as f32).sum::<f32>().max(1.0);
            let bar_w = ui.available_width().max(220.0);
            let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 34.0), Sense::hover());
            let painter = ui.painter_at(bar_rect);
            let mut cur_x = bar_rect.min.x;
            for s in &project.swatches {
                let frac = s.ratio.max(1) as f32 / total;
                let w = bar_rect.width() * frac;
                let seg = Rect::from_min_size(Pos2::new(cur_x, bar_rect.min.y), Vec2::new(w, bar_rect.height()));
                painter.rect_filled(seg, 0.0, Color32::from_rgb(s.rgb[0], s.rgb[1], s.rgb[2]));
                let pct = (frac * 100.0).round() as i32;
                if pct >= 12 {
                    let lum = 0.299 * s.rgb[0] as f32 + 0.587 * s.rgb[1] as f32 + 0.114 * s.rgb[2] as f32;
                    painter.text(
                        seg.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{pct}%"),
                        FontId::proportional(11.0),
                        if lum > 140.0 { Color32::BLACK } else { Color32::WHITE },
                    );
                }
                cur_x += w;
            }
            painter.rect_stroke(bar_rect, 4.0, Stroke::new(1.0_f32, Color32::from_rgb(55, 68, 96)));

            ui.add_space(6.0);
            let mut remove_idx: Option<usize> = None;
            let swatch_count = project.swatches.len();
            for (idx, s) in project.swatches.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if ui.color_edit_button_srgb(&mut s.rgb).changed() {
                        project.included.color_style = true;
                        changed = true;
                    }
                    ui.label(rgb_to_hex(s.rgb));
                    if ui.add(egui::TextEdit::singleline(&mut s.role).desired_width(82.0)).changed() {
                        changed = true;
                    }
                    let mut r = s.ratio as i32;
                    if ui.add(egui::Slider::new(&mut r, 5..=80).show_value(false)).changed() {
                        s.ratio = r as u8;
                        project.included.color_style = true;
                        changed = true;
                    }
                    if swatch_count > 2 && ui.button("×").clicked() {
                        remove_idx = Some(idx);
                    }
                });
            }
            if let Some(i) = remove_idx {
                project.swatches.remove(i);
                changed = true;
            }
        });

        // Right: 2D Style Matrix Pad
        studio_card(&mut cols[1], |ui| {
            section_title(ui, "화풍 · 질감 패드", "점을 드래그해 그림체 비율을 맞춥니다.");

            ui.horizontal_wrapped(|ui| {
                for (name, preset) in builtin_style_presets() {
                    if pill_chip(ui, false, name).clicked() {
                        project.style_pad = preset;
                        project.included.color_style = true;
                        changed = true;
                    }
                }
            });

            let side = ui.available_width().clamp(220.0, 280.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 8.0, Color32::from_rgb(244, 247, 252));
            painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)));

            // Crosshairs
            let c_stroke = Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225));
            painter.line_segment([Pos2::new(rect.min.x, rect.center().y), Pos2::new(rect.max.x, rect.center().y)], c_stroke);
            painter.line_segment([Pos2::new(rect.center().x, rect.min.y), Pos2::new(rect.center().x, rect.max.y)], c_stroke);

            let lbl_col = Color32::from_rgb(71, 85, 105);
            painter.text(Pos2::new(rect.center().x, rect.min.y + 8.0), egui::Align2::CENTER_TOP, "셀 채색", FontId::proportional(11.0), lbl_col);
            painter.text(Pos2::new(rect.center().x, rect.max.y - 8.0), egui::Align2::CENTER_BOTTOM, "수채화 · 회화", FontId::proportional(11.0), lbl_col);
            painter.text(Pos2::new(rect.min.x + 8.0, rect.center().y - 10.0), egui::Align2::LEFT_CENTER, "애니", FontId::proportional(11.0), lbl_col);
            painter.text(Pos2::new(rect.max.x - 8.0, rect.center().y - 10.0), egui::Align2::RIGHT_CENTER, "실사", FontId::proportional(11.0), lbl_col);

            if response.clicked() || response.dragged() {
                if let Some(p) = response.interact_pointer_pos() {
                    project.style_pad.realism = ((p.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                    project.style_pad.painterly = ((p.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
                    project.included.color_style = true;
                    changed = true;
                }
            }

            let dot = Pos2::new(
                rect.min.x + project.style_pad.realism * rect.width(),
                rect.min.y + project.style_pad.painterly * rect.height(),
            );
            painter.circle_filled(dot, 12.0, Color32::from_rgba_unmultiplied(59, 118, 246, 55));
            painter.circle_filled(dot, 6.5, Color32::from_rgb(59, 118, 246));
            painter.circle_stroke(dot, 6.5, Stroke::new(2.0_f32, Color32::WHITE));

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("선화 굵기");
                if ui.add(egui::Slider::new(&mut project.style_pad.line_weight, 0.0..=1.0).step_by(0.05)).changed() {
                    project.included.color_style = true;
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("재질 광택");
                if ui.add(egui::Slider::new(&mut project.style_pad.gloss, 0.0..=1.0).step_by(0.05)).changed() {
                    project.included.color_style = true;
                    changed = true;
                }
            });
        });
    });

    changed
}
