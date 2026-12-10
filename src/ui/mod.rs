pub mod camera_light_view;
pub mod composition_view;
pub mod cutout_modal;
pub mod gallery_panel;
pub mod region_view;
pub mod skeleton_view;
pub mod style_color_view;
pub mod theme;

use egui::{Color32, Pos2, Rect, TextureHandle, Vec2};

/// Draw a clean light checkerboard pattern for transparent PNG previews.
pub fn draw_checkerboard(painter: &egui::Painter, rect: Rect, cell: f32) {
    let c1 = Color32::from_rgb(236, 241, 248);
    let c2 = Color32::from_rgb(220, 228, 239);
    painter.rect_filled(rect, 6.0, c1);
    let cols = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    for r in 0..rows {
        for c in 0..cols {
            if (r + c) % 2 == 1 {
                let x = rect.min.x + c as f32 * cell;
                let y = rect.min.y + r as f32 * cell;
                let tile = Rect::from_min_max(
                    Pos2::new(x, y),
                    Pos2::new((x + cell).min(rect.max.x), (y + cell).min(rect.max.y)),
                );
                painter.rect_filled(tile, 0.0, c2);
            }
        }
    }
}

/// Draw a texture aspect-fitted inside a target rectangle with optional tint alpha.
pub fn draw_texture_fit(painter: &egui::Painter, rect: Rect, tex: &TextureHandle, alpha: u8) {
    let size = tex.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    let draw_size = Vec2::new(size.x * scale, size.y * scale);
    let draw_rect = Rect::from_center_size(rect.center(), draw_size);
    painter.image(
        tex.id(),
        draw_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
    );
}
