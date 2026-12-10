//! Right sidebar with 2-tab layout: [보드 · 복사] and [결과 · 시트] for high clarity and zero clutter.

use crate::model::{ChromaKey, ProjectData};
use crate::ui::cutout_modal::PreviewBackdrop;
use crate::ui::theme::{
    bold_font, outline_accent_button, pill_chip, primary_button, studio_card, sub_card,
    ACCENT_TEXT, BG_APP, BG_CARD, BORDER_SUBTLE, SUB_FONT_PX, TEXT_MUTED,
};
use crate::ui::{draw_checkerboard, draw_texture_fit};
use egui::{Color32, Frame, Margin, RichText, Rounding, Sense, Stroke, TextureHandle, Ui, Vec2};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RightPanelTab {
    Board,
    Results,
}

pub struct GalleryUiState {
    pub active_tab: RightPanelTab,
    pub backdrop: PreviewBackdrop,
    pub selected_frame_ids: HashSet<String>,
    pub onion_frame_id: Option<String>,
    pub is_playing: bool,
    pub fps: u32,
    pub play_index: usize,
    pub last_tick: f64,
    pub cell_size: u32,
    pub columns: u32,
    pub show_prompt_preview: bool,
    pub custom_prompt_override: Option<String>,
}

impl Default for GalleryUiState {
    fn default() -> Self {
        Self {
            active_tab: RightPanelTab::Board,
            backdrop: PreviewBackdrop::Checker,
            selected_frame_ids: HashSet::new(),
            onion_frame_id: None,
            is_playing: false,
            fps: 6,
            play_index: 0,
            last_tick: 0.0,
            cell_size: 512,
            columns: 4,
            show_prompt_preview: true,
            custom_prompt_override: None,
        }
    }
}

pub enum GalleryAction {
    None,
    CopyGuideBoard,
    SaveGuideBoard,
    CopyPrompt,
    PasteFromClipboard,
    OpenResultFile,
    EditCutout(String),
    SendToRegion(String),
    SaveSingleFrame(String),
    DeleteFrame(String),
    ExportSpritesheet(Vec<String>, u32, u32),
}

pub fn show_gallery_panel(
    ui: &mut Ui,
    ctx: &egui::Context,
    project: &mut ProjectData,
    state: &mut GalleryUiState,
    auto_prompt: &str,
    board_preview_tex: Option<&TextureHandle>,
    board_panel_count: usize,
    frame_textures: &HashMap<String, TextureHandle>,
) -> (bool, GalleryAction) {
    let mut changed = false;
    let mut action = GalleryAction::None;

    // Top 2-Tab Segmented Switcher
    Frame::none()
        .fill(Color32::from_rgb(228, 234, 244))
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::same(9.0))
        .inner_margin(Margin::same(3.0))
        .show(ui, |ui| {
            ui.columns(2, |cols| {
                let board_active = state.active_tab == RightPanelTab::Board;
                let res_active = state.active_tab == RightPanelTab::Results;
                let btn_board = egui::Button::new(
                    RichText::new(format!("보드 · 복사 ({board_panel_count})"))
                        .font(if board_active { bold_font(12.5) } else { egui::FontId::proportional(12.5) })
                        .color(if board_active { ACCENT_TEXT } else { TEXT_MUTED }),
                )
                .fill(if board_active { BG_CARD } else { Color32::TRANSPARENT })
                .stroke(if board_active { Stroke::new(1.0_f32, BORDER_SUBTLE) } else { Stroke::NONE })
                .rounding(Rounding::same(7.0))
                .min_size(Vec2::new(cols[0].available_width(), 28.0));

                if cols[0].add(btn_board).clicked() {
                    state.active_tab = RightPanelTab::Board;
                }

                let btn_res = egui::Button::new(
                    RichText::new(format!("결과 · 시트 ({})", project.frames.len()))
                        .font(if res_active { bold_font(12.5) } else { egui::FontId::proportional(12.5) })
                        .color(if res_active { ACCENT_TEXT } else { TEXT_MUTED }),
                )
                .fill(if res_active { BG_CARD } else { Color32::TRANSPARENT })
                .stroke(if res_active { Stroke::new(1.0_f32, BORDER_SUBTLE) } else { Stroke::NONE })
                .rounding(Rounding::same(7.0))
                .min_size(Vec2::new(cols[1].available_width(), 28.0));

                if cols[1].add(btn_res).clicked() {
                    state.active_tab = RightPanelTab::Results;
                }
            });
        });

    ui.add_space(6.0);

    egui::ScrollArea::vertical().show(ui, |ui| match state.active_tab {
        RightPanelTab::Board => {
            // Board Preview + Module Toggles + Editable Prompt
            studio_card(ui, |ui| {
                ui.label(RichText::new(format!("통합 보드 ({board_panel_count}패널)")).font(bold_font(13.5)));

                let bw = ui.available_width().clamp(220.0, 315.0);
                let (brect, _) = ui.allocate_exact_size(Vec2::new(bw, 195.0), Sense::hover());
                let bpainter = ui.painter_at(brect);
                bpainter.rect_filled(brect, 7.0, BG_APP);
                bpainter.rect_stroke(brect, 7.0, Stroke::new(1.0_f32, BORDER_SUBTLE));
                if let Some(tex) = board_preview_tex {
                    draw_texture_fit(&bpainter, brect.shrink(4.0), tex, 255);
                }

                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.checkbox(&mut project.included.pose, "포즈").changed();
                    changed |= ui.checkbox(&mut project.included.expression, "표정").changed();
                    changed |= ui.checkbox(&mut project.included.camera, "구도").changed();
                    changed |= ui.checkbox(&mut project.included.lighting, "조명").changed();
                    changed |= ui.checkbox(&mut project.included.composition, "배치").changed();
                    changed |= ui.checkbox(&mut project.included.region_edit, "부분수정").changed();
                    changed |= ui.checkbox(&mut project.included.color_style, "색감·화풍").changed();
                    changed |= ui.checkbox(&mut project.included.chroma_backdrop, "크로마키").changed();
                });

                if project.included.chroma_backdrop {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("배경").size(SUB_FONT_PX).color(TEXT_MUTED));
                        for ck in [ChromaKey::Green, ChromaKey::Magenta, ChromaKey::Blue, ChromaKey::White] {
                            if pill_chip(ui, project.chroma_key == ck, ck.label_ko()).clicked() {
                                project.chroma_key = ck;
                                changed = true;
                            }
                        }
                    });
                }

                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "보드 복사").on_hover_text("Ctrl+1").clicked() {
                        action = GalleryAction::CopyGuideBoard;
                    }
                    if outline_accent_button(ui, "프롬프트 복사").on_hover_text("Ctrl+2").clicked() {
                        action = GalleryAction::CopyPrompt;
                    }
                    if ui.button("저장").on_hover_text("보드 PNG 저장").clicked() {
                        action = GalleryAction::SaveGuideBoard;
                    }
                });
            });

            ui.add_space(6.0);

            studio_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("프롬프트 미리보기").font(bold_font(13.0)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if state.custom_prompt_override.is_some() && ui.small_button("자동 복원").clicked() {
                            state.custom_prompt_override = None;
                        }
                        let toggle_lbl = if state.show_prompt_preview { "접기" } else { "펼치기" };
                        if ui.small_button(toggle_lbl).clicked() {
                            state.show_prompt_preview = !state.show_prompt_preview;
                        }
                    });
                });
                if state.show_prompt_preview {
                    let mut draft = state
                        .custom_prompt_override
                        .clone()
                        .unwrap_or_else(|| auto_prompt.to_string());
                    let resp = ui.add(
                        egui::TextEdit::multiline(&mut draft)
                            .desired_rows(7)
                            .desired_width(ui.available_width())
                            .font(egui::TextStyle::Small),
                    );
                    if resp.changed() {
                        state.custom_prompt_override = Some(draft);
                    }
                }
            });

            ui.add_space(6.0);

            studio_card(ui, |ui| {
                ui.label(RichText::new("결과 이미지 가져오기").font(bold_font(13.0)));
                ui.label(
                    RichText::new("Ctrl+V 또는 파일을 이 영역에 놓으면 누끼 창이 바로 열립니다.")
                        .size(SUB_FONT_PX)
                        .color(TEXT_MUTED),
                );
                ui.horizontal(|ui| {
                    if ui.button("붙여넣기 (Ctrl+V)").clicked() {
                        action = GalleryAction::PasteFromClipboard;
                    }
                    if ui.button("파일 열기").clicked() {
                        action = GalleryAction::OpenResultFile;
                    }
                });
            });
        }

        RightPanelTab::Results => {
            studio_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("결과 가져오기").font(bold_font(13.0)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("파일 열기").clicked() {
                            action = GalleryAction::OpenResultFile;
                        }
                        if ui.small_button("Ctrl+V 붙여넣기").clicked() {
                            action = GalleryAction::PasteFromClipboard;
                        }
                    });
                });
            });

            ui.add_space(6.0);

            // Preview & Animation Player
            let active_frames: Vec<String> = if state.selected_frame_ids.is_empty() {
                project.frames.iter().take(8).map(|f| f.id.clone()).collect()
            } else {
                project
                    .frames
                    .iter()
                    .filter(|f| state.selected_frame_ids.contains(&f.id))
                    .map(|f| f.id.clone())
                    .collect()
            };

            if state.is_playing && active_frames.len() >= 2 {
                let now = ctx.input(|i| i.time);
                let interval = 1.0 / (state.fps.max(1) as f64);
                if now - state.last_tick >= interval {
                    state.play_index = (state.play_index + 1) % active_frames.len();
                    state.last_tick = now;
                }
                ctx.request_repaint_after(std::time::Duration::from_millis((interval * 1000.0) as u64));
            }

            studio_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("미리보기").font(bold_font(13.0)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if pill_chip(ui, state.backdrop == PreviewBackdrop::BlueCheck, "누끼 검사").clicked() {
                            state.backdrop = PreviewBackdrop::BlueCheck;
                        }
                        if pill_chip(ui, state.backdrop == PreviewBackdrop::Dark, "다크").clicked() {
                            state.backdrop = PreviewBackdrop::Dark;
                        }
                        if pill_chip(ui, state.backdrop == PreviewBackdrop::Checker, "투명").clicked() {
                            state.backdrop = PreviewBackdrop::Checker;
                        }
                    });
                });

                let side = ui.available_width().clamp(210.0, 295.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                let painter = ui.painter_at(rect);
                match state.backdrop {
                    PreviewBackdrop::Checker => draw_checkerboard(&painter, rect, 12.0),
                    PreviewBackdrop::Dark => {
                        painter.rect_filled(rect, 6.0, Color32::from_rgb(13, 17, 26));
                    }
                    PreviewBackdrop::BlueCheck => {
                        painter.rect_filled(rect, 6.0, Color32::from_rgb(71, 155, 230));
                    }
                }

                let cur_id = active_frames.get(state.play_index % active_frames.len().max(1));
                if let Some(tex) = cur_id.and_then(|id| frame_textures.get(id)) {
                    draw_texture_fit(&painter, rect.shrink(6.0), tex, 255);
                } else {
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "저장된 프레임이 없어요",
                        egui::FontId::proportional(12.0),
                        TEXT_MUTED,
                    );
                }

                ui.horizontal(|ui| {
                    let play_lbl = if state.is_playing { "정지" } else { "재생" };
                    if ui.button(play_lbl).on_hover_text("Space").clicked() && active_frames.len() >= 2 {
                        state.is_playing = !state.is_playing;
                    }
                    for f in [4u32, 6, 8, 12] {
                        if pill_chip(ui, state.fps == f, &format!("{f}fps")).clicked() {
                            state.fps = f;
                        }
                    }
                });
            });

            ui.add_space(6.0);

            // Saved Frames List
            studio_card(ui, |ui| {
                ui.label(RichText::new(format!("저장된 프레임 ({})", project.frames.len())).font(bold_font(13.0)));
                for frame in &project.frames {
                    sub_card(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut checked = state.selected_frame_ids.contains(&frame.id);
                            if ui.checkbox(&mut checked, "").changed() {
                                if checked {
                                    state.selected_frame_ids.insert(frame.id.clone());
                                } else {
                                    state.selected_frame_ids.remove(&frame.id);
                                }
                            }
                            if let Some(tex) = frame_textures.get(&frame.id) {
                                ui.image((tex.id(), Vec2::splat(36.0)));
                            }
                            ui.vertical(|ui| {
                                ui.strong(&frame.label);
                                ui.horizontal(|ui| {
                                    if ui.small_button("누끼").clicked() {
                                        action = GalleryAction::EditCutout(frame.id.clone());
                                    }
                                    let is_onion = state.onion_frame_id.as_deref() == Some(frame.id.as_str());
                                    if ui.selectable_label(is_onion, "어니언").clicked() {
                                        state.onion_frame_id = if is_onion { None } else { Some(frame.id.clone()) };
                                    }
                                    if ui.small_button("수정").clicked() {
                                        action = GalleryAction::SendToRegion(frame.id.clone());
                                    }
                                    if ui.small_button("저장").clicked() {
                                        action = GalleryAction::SaveSingleFrame(frame.id.clone());
                                    }
                                    if ui.small_button("삭제").clicked() {
                                        action = GalleryAction::DeleteFrame(frame.id.clone());
                                    }
                                });
                            });
                        });
                    });
                }
            });

            ui.add_space(6.0);

            // Sprite Sheet Exporter
            studio_card(ui, |ui| {
                ui.label(RichText::new("스프라이트 시트 내보내기").font(bold_font(13.0)));
                ui.horizontal(|ui| {
                    for sz in [256u32, 512, 1024] {
                        if pill_chip(ui, state.cell_size == sz, &format!("{sz}")).clicked() {
                            state.cell_size = sz;
                        }
                    }
                    ui.separator();
                    for c in [2u32, 4, 6] {
                        if pill_chip(ui, state.columns == c, &format!("{c}열")).clicked() {
                            state.columns = c;
                        }
                    }
                });
                if primary_button(ui, "시트 PNG + JSON 저장").clicked() {
                    let ids: Vec<String> = if state.selected_frame_ids.is_empty() {
                        project.frames.iter().map(|f| f.id.clone()).collect()
                    } else {
                        project
                            .frames
                            .iter()
                            .filter(|f| state.selected_frame_ids.contains(&f.id))
                            .map(|f| f.id.clone())
                            .collect()
                    };
                    action = GalleryAction::ExportSpritesheet(ids, state.cell_size, state.columns);
                }
            });
        }
    });

    (changed, action)
}
