//! Main eframe application shell coordinating multi-project workspace, drag-and-drop,
//! live Guide Board preview, global shortcuts, and crisp light studio theme.

use crate::clipboard_io::{
    copy_image_to_clipboard, copy_text_to_clipboard, load_image_from_path,
    paste_image_from_clipboard, pick_image_file_dialog, rgba_to_egui_color_image, save_png_dialog,
    LocalWorkspace,
};
use crate::cutout::pack_spritesheet;
use crate::guide_board::compose_guide_board;
use crate::model::{FrameRecord, ProjectData, StudioTab};
use crate::prompt::compose_prompt;
use crate::ui::camera_light_view::{show_camera_and_light, CameraLightUiState};
use crate::ui::composition_view::{show_composition_and_flow, CompositionUiState};
use crate::ui::cutout_modal::{show_cutout_modal, CutoutModalResult, CutoutSession};
use crate::ui::gallery_panel::{show_gallery_panel, GalleryAction, GalleryUiState, RightPanelTab};
use crate::ui::region_view::{show_region_and_refs, RegionAction, RegionUiState};
use crate::ui::skeleton_view::{show_pose_and_expression, SkeletonUiState};
use crate::ui::style_color_view::show_style_and_color;
use crate::ui::theme::{
    apply_studio_theme, bold_family, bold_font, nav_tab_button, outline_accent_button,
    primary_button, ACCENT, BG_APP, BG_CARD, BG_PANEL, BORDER_SUBTLE, MINT, ROSE, SUB_FONT_PX,
    TEXT_MAIN, TEXT_MUTED,
};
use egui::{Color32, FontId, Frame, Margin, RichText, Rounding, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use image::RgbaImage;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct VisualPromptApp {
    workspace: LocalWorkspace,
    project: ProjectData,
    base_image: Option<RgbaImage>,
    base_tex: Option<TextureHandle>,
    ref_images: HashMap<String, RgbaImage>,
    ref_textures: HashMap<String, TextureHandle>,
    frame_images: HashMap<String, RgbaImage>,
    frame_textures: HashMap<String, TextureHandle>,
    board_preview_tex: Option<TextureHandle>,
    board_panel_count: usize,
    board_dirty: bool,
    skeleton_ui: SkeletonUiState,
    camera_light_ui: CameraLightUiState,
    comp_ui: CompositionUiState,
    region_ui: RegionUiState,
    gallery_ui: GalleryUiState,
    cutout_session: Option<CutoutSession>,
    new_project_popup: bool,
    new_project_name: String,
    status_toast: Option<(String, bool, f64)>,
    dirty_since: Option<f64>,
    textures_initialized: bool,
}

impl VisualPromptApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_korean_fonts(&cc.egui_ctx);
        apply_studio_theme(&cc.egui_ctx);

        let workspace = LocalWorkspace::open_default();
        let project = workspace.load_project();

        let mut app = Self {
            workspace,
            project,
            base_image: None,
            base_tex: None,
            ref_images: HashMap::new(),
            ref_textures: HashMap::new(),
            frame_images: HashMap::new(),
            frame_textures: HashMap::new(),
            board_preview_tex: None,
            board_panel_count: 1,
            board_dirty: true,
            skeleton_ui: SkeletonUiState::default(),
            camera_light_ui: CameraLightUiState::default(),
            comp_ui: CompositionUiState::default(),
            region_ui: RegionUiState::default(),
            gallery_ui: GalleryUiState::default(),
            cutout_session: None,
            new_project_popup: false,
            new_project_name: String::new(),
            status_toast: None,
            dirty_since: None,
            textures_initialized: false,
        };
        app.reload_project_assets();
        app
    }

    fn reload_project_assets(&mut self) {
        self.base_image = self
            .project
            .base_image_file
            .as_deref()
            .and_then(|f| self.workspace.load_png(&self.workspace.assets_dir, f));
        self.base_tex = None;

        self.ref_images.clear();
        self.ref_textures.clear();
        for slot in &self.project.region_slots {
            if let Some(fname) = &slot.ref_image_file {
                if let Some(img) = self.workspace.load_png(&self.workspace.assets_dir, fname) {
                    self.ref_images.insert(fname.clone(), img);
                }
            }
        }

        self.frame_images.clear();
        self.frame_textures.clear();
        for f in &self.project.frames {
            if let Some(img) = self.workspace.load_png(&self.workspace.frames_dir, &f.processed_file) {
                self.frame_images.insert(f.id.clone(), img);
            }
        }

        self.skeleton_ui.undo_stack.clear();
        self.skeleton_ui.redo_stack.clear();
        self.camera_light_ui.light_dirty = true;
        self.gallery_ui.selected_frame_ids.clear();
        self.gallery_ui.onion_frame_id = None;
        self.gallery_ui.custom_prompt_override = None;
        self.textures_initialized = false;
        self.board_dirty = true;
    }

    fn set_toast(&mut self, ctx: &egui::Context, msg: impl Into<String>, is_error: bool) {
        let now = ctx.input(|i| i.time);
        self.status_toast = Some((msg.into(), is_error, now + 3.2));
    }

    fn mark_dirty(&mut self, ctx: &egui::Context) {
        self.dirty_since = Some(ctx.input(|i| i.time));
        self.board_dirty = true;
    }

    fn flush_project(&mut self) {
        self.dirty_since = None;
        let _ = self.workspace.save_project(&self.project);
    }

    fn ensure_textures(&mut self, ctx: &egui::Context) {
        if !self.textures_initialized {
            if let Some(img) = &self.base_image {
                self.base_tex = Some(ctx.load_texture("base_img", rgba_to_egui_color_image(img), TextureOptions::LINEAR));
            }
            for (fname, img) in &self.ref_images {
                let tex = ctx.load_texture(format!("ref_{fname}"), rgba_to_egui_color_image(img), TextureOptions::LINEAR);
                self.ref_textures.insert(fname.clone(), tex);
            }
            for (fid, img) in &self.frame_images {
                let tex = ctx.load_texture(format!("frame_{fid}"), rgba_to_egui_color_image(img), TextureOptions::LINEAR);
                self.frame_textures.insert(fid.clone(), tex);
            }
            self.textures_initialized = true;
        }

        if self.board_dirty || self.board_preview_tex.is_none() {
            let (board, count) = compose_guide_board(&self.project, self.base_image.as_ref(), &self.ref_images);
            // Resize miniature preview for instant UI responsiveness.
            let max_dim = 480u32;
            let preview = if board.width().max(board.height()) > max_dim {
                let s = max_dim as f32 / board.width().max(board.height()) as f32;
                image::imageops::resize(
                    &board,
                    ((board.width() as f32 * s).round() as u32).max(1),
                    ((board.height() as f32 * s).round() as u32).max(1),
                    image::imageops::FilterType::Triangle,
                )
            } else {
                board
            };
            self.board_preview_tex = Some(ctx.load_texture(
                "guide_board_preview",
                rgba_to_egui_color_image(&preview),
                TextureOptions::LINEAR,
            ));
            self.board_panel_count = count;
            self.board_dirty = false;
        }
    }

    fn set_base_image(&mut self, ctx: &egui::Context, name: String, img: RgbaImage) {
        let fname = format!("base_{}.png", unix_millis());
        match self.workspace.save_png(&self.workspace.assets_dir, &fname, &img) {
            Ok(_) => {
                self.project.base_image_file = Some(fname);
                self.project.base_image_name = name;
                self.base_tex = Some(ctx.load_texture("base_img", rgba_to_egui_color_image(&img), TextureOptions::LINEAR));
                self.base_image = Some(img);
                self.board_dirty = true;
                self.flush_project();
                self.set_toast(ctx, "기준 이미지를 올렸어요.", false);
            }
            Err(e) => self.set_toast(ctx, e, true),
        }
    }

    fn upload_base_image(&mut self, ctx: &egui::Context) {
        if let Some((name, img)) = pick_image_file_dialog("기준 이미지 선택") {
            self.set_base_image(ctx, name, img);
        }
    }

    fn current_prompt(&self) -> String {
        self.gallery_ui
            .custom_prompt_override
            .clone()
            .unwrap_or_else(|| compose_prompt(&self.project))
    }

    fn copy_guide_board_now(&mut self, ctx: &egui::Context) {
        let (board, count) = compose_guide_board(&self.project, self.base_image.as_ref(), &self.ref_images);
        match copy_image_to_clipboard(&board) {
            Ok(_) => self.set_toast(ctx, format!("통합 보드({count}패널) 복사 완료"), false),
            Err(e) => self.set_toast(ctx, e, true),
        }
    }

    fn copy_prompt_now(&mut self, ctx: &egui::Context) {
        let prompt = self.current_prompt();
        match copy_text_to_clipboard(&prompt) {
            Ok(_) => self.set_toast(ctx, "프롬프트 복사 완료", false),
            Err(e) => self.set_toast(ctx, e, true),
        }
    }

    fn open_new_cutout_session(&mut self, img: RgbaImage) {
        let mut settings = self.project.default_cutout.clone();
        settings.chroma_key = self.project.chroma_key;
        let label = format!("프레임 {}", self.project.frames.len() + 1);
        self.cutout_session = Some(CutoutSession::new(None, "누끼 조정".into(), label, img, settings));
    }

    fn handle_paste_clipboard(&mut self, ctx: &egui::Context) {
        match paste_image_from_clipboard() {
            Ok(img) => self.open_new_cutout_session(img),
            Err(e) => self.set_toast(ctx, e, true),
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        let pointer_x = ctx.input(|i| i.pointer.hover_pos().map(|p| p.x));
        let screen_w = ctx.screen_rect().width();
        // Dropping on the right gallery column opens Cutout Studio directly; main area sets Base Image.
        let dropped_on_right = self.cutout_session.is_some()
            || pointer_x.map_or(false, |x| x > screen_w - 360.0);

        for f in dropped {
            let loaded = f.path.as_deref().and_then(load_image_from_path).or_else(|| {
                let bytes = f.bytes.as_deref()?;
                let img = image::load_from_memory(bytes).ok()?.to_rgba8();
                Some((f.name.clone(), img))
            });
            if let Some((name, img)) = loaded {
                if dropped_on_right {
                    self.open_new_cutout_session(img);
                    self.set_toast(ctx, format!("'{name}' 누끼 조정 창을 열었어요."), false);
                } else {
                    self.set_base_image(ctx, name, img);
                }
                break;
            }
        }
    }

    fn handle_confirm_cutout(&mut self, ctx: &egui::Context) {
        let Some(session) = self.cutout_session.take() else {
            return;
        };
        let final_img = session.render_final_image();
        self.project.default_cutout = session.settings.clone();

        if let Some(fid) = session.edit_frame_id {
            if let Some(rec) = self.project.frames.iter_mut().find(|f| f.id == fid) {
                rec.label = session.label;
                rec.cutout_settings = session.settings;
                let _ = self.workspace.save_png(&self.workspace.frames_dir, &rec.processed_file, &final_img);
                let tex = ctx.load_texture(format!("frame_{fid}_{}", unix_millis()), rgba_to_egui_color_image(&final_img), TextureOptions::LINEAR);
                self.frame_textures.insert(fid.clone(), tex);
                self.frame_images.insert(fid, final_img);
                self.flush_project();
                self.set_toast(ctx, "누끼를 다시 저장했어요.", false);
            }
        } else {
            let fid = format!("f_{}", unix_millis());
            let proc_file = format!("{fid}.png");
            let raw_file = format!("raw_{fid}.png");
            let _ = self.workspace.save_png(&self.workspace.frames_dir, &proc_file, &final_img);
            let _ = self.workspace.save_png(&self.workspace.raw_dir, &raw_file, &session.raw_image);
            let prompt_used = self.current_prompt();
            self.project.frames.insert(
                0,
                FrameRecord {
                    id: fid.clone(),
                    label: session.label,
                    processed_file: proc_file,
                    raw_file,
                    cutout_settings: session.settings,
                    prompt_used,
                },
            );
            let tex = ctx.load_texture(format!("frame_{fid}"), rgba_to_egui_color_image(&final_img), TextureOptions::LINEAR);
            self.frame_textures.insert(fid.clone(), tex);
            self.frame_images.insert(fid, final_img);
            self.gallery_ui.active_tab = RightPanelTab::Results;
            self.flush_project();
            self.set_toast(ctx, "프레임을 저장했어요.", false);
        }
    }
}

impl eframe::App for VisualPromptApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_project();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ensure_textures(ctx);
        self.handle_dropped_files(ctx);

        // Debounced auto-save
        if let Some(ts) = self.dirty_since {
            if ctx.input(|i| i.time) - ts >= 0.45 {
                self.flush_project();
            }
        }

        // Global shortcuts when not typing in text fields & no modal open
        if !ctx.wants_keyboard_input() && self.cutout_session.is_none() {
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Num1)) {
                self.copy_guide_board_now(ctx);
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Num2)) {
                self.copy_prompt_now(ctx);
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::V)) {
                self.handle_paste_clipboard(ctx);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Space)) && self.project.frames.len() >= 2 {
                self.gallery_ui.is_playing = !self.gallery_ui.is_playing;
            }
        }

        // Top Navigation & Project Switcher Bar
        egui::TopBottomPanel::top("top_bar")
            .frame(
                Frame::none()
                    .fill(BG_CARD)
                    .inner_margin(Margin::symmetric(14.0, 9.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Brand badge
                    let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                    ui.painter().rect_filled(badge_rect, 7.0, ACCENT);
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "V",
                        bold_font(16.0),
                        Color32::WHITE,
                    );
                    ui.label(RichText::new("Visual Prompt Studio").font(bold_font(15.0)));

                    // Multi-project switcher
                    ui.separator();
                    let active_name = self.workspace.active_project_name();
                    let mut switch_to: Option<String> = None;
                    egui::ComboBox::from_id_salt("project_switcher")
                        .selected_text(&active_name)
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for p in &self.workspace.projects {
                                if ui.selectable_label(p.id == self.workspace.active_project_id, &p.name).clicked() {
                                    switch_to = Some(p.id.clone());
                                }
                            }
                        });
                    if let Some(pid) = switch_to {
                        self.flush_project();
                        self.project = self.workspace.switch_project(&pid);
                        self.reload_project_assets();
                        self.set_toast(ctx, format!("'{}' 프로젝트를 열었어요.", self.workspace.active_project_name()), false);
                    }
                    if ui.small_button("+").on_hover_text("새 프로젝트 만들기").clicked() {
                        self.new_project_popup = true;
                        self.new_project_name.clear();
                    }
                    if self.workspace.projects.len() > 1
                        && ui.small_button("−").on_hover_text("현재 프로젝트 삭제").clicked()
                    {
                        if let Some(next_proj) = self.workspace.delete_active_project() {
                            self.project = next_proj;
                            self.reload_project_assets();
                            self.set_toast(ctx, "프로젝트를 삭제했어요.", false);
                        }
                    }

                    // Segmented Tabs with board inclusion indicator dots
                    ui.separator();
                    let inc = &self.project.included;
                    let tabs = [
                        (StudioTab::PoseExpr, "포즈 · 표정", inc.pose || inc.expression),
                        (StudioTab::CameraLight, "구도 · 조명", inc.camera || inc.lighting),
                        (StudioTab::CompositionFlow, "배치 · 흐름", inc.composition),
                        (StudioTab::RegionRef, "부분 수정 · 참고", inc.region_edit),
                        (StudioTab::ColorStyle, "색감 · 화풍", inc.color_style),
                    ];
                    for (tab, label, is_inc) in tabs {
                        if nav_tab_button(ui, self.project.active_tab == tab, is_inc, label).clicked() {
                            self.project.active_tab = tab;
                            self.mark_dirty(ctx);
                        }
                    }

                    // Right primary actions + base character thumbnail preview
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if outline_accent_button(ui, "프롬프트 복사").on_hover_text("Ctrl+2").clicked() {
                            self.copy_prompt_now(ctx);
                        }
                        if primary_button(ui, "보드 복사").on_hover_text("Ctrl+1").clicked() {
                            self.copy_guide_board_now(ctx);
                        }
                        let base_lbl = if self.base_image.is_some() { "기준 교체" } else { "기준 이미지" };
                        if ui.button(base_lbl).clicked() {
                            self.upload_base_image(ctx);
                        }
                        if let Some(tex) = &self.base_tex {
                            ui.image((tex.id(), Vec2::splat(26.0)));
                        }
                    });
                });
            });

        // Bottom Notes, Shortcuts & Status Bar
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .inner_margin(Margin::symmetric(14.0, 7.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("추가 메모").small().color(TEXT_MUTED));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.project.extra_notes)
                                .hint_text("예: 바람에 날리는 머리카락, 깔끔한 셀 채색")
                                .desired_width((ui.available_width() - 410.0).max(160.0)),
                        )
                        .changed()
                    {
                        self.mark_dirty(ctx);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some((msg, is_err, until)) = &self.status_toast {
                            if ctx.input(|i| i.time) <= *until {
                                let col = if *is_err { ROSE } else { MINT };
                                Frame::none()
                                    .fill(BG_CARD)
                                    .stroke(Stroke::new(1.0_f32, col))
                                    .rounding(Rounding::same(12.0))
                                    .inner_margin(Margin::symmetric(10.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(msg).small().strong().color(col));
                                    });
                                return;
                            }
                        }
                        ui.label(
                            RichText::new("Ctrl+1 보드복사 · Ctrl+2 프롬프트 · Ctrl+V 누끼 · Ctrl+Z 되돌리기")
                                .size(SUB_FONT_PX)
                                .color(TEXT_MUTED),
                        );
                    });
                });
            });

        // Right Sidebar
        let auto_prompt = compose_prompt(&self.project);
        let mut gallery_action = GalleryAction::None;
        let mut gallery_changed = false;
        egui::SidePanel::right("right_gallery")
            .default_width(335.0)
            .min_width(300.0)
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .inner_margin(Margin::same(10.0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                let (ch, act) = show_gallery_panel(
                    ui,
                    ctx,
                    &mut self.project,
                    &mut self.gallery_ui,
                    &auto_prompt,
                    self.board_preview_tex.as_ref(),
                    self.board_panel_count,
                    &self.frame_textures,
                );
                gallery_changed = ch;
                gallery_action = act;
            });
        if gallery_changed {
            self.mark_dirty(ctx);
        }

        // Main Workspace Area
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG_APP).inner_margin(Margin::same(12.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let onion_tex = self
                        .gallery_ui
                        .onion_frame_id
                        .as_deref()
                        .and_then(|id| self.frame_textures.get(id));

                    let edited;
                    let mut reg_action = RegionAction::None;
                    match self.project.active_tab {
                        StudioTab::PoseExpr => {
                            edited = show_pose_and_expression(
                                ui,
                                &mut self.project,
                                &mut self.skeleton_ui,
                                self.base_tex.as_ref(),
                                onion_tex,
                            );
                        }
                        StudioTab::CameraLight => {
                            edited = show_camera_and_light(ui, &mut self.project, &mut self.camera_light_ui);
                        }
                        StudioTab::CompositionFlow => {
                            edited = show_composition_and_flow(
                                ui,
                                &mut self.project,
                                &mut self.comp_ui,
                                self.base_tex.as_ref(),
                            );
                        }
                        StudioTab::RegionRef => {
                            let (ch, act) = show_region_and_refs(
                                ui,
                                &mut self.project,
                                &mut self.region_ui,
                                self.base_tex.as_ref(),
                                &self.ref_textures,
                            );
                            edited = ch;
                            reg_action = act;
                        }
                        StudioTab::ColorStyle => {
                            edited = show_style_and_color(ui, &mut self.project);
                        }
                    }

                    if edited {
                        self.mark_dirty(ctx);
                    }

                    match reg_action {
                        RegionAction::None => {}
                        RegionAction::PickRefImage(color) => {
                            if let Some((name, img)) = pick_image_file_dialog("참고 이미지 선택") {
                                let fname = format!("ref_{:?}_{}.png", color, unix_millis());
                                if self.workspace.save_png(&self.workspace.assets_dir, &fname, &img).is_ok() {
                                    let tex = ctx.load_texture(format!("ref_{fname}"), rgba_to_egui_color_image(&img), TextureOptions::LINEAR);
                                    self.ref_textures.insert(fname.clone(), tex);
                                    self.ref_images.insert(fname.clone(), img);
                                    if let Some(slot) = self.project.region_slots.iter_mut().find(|s| s.color == color) {
                                        slot.ref_image_file = Some(fname);
                                        slot.ref_image_name = name;
                                    }
                                    self.project.included.region_edit = true;
                                    self.board_dirty = true;
                                    self.flush_project();
                                    self.set_toast(ctx, "참고 이미지를 연결했어요.", false);
                                }
                            }
                        }
                        RegionAction::ClearRefImage(color) => {
                            if let Some(slot) = self.project.region_slots.iter_mut().find(|s| s.color == color) {
                                slot.ref_image_file = None;
                                slot.ref_image_name.clear();
                            }
                            self.board_dirty = true;
                            self.flush_project();
                        }
                    }
                });
            });

        // Handle right-sidebar actions
        match gallery_action {
            GalleryAction::None => {}
            GalleryAction::CopyGuideBoard => self.copy_guide_board_now(ctx),
            GalleryAction::SaveGuideBoard => {
                let (board, _) = compose_guide_board(&self.project, self.base_image.as_ref(), &self.ref_images);
                match save_png_dialog("guide_board.png", &board) {
                    Ok(Some(_)) => self.set_toast(ctx, "가이드 보드를 저장했어요.", false),
                    Ok(None) => {}
                    Err(e) => self.set_toast(ctx, e, true),
                }
            }
            GalleryAction::CopyPrompt => self.copy_prompt_now(ctx),
            GalleryAction::PasteFromClipboard => self.handle_paste_clipboard(ctx),
            GalleryAction::OpenResultFile => {
                if let Some((_, img)) = pick_image_file_dialog("결과 이미지 열기") {
                    self.open_new_cutout_session(img);
                }
            }
            GalleryAction::EditCutout(fid) => {
                if let Some(rec) = self.project.frames.iter().find(|f| f.id == fid).cloned() {
                    let raw = self
                        .workspace
                        .load_png(&self.workspace.raw_dir, &rec.raw_file)
                        .or_else(|| self.frame_images.get(&fid).cloned());
                    if let Some(raw_img) = raw {
                        self.cutout_session = Some(CutoutSession::new(
                            Some(fid),
                            "누끼 다시 조정".into(),
                            rec.label,
                            raw_img,
                            rec.cutout_settings,
                        ));
                    }
                }
            }
            GalleryAction::SendToRegion(fid) => {
                if let Some(img) = self.frame_images.get(&fid).cloned() {
                    let fname = format!("base_from_{fid}.png");
                    if self.workspace.save_png(&self.workspace.assets_dir, &fname, &img).is_ok() {
                        self.project.base_image_file = Some(fname);
                        self.base_tex = Some(ctx.load_texture("base_img", rgba_to_egui_color_image(&img), TextureOptions::LINEAR));
                        self.base_image = Some(img);
                        self.project.active_tab = StudioTab::RegionRef;
                        self.project.included.region_edit = true;
                        self.board_dirty = true;
                        self.flush_project();
                        self.set_toast(ctx, "부분 수정 대상으로 불러왔어요.", false);
                    }
                }
            }
            GalleryAction::SaveSingleFrame(fid) => {
                if let Some(img) = self.frame_images.get(&fid) {
                    match save_png_dialog(&format!("{fid}.png"), img) {
                        Ok(Some(_)) => self.set_toast(ctx, "프레임을 저장했어요.", false),
                        Ok(None) => {}
                        Err(e) => self.set_toast(ctx, e, true),
                    }
                }
            }
            GalleryAction::DeleteFrame(fid) => {
                self.project.frames.retain(|f| f.id != fid);
                self.frame_images.remove(&fid);
                self.frame_textures.remove(&fid);
                self.gallery_ui.selected_frame_ids.remove(&fid);
                if self.gallery_ui.onion_frame_id.as_deref() == Some(fid.as_str()) {
                    self.gallery_ui.onion_frame_id = None;
                }
                self.flush_project();
                self.set_toast(ctx, "프레임을 삭제했어요.", false);
            }
            GalleryAction::ExportSpritesheet(ids, cell, cols) => {
                let items: Vec<(String, String, RgbaImage)> = ids
                    .into_iter()
                    .filter_map(|id| {
                        let rec = self.project.frames.iter().find(|f| f.id == id)?;
                        let img = self.frame_images.get(&id)?.clone();
                        Some((id, rec.label.clone(), img))
                    })
                    .collect();
                match pack_spritesheet(&items, cell, cell, cols) {
                    Ok((sheet, meta_json)) => match save_png_dialog("spritesheet.png", &sheet) {
                        Ok(Some(png_path)) => {
                            let json_path = png_path.with_extension("json");
                            let _ = std::fs::write(&json_path, meta_json);
                            self.set_toast(ctx, "스프라이트 시트와 JSON을 저장했어요.", false);
                        }
                        Ok(None) => {}
                        Err(e) => self.set_toast(ctx, e, true),
                    },
                    Err(e) => self.set_toast(ctx, e, true),
                }
            }
        }

        // New Project Popup
        if self.new_project_popup {
            egui::Window::new("새 프로젝트")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("캐릭터나 작업 이름");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_project_name)
                            .hint_text("예: 마법사 소녀")
                            .desired_width(220.0),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("취소").clicked() {
                            self.new_project_popup = false;
                        }
                        if primary_button(ui, "만들기").clicked() {
                            self.flush_project();
                            self.project = self.workspace.create_project(&self.new_project_name);
                            self.reload_project_assets();
                            self.new_project_popup = false;
                            self.set_toast(ctx, format!("'{}' 프로젝트를 만들었어요.", self.workspace.active_project_name()), false);
                        }
                    });
                });
        }

        // Drag-and-Drop Hover Overlay
        if !ctx.input(|i| i.raw.hovered_files.is_empty()) {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(241, 245, 250, 215));
            painter.rect_stroke(screen.shrink(14.0), 12.0, Stroke::new(2.5_f32, ACCENT));
            let pointer_x = ctx.input(|i| i.pointer.hover_pos().map(|p| p.x));
            let on_right = self.cutout_session.is_some()
                || pointer_x.map_or(false, |x| x > screen.width() - 360.0);
            let msg = if on_right {
                "여기에 놓으면 누끼 조정 창으로 열려요"
            } else {
                "여기에 놓으면 기준 이미지로 등록돼요"
            };
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                msg,
                FontId::proportional(20.0),
                TEXT_MAIN,
            );
        }

        // Modal overlay: Interactive Cutout Studio
        if let Some(session) = self.cutout_session.as_mut() {
            match show_cutout_modal(ctx, session) {
                CutoutModalResult::KeepOpen => {}
                CutoutModalResult::Cancel => self.cutout_session = None,
                CutoutModalResult::Confirm => self.handle_confirm_cutout(ctx),
            }
        }
    }
}

fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn configure_korean_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let regular_candidates = [
        r"C:\Windows\Fonts\malgun.ttf",
        r"C:\Windows\Fonts\NanumGothic.ttf",
        r"C:\Windows\Fonts\gulim.ttc",
    ];
    let mut regular_loaded = false;
    for path in regular_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert("korean".to_owned(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "korean".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("korean".to_owned());
            regular_loaded = true;
            break;
        }
    }

    let bold_candidates = [
        r"C:\Windows\Fonts\malgunbd.ttf",
        r"C:\Windows\Fonts\NanumGothicBold.ttf",
    ];
    let mut bold_list = Vec::new();
    for path in bold_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert("korean_bold".to_owned(), egui::FontData::from_owned(bytes));
            bold_list.push("korean_bold".to_owned());
            break;
        }
    }
    if regular_loaded {
        bold_list.push("korean".to_owned());
    }
    if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional).cloned() {
        for f in prop {
            if !bold_list.contains(&f) {
                bold_list.push(f);
            }
        }
    }
    fonts.families.insert(bold_family(), bold_list);
    ctx.set_fonts(fonts);
}
