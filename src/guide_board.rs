//! Pure-Rust rasterizer that composes active visual modules into a unified Guide Board PNG.

use crate::model::{
    depth_scale, shade_rgb_by_depth, CameraState, ColorSwatch, FlowArrow, LightingState,
    ProjectData, SceneBlock, ShotType, SkeletonPose,
};
use image::{imageops::FilterType, Rgba, RgbaImage};
use std::collections::HashMap;

fn blend_pixel(img: &mut RgbaImage, x: i32, y: i32, color: [u8; 4]) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let a = color[3] as f32 / 255.0;
    if a <= 0.0 {
        return;
    }
    let dst = img.get_pixel_mut(x as u32, y as u32);
    if a >= 0.999 {
        *dst = Rgba(color);
        return;
    }
    let inv = 1.0 - a;
    dst.0[0] = (color[0] as f32 * a + dst.0[0] as f32 * inv).round() as u8;
    dst.0[1] = (color[1] as f32 * a + dst.0[1] as f32 * inv).round() as u8;
    dst.0[2] = (color[2] as f32 * a + dst.0[2] as f32 * inv).round() as u8;
    dst.0[3] = 255;
}

pub fn draw_disc(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, color: [u8; 4]) {
    let r2 = r * r;
    let x0 = (cx - r).floor() as i32;
    let x1 = (cx + r).ceil() as i32;
    let y0 = (cy - r).floor() as i32;
    let y1 = (cy + r).ceil() as i32;
    for y in y0..=y1 {
        let dy = y as f32 - cy;
        for x in x0..=x1 {
            let dx = x as f32 - cx;
            if dx * dx + dy * dy <= r2 {
                blend_pixel(img, x, y, color);
            }
        }
    }
}

pub fn draw_tapered_segment(
    img: &mut RgbaImage,
    x1: f32,
    y1: f32,
    r1: f32,
    x2: f32,
    y2: f32,
    r2: f32,
    color: [u8; 4],
) {
    let steps = ((x2 - x1).hypot(y2 - y1).ceil() as i32).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = x1 + (x2 - x1) * t;
        let y = y1 + (y2 - y1) * t;
        let r = r1 + (r2 - r1) * t;
        draw_disc(img, x, y, r, color);
    }
}

fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, color: [u8; 4]) {
    for py in y..(y + h) {
        for px in x..(x + w) {
            blend_pixel(img, px, py, color);
        }
    }
}

fn stroke_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, thickness: i32, color: [u8; 4]) {
    fill_rect(img, x, y, w, thickness, color);
    fill_rect(img, x, y + h - thickness, w, thickness, color);
    fill_rect(img, x, y, thickness, h, color);
    fill_rect(img, x + w - thickness, y, thickness, h, color);
}

pub fn rasterize_pose_guide(pose: &SkeletonPose, size: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(size, size, Rgba([14, 17, 25, 255]));
    let s = size as f32;
    let base_r = (s * 0.015).max(4.5);

    for (bone, avg_z) in pose.sorted_bones() {
        let a = &pose.joints[bone.from];
        let b = &pose.joints[bone.to];
        let r1 = base_r * depth_scale(a.z) * if bone.is_gaze { 0.55 } else { 0.9 };
        let r2 = base_r * depth_scale(b.z) * if bone.is_gaze { 0.35 } else { 0.9 };
        let rgb = shade_rgb_by_depth(bone.rgb, avg_z);
        draw_tapered_segment(
            &mut img,
            a.x * s,
            a.y * s,
            r1 + 1.5,
            b.x * s,
            b.y * s,
            r2 + 1.5,
            [12, 15, 24, 255],
        );
        draw_tapered_segment(
            &mut img,
            a.x * s,
            a.y * s,
            r1,
            b.x * s,
            b.y * s,
            r2,
            [rgb[0], rgb[1], rgb[2], 255],
        );
    }

    let mut joints: Vec<(&String, &crate::model::Joint3D)> = pose.joints.iter().collect();
    joints.sort_by(|a, b| a.1.z.partial_cmp(&b.1.z).unwrap_or(std::cmp::Ordering::Equal));
    for (jid, j) in joints {
        let sc = depth_scale(j.z);
        let r = if jid == "head" {
            (s * 0.036).max(12.0) * sc
        } else if jid == "gaze_target" {
            (s * 0.011).max(4.0) * sc
        } else {
            (s * 0.015).max(5.0) * sc
        };
        let base_rgb = if jid == "head" {
            [255, 224, 150]
        } else if jid == "gaze_target" {
            [253, 224, 71]
        } else if jid.starts_with("left_") {
            [56, 189, 248]
        } else if jid.starts_with("right_") {
            [251, 113, 133]
        } else {
            [226, 232, 240]
        };
        let rgb = shade_rgb_by_depth(base_rgb, j.z);
        draw_disc(&mut img, j.x * s, j.y * s, r + 1.5, [10, 13, 20, 255]);
        draw_disc(&mut img, j.x * s, j.y * s, r, [rgb[0], rgb[1], rgb[2], 255]);
    }
    img
}

pub fn rasterize_light_sphere(lighting: &LightingState, size: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(size, size, Rgba([13, 17, 27, 255]));
    let s = size as f32;
    let cx = s * 0.5;
    let cy = s * 0.5;
    let radius = s * 0.31;
    let orbit_r = s * 0.42;
    let soft_wrap = lighting.shadow_softness * 0.45;

    let active_lights: Vec<(f32, f32, f32, [u8; 3], f32)> = lighting
        .lights
        .iter()
        .filter(|l| l.enabled && l.intensity > 0.01)
        .map(|l| {
            let len = (l.x * l.x + l.y * l.y + l.z * l.z).sqrt().max(0.001);
            (l.x / len, l.y / len, l.z / len, l.rgb, l.intensity)
        })
        .collect();

    let min_x = (cx - radius - 1.0).max(0.0) as u32;
    let max_x = (cx + radius + 1.0).min(s - 1.0) as u32;
    let min_y = (cy - radius - 1.0).max(0.0) as u32;
    let max_y = (cy + radius + 1.0).min(s - 1.0) as u32;

    for py in min_y..=max_y {
        let ny = (py as f32 - cy) / radius;
        let ny2 = ny * ny;
        for px in min_x..=max_x {
            let nx = (px as f32 - cx) / radius;
            let d2 = nx * nx + ny2;
            if d2 > 1.0 {
                continue;
            }
            let nz = (1.0 - d2).max(0.0).sqrt();

            let mut r = lighting.ambient_rgb[0] as f32 * lighting.ambient_intensity;
            let mut g = lighting.ambient_rgb[1] as f32 * lighting.ambient_intensity;
            let mut b = lighting.ambient_rgb[2] as f32 * lighting.ambient_intensity;

            for &(lx, ly, lz, rgb, intensity) in &active_lights {
                let dot = nx * lx + ny * ly + nz * lz;
                let mut diff = ((dot + soft_wrap) / (1.0 + soft_wrap)).max(0.0);
                if lighting.shadow_softness < 0.25 {
                    diff = if diff > 0.35 { 0.85 + diff * 0.15 } else { diff * 0.45 };
                }
                let rim = if lz < 0.0 {
                    (1.0 - nz).powf(2.2) * (0.6 + dot).max(0.0) * 0.85
                } else {
                    0.0
                };
                let half_z = (lz + 1.0) * 0.5;
                let spec = ((nx * lx + ny * ly + nz * half_z).max(0.0)).powf(18.0) * 0.28;
                let contrib = (diff * 0.82 + rim + spec) * intensity;

                r += rgb[0] as f32 * contrib;
                g += rgb[1] as f32 * contrib;
                b += rgb[2] as f32 * contrib;
            }

            img.put_pixel(
                px,
                py,
                Rgba([
                    r.clamp(0.0, 255.0) as u8,
                    g.clamp(0.0, 255.0) as u8,
                    b.clamp(0.0, 255.0) as u8,
                    255,
                ]),
            );
        }
    }

    for l in &lighting.lights {
        if !l.enabled {
            continue;
        }
        let lx = cx + l.x * orbit_r;
        let ly = cy + l.y * orbit_r;
        draw_tapered_segment(&mut img, lx, ly, 1.4, cx, cy, 1.0, [l.rgb[0], l.rgb[1], l.rgb[2], 130]);
        let r = if l.z < -0.15 { 7.0 } else { 10.0 };
        draw_disc(&mut img, lx, ly, r, [l.rgb[0], l.rgb[1], l.rgb[2], 255]);
    }
    img
}

pub fn rasterize_camera_guide(cam: &CameraState, size: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(size, size, Rgba([15, 19, 30, 255]));
    let s = size as f32;
    let fov = match cam.lens {
        crate::model::LensType::Wide => 2.4,
        crate::model::LensType::Standard => 4.2,
        crate::model::LensType::Telephoto => 7.5,
    };
    let (shot_scale, offset_y) = match cam.shot {
        ShotType::Closeup => (1.9, 0.24),
        ShotType::Bust => (1.42, 0.15),
        ShotType::Waist => (1.05, 0.07),
        ShotType::Full => (0.72, 0.0),
        ShotType::Wide => (0.50, -0.01),
    };
    let base_scale = s * 0.34 * shot_scale;
    let cx = s * 0.5;
    let cy = s * (0.5 + offset_y);

    let proj = |x: f32, y: f32, z: f32| -> (f32, f32) {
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
        (cx + x3 * base_scale * f, cy + y3 * base_scale * f)
    };

    // Simple 3D oriented figure skeleton + gaze arrow
    let segments = [
        ((-0.14, 0.82, 0.0), (-0.14, 0.14, 0.0), [100, 116, 139, 255], 7.0),
        ((0.14, 0.82, 0.0), (0.14, 0.14, 0.0), [100, 116, 139, 255], 7.0),
        ((0.0, 0.16, 0.0), (0.0, -0.35, 0.0), [79, 134, 247, 255], 16.0),
        ((-0.24, -0.32, 0.0), (0.24, -0.32, 0.0), [79, 134, 247, 255], 10.0),
        ((0.0, -0.35, 0.0), (0.0, -0.58, 0.0), [252, 217, 182, 255], 9.0),
        ((0.0, -0.58, -0.12), (0.0, -0.58, -0.46), [250, 204, 21, 255], 4.0),
    ];
    for ((x1, y1, z1), (x2, y2, z2), col, r) in segments {
        let (ax, ay) = proj(x1, y1, z1);
        let (bx, by) = proj(x2, y2, z2);
        draw_tapered_segment(&mut img, ax, ay, r, bx, by, r, col);
    }
    let (hx, hy) = proj(0.0, -0.58, 0.0);
    draw_disc(&mut img, hx, hy, 22.0 * shot_scale.min(1.4), [252, 217, 182, 255]);
    stroke_rect(&mut img, 12, 12, size as i32 - 24, size as i32 - 24, 2, [70, 90, 130, 255]);
    img
}

pub fn rasterize_composition_guide(blocks: &[SceneBlock], arrows: &[FlowArrow], size: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(size, size, Rgba([15, 20, 32, 255]));
    let s = size as f32;
    let mut sorted = blocks.to_vec();
    sorted.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));

    for b in &sorted {
        let alpha = if b.z >= 0.35 { 130 } else if b.z <= -0.35 { 55 } else { 85 };
        fill_rect(
            &mut img,
            (b.x * s) as i32,
            (b.y * s) as i32,
            (b.w * s) as i32,
            (b.h * s) as i32,
            [b.rgb[0], b.rgb[1], b.rgb[2], alpha],
        );
        stroke_rect(
            &mut img,
            (b.x * s) as i32,
            (b.y * s) as i32,
            (b.w * s) as i32,
            (b.h * s) as i32,
            3,
            [b.rgb[0], b.rgb[1], b.rgb[2], 255],
        );
    }

    for a in arrows {
        let rgb = a.kind.rgb();
        let col = [rgb[0], rgb[1], rgb[2], 255];
        for win in a.points.windows(2) {
            draw_tapered_segment(
                &mut img,
                win[0][0] * s,
                win[0][1] * s,
                3.5,
                win[1][0] * s,
                win[1][1] * s,
                3.5,
                col,
            );
        }
        if let Some(&last) = a.points.last() {
            draw_disc(&mut img, last[0] * s, last[1] * s, 8.0, col);
        }
    }
    img
}

pub fn rasterize_expression_sketch(project: &ProjectData, size: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(size, size, Rgba([255, 255, 255, 255]));
    let s = size as f32;
    for stroke in &project.expression_strokes {
        let col = if stroke.is_eraser {
            [255, 255, 255, 255]
        } else {
            [stroke.rgb[0], stroke.rgb[1], stroke.rgb[2], 255]
        };
        let r = (stroke.width * (s / 340.0) * 0.5).max(1.5);
        for win in stroke.points.windows(2) {
            draw_tapered_segment(&mut img, win[0][0] * s, win[0][1] * s, r, win[1][0] * s, win[1][1] * s, r, col);
        }
    }
    img
}

pub fn rasterize_region_markup(base: Option<&RgbaImage>, project: &ProjectData, size: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(size, size, Rgba([24, 30, 44, 255]));
    if let Some(src) = base {
        let fitted = fit_image_in_square(src, size);
        image::imageops::overlay(&mut img, &fitted, 0, 0);
    }
    let s = size as f32;
    for op in &project.region_ops {
        if op.is_erase || op.points.is_empty() {
            continue;
        }
        let rgb = op.color.rgb();
        let col = [rgb[0], rgb[1], rgb[2], 125];
        if op.is_box && op.points.len() >= 2 {
            let p0 = op.points[0];
            let p1 = *op.points.last().unwrap();
            let x = (p0[0].min(p1[0]) * s) as i32;
            let y = (p0[1].min(p1[1]) * s) as i32;
            let w = ((p1[0] - p0[0]).abs() * s) as i32;
            let h = ((p1[1] - p0[1]).abs() * s) as i32;
            fill_rect(&mut img, x, y, w, h, col);
            stroke_rect(&mut img, x, y, w, h, 2, [rgb[0], rgb[1], rgb[2], 255]);
        } else {
            let r = (op.size * (s / 512.0) * 0.5).max(3.0);
            for win in op.points.windows(2) {
                draw_tapered_segment(&mut img, win[0][0] * s, win[0][1] * s, r, win[1][0] * s, win[1][1] * s, r, col);
            }
        }
    }
    img
}

pub fn rasterize_palette_card(swatches: &[ColorSwatch], size: u32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(size, size, Rgba([15, 20, 32, 255]));
    let total: f32 = swatches.iter().map(|s| s.ratio.max(1) as f32).sum::<f32>().max(1.0);
    let pad = 24;
    let bar_w = size as i32 - pad * 2;
    let mut cur_x = pad;
    for s in swatches {
        let w = ((s.ratio.max(1) as f32 / total) * bar_w as f32).round() as i32;
        fill_rect(&mut img, cur_x, 80, w.max(1), size as i32 - 160, [s.rgb[0], s.rgb[1], s.rgb[2], 255]);
        cur_x += w;
    }
    img
}

fn fit_image_in_square(src: &RgbaImage, size: u32) -> RgbaImage {
    let mut out = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 {
        return out;
    }
    let scale = (size as f32 / w as f32).min(size as f32 / h as f32);
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    let resized = image::imageops::resize(src, nw, nh, FilterType::Lanczos3);
    image::imageops::overlay(&mut out, &resized, ((size - nw) / 2) as i64, ((size - nh) / 2) as i64);
    out
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x0E, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x01, 0x0E],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        _ => [0x00; 7],
    }
}

fn draw_pixel_label(img: &mut RgbaImage, start_x: i32, start_y: i32, text: &str, scale: i32, color: [u8; 4]) {
    let mut cx = start_x;
    for ch in text.chars() {
        let rows = glyph_5x7(ch);
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits & (1 << (4 - rx))) != 0 {
                    fill_rect(
                        img,
                        cx + rx * scale,
                        start_y + (ry as i32) * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
        cx += 6 * scale;
    }
}

pub fn compose_guide_board(
    project: &ProjectData,
    base_img: Option<&RgbaImage>,
    ref_images: &HashMap<String, RgbaImage>,
) -> (RgbaImage, usize) {
    let tile = 440u32;
    let mut panels: Vec<(&'static str, String, [u8; 3], RgbaImage)> = Vec::new();
    let inc = &project.included;

    if let Some(base) = base_img {
        panels.push(("BASE", "[BASE]".into(), [79, 134, 247], fit_image_in_square(base, tile)));
    }
    if inc.region_edit && !project.region_ops.is_empty() {
        panels.push(("REGION", "[REGION EDIT]".into(), [239, 68, 68], rasterize_region_markup(base_img, project, tile)));
        for slot in &project.region_slots {
            if let Some(fname) = &slot.ref_image_file {
                if let Some(rimg) = ref_images.get(fname) {
                    panels.push((
                        "REF",
                        format!("[REF PIN: {}]", slot.color.name_en()),
                        slot.color.rgb(),
                        fit_image_in_square(rimg, tile),
                    ));
                }
            }
        }
    } else if inc.pose {
        panels.push(("POSE", "[2.5D POSE]".into(), [56, 189, 248], rasterize_pose_guide(&project.active_pose, tile)));
    }
    if inc.expression && !project.expression_strokes.is_empty() {
        panels.push(("EXPR", "[EXPRESSION]".into(), [244, 114, 182], rasterize_expression_sketch(project, tile)));
    }
    if inc.camera {
        panels.push(("CAM", "[CAMERA]".into(), [250, 204, 21], rasterize_camera_guide(&project.camera, tile)));
    }
    if inc.lighting {
        panels.push(("LIGHT", "[LIGHTING]".into(), [251, 146, 60], rasterize_light_sphere(&project.lighting, tile)));
    }
    if inc.composition && (!project.scene_blocks.is_empty() || !project.flow_arrows.is_empty()) {
        panels.push((
            "LAYOUT",
            "[LAYOUT & FLOW]".into(),
            [167, 139, 250],
            rasterize_composition_guide(&project.scene_blocks, &project.flow_arrows, tile),
        ));
    }
    if inc.color_style {
        panels.push(("PALETTE", "[COLOR PALETTE]".into(), [52, 211, 153], rasterize_palette_card(&project.swatches, tile)));
    }
    if panels.is_empty() {
        panels.push(("POSE", "[2.5D POSE]".into(), [56, 189, 248], rasterize_pose_guide(&project.active_pose, tile)));
    }

    let count = panels.len();
    let cols = if count == 1 { 1 } else if count <= 4 { 2 } else { 3 } as u32;
    let rows = (count as u32 + cols - 1) / cols;
    let pad = 16u32;
    let header_h = 34u32;

    let bw = cols * tile + (cols + 1) * pad;
    let bh = rows * (tile + header_h) + (rows + 1) * pad;
    let mut board = RgbaImage::from_pixel(bw, bh, Rgba([10, 14, 22, 255]));

    for (idx, (_kind, label, accent, panel)) in panels.into_iter().enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let x = pad + col * (tile + pad);
        let y = pad + row * (tile + header_h + pad);
        // Header bar with accent left pill and crisp built-in uppercase label
        fill_rect(&mut board, x as i32, y as i32, tile as i32, header_h as i32, [21, 28, 44, 255]);
        fill_rect(&mut board, x as i32, y as i32, 8, header_h as i32, [accent[0], accent[1], accent[2], 255]);
        draw_pixel_label(&mut board, x as i32 + 18, y as i32 + 10, &label, 2, [238, 244, 255, 255]);
        image::imageops::overlay(&mut board, &panel, x as i64, (y + header_h) as i64);
        stroke_rect(&mut board, x as i32, y as i32, tile as i32, (tile + header_h) as i32, 2, [45, 58, 86, 255]);
    }

    (board, count)
}
