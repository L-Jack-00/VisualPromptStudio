//! Native high-speed RGBA cutout engine, pivot alignment, mask lock, and sprite sheet packer.

use crate::model::{ChromaKey, CutoutSettings};
use image::{imageops::FilterType, Rgba, RgbaImage};
use serde_json::json;
use std::collections::VecDeque;

fn color_dist(a: [u8; 3], b: [u8; 3]) -> f32 {
    let dr = a[0] as f32 - b[0] as f32;
    let dg = a[1] as f32 - b[1] as f32;
    let db = a[2] as f32 - b[2] as f32;
    (dr * dr + dg * dg + db * db).sqrt()
}

pub fn sample_corner_median(img: &RgbaImage) -> [u8; 3] {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return [0, 255, 0];
    }
    let corners = [
        img.get_pixel(0, 0).0,
        img.get_pixel(w - 1, 0).0,
        img.get_pixel(0, h - 1).0,
        img.get_pixel(w - 1, h - 1).0,
    ];
    let mut rs = [corners[0][0], corners[1][0], corners[2][0], corners[3][0]];
    let mut gs = [corners[0][1], corners[1][1], corners[2][1], corners[3][1]];
    let mut bs = [corners[0][2], corners[1][2], corners[2][2], corners[3][2]];
    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();
    [rs[1], gs[1], bs[1]]
}

pub fn resolve_target_rgb(img: &RgbaImage, settings: &CutoutSettings) -> [u8; 3] {
    let corner = sample_corner_median(img);
    let preset = match settings.chroma_key {
        ChromaKey::Auto => return corner,
        ChromaKey::Custom => return settings.custom_rgb,
        ChromaKey::Green => [0, 255, 0],
        ChromaKey::Magenta => [255, 0, 255],
        ChromaKey::Blue => [0, 102, 255],
        ChromaKey::White => [255, 255, 255],
    };
    if color_dist(corner, preset) <= settings.tolerance.max(45) as f32 {
        corner
    } else {
        preset
    }
}

/// Apply real-time chroma-key cutout with optional manual touch-up mask:
///   0  -> automatic cutout
///   1  -> restore original opaque pixel
///  -1  -> force erase to transparent
pub fn apply_cutout(
    src: &RgbaImage,
    settings: &CutoutSettings,
    manual_mask: Option<&[i8]>,
) -> RgbaImage {
    let (w, h) = src.dimensions();
    let total = (w as usize) * (h as usize);
    let mut out = src.clone();

    if !settings.enabled {
        if let Some(mask) = manual_mask {
            apply_manual_mask(src, &mut out, mask);
        }
        return out;
    }

    let target = resolve_target_rgb(src, settings);
    let tol = settings.tolerance.clamp(5, 160) as f32;
    let soft_band = settings.edge_softness.clamp(0, 40) as f32;

    let src_raw = src.as_raw();
    let mut visited = vec![0u8; total];
    let mut removed = vec![0u8; total];
    let mut queue: VecDeque<usize> = VecDeque::with_capacity(w as usize * 4);

    let try_seed = |x: u32, y: u32, visited: &mut [u8], queue: &mut VecDeque<usize>| {
        let p = (y * w + x) as usize;
        if visited[p] != 0 {
            return;
        }
        let o = p * 4;
        let a = src_raw[o + 3];
        if a < 16 || color_dist([src_raw[o], src_raw[o + 1], src_raw[o + 2]], target) <= tol {
            visited[p] = 1;
            queue.push_back(p);
        }
    };

    for x in 0..w {
        try_seed(x, 0, &mut visited, &mut queue);
        try_seed(x, h - 1, &mut visited, &mut queue);
    }
    for y in 0..h {
        try_seed(0, y, &mut visited, &mut queue);
        try_seed(w - 1, y, &mut visited, &mut queue);
    }

    let wu = w as usize;
    let hu = h as usize;
    while let Some(p) = queue.pop_front() {
        removed[p] = 1;
        let x = p % wu;
        let y = p / wu;

        let mut push_neighbor = |np: usize| {
            if visited[np] != 0 {
                return;
            }
            let o = np * 4;
            let a = src_raw[o + 3];
            if a < 16 || color_dist([src_raw[o], src_raw[o + 1], src_raw[o + 2]], target) <= tol {
                visited[np] = 1;
                queue.push_back(np);
            }
        };

        if x + 1 < wu {
            push_neighbor(p + 1);
        }
        if x > 0 {
            push_neighbor(p - 1);
        }
        if y + 1 < hu {
            push_neighbor(p + wu);
        }
        if y > 0 {
            push_neighbor(p - wu);
        }
    }

    if settings.remove_enclosed_pockets {
        let pocket_tol = (tol * 0.85).max(10.0);
        for p in 0..total {
            if removed[p] != 0 {
                continue;
            }
            let o = p * 4;
            if src_raw[o + 3] >= 16
                && color_dist([src_raw[o], src_raw[o + 1], src_raw[o + 2]], target) <= pocket_tol
            {
                removed[p] = 1;
            }
        }
    }

    let shrink = settings.edge_shrink.clamp(-2, 4);
    if shrink > 0 {
        for _ in 0..shrink {
            let mut next = removed.clone();
            for y in 1..hu.saturating_sub(1) {
                let row = y * wu;
                for x in 1..wu.saturating_sub(1) {
                    let p = row + x;
                    if removed[p] == 0
                        && (removed[p - 1] != 0
                            || removed[p + 1] != 0
                            || removed[p - wu] != 0
                            || removed[p + wu] != 0)
                    {
                        next[p] = 1;
                    }
                }
            }
            removed = next;
        }
    } else if shrink < 0 {
        for _ in 0..(-shrink) {
            let mut next = removed.clone();
            for y in 1..hu.saturating_sub(1) {
                let row = y * wu;
                for x in 1..wu.saturating_sub(1) {
                    let p = row + x;
                    if removed[p] != 0
                        && (removed[p - 1] == 0
                            || removed[p + 1] == 0
                            || removed[p - wu] == 0
                            || removed[p + wu] == 0)
                    {
                        next[p] = 0;
                    }
                }
            }
            removed = next;
        }
    }

    let out_raw = out.as_mut();
    for p in 0..total {
        if removed[p] != 0 {
            let o = p * 4;
            out_raw[o] = 0;
            out_raw[o + 1] = 0;
            out_raw[o + 2] = 0;
            out_raw[o + 3] = 0;
        }
    }

    let despill = settings.despill.clamp(0.0, 1.0);
    if soft_band > 0.0 || despill > 0.0 {
        let soft_limit = tol + (soft_band * 1.85).max(10.0);
        let is_green = target[1] as i32 > (target[0].max(target[2]) as i32 + 35);
        let is_magenta = target[0].min(target[2]) as i32 > (target[1] as i32 + 35);
        let is_blue = target[2] as i32 > (target[0].max(target[1]) as i32 + 35);

        for y in 1..hu.saturating_sub(1) {
            let row = y * wu;
            for x in 1..wu.saturating_sub(1) {
                let p = row + x;
                if removed[p] != 0 {
                    continue;
                }
                let near_bg = removed[p - 1] != 0
                    || removed[p + 1] != 0
                    || removed[p - wu] != 0
                    || removed[p + wu] != 0
                    || removed[p - wu - 1] != 0
                    || removed[p - wu + 1] != 0
                    || removed[p + wu - 1] != 0
                    || removed[p + wu + 1] != 0;
                if !near_bg {
                    continue;
                }

                let o = p * 4;
                let mut r = out_raw[o];
                let mut g = out_raw[o + 1];
                let mut b = out_raw[o + 2];
                let mut a = out_raw[o + 3];
                let dist = color_dist([r, g, b], target);

                if dist < soft_limit {
                    if soft_band > 0.0 {
                        let ratio = ((dist - tol * 0.55) / (soft_limit - tol * 0.55).max(1.0)).clamp(0.0, 1.0);
                        a = (a as f32 * ratio).round() as u8;
                    }
                    if despill > 0.0 {
                        if is_green {
                            let cg = g.min(r.max(b));
                            g = (g as f32 * (1.0 - despill) + cg as f32 * despill).round() as u8;
                        } else if is_magenta {
                            let cr = r.min(g.max(b));
                            let cb = b.min(g.max(r));
                            r = (r as f32 * (1.0 - despill) + cr as f32 * despill).round() as u8;
                            b = (b as f32 * (1.0 - despill) + cb as f32 * despill).round() as u8;
                        } else if is_blue {
                            let cb = b.min(r.max(g));
                            b = (b as f32 * (1.0 - despill) + cb as f32 * despill).round() as u8;
                        }
                    }
                    out_raw[o] = r;
                    out_raw[o + 1] = g;
                    out_raw[o + 2] = b;
                    out_raw[o + 3] = a;
                }
            }
        }
    }

    if let Some(mask) = manual_mask {
        apply_manual_mask(src, &mut out, mask);
    }

    out
}

fn apply_manual_mask(src: &RgbaImage, out: &mut RgbaImage, mask: &[i8]) {
    let s = src.as_raw();
    let d = out.as_mut();
    let count = mask.len().min(s.len() / 4);
    for p in 0..count {
        match mask[p] {
            1 => {
                let o = p * 4;
                d[o..o + 4].copy_from_slice(&s[o..o + 4]);
            }
            -1 => {
                let o = p * 4;
                d[o..o + 4].copy_from_slice(&[0, 0, 0, 0]);
            }
            _ => {}
        }
    }
}

pub fn paint_mask_circle(mask: &mut [i8], w: u32, h: u32, cx: f32, cy: f32, radius: f32, val: i8) {
    let r2 = radius * radius;
    let min_x = (cx - radius).floor().max(0.0) as u32;
    let max_x = (cx + radius).ceil().min((w - 1) as f32) as u32;
    let min_y = (cy - radius).floor().max(0.0) as u32;
    let max_y = (cy + radius).ceil().min((h - 1) as f32) as u32;
    for y in min_y..=max_y {
        let dy = y as f32 - cy;
        for x in min_x..=max_x {
            let dx = x as f32 - cx;
            if dx * dx + dy * dy <= r2 {
                let idx = (y * w + x) as usize;
                if idx < mask.len() {
                    mask[idx] = val;
                }
            }
        }
    }
}

pub fn align_to_foot_pivot(img: &RgbaImage, cell_w: u32, cell_h: u32, margin_ratio: f32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;

    for y in 0..h {
        for x in 0..w {
            if img.get_pixel(x, y).0[3] > 12 {
                found = true;
                if x < min_x { min_x = x; }
                if x > max_x { max_x = x; }
                if y < min_y { min_y = y; }
                if y > max_y { max_y = y; }
            }
        }
    }

    let mut canvas = RgbaImage::from_pixel(cell_w, cell_h, Rgba([0, 0, 0, 0]));
    if !found {
        return canvas;
    }

    let bw = max_x - min_x + 1;
    let bh = max_y - min_y + 1;
    let cropped = image::imageops::crop_imm(img, min_x, min_y, bw, bh).to_image();

    let usable_w = (cell_w as f32 * (1.0 - margin_ratio * 2.0)).max(1.0);
    let usable_h = (cell_h as f32 * (1.0 - margin_ratio * 2.0)).max(1.0);
    let scale = (usable_w / bw as f32).min(usable_h / bh as f32);
    let tw = ((bw as f32 * scale).round() as u32).max(1);
    let th = ((bh as f32 * scale).round() as u32).max(1);

    let resized = image::imageops::resize(&cropped, tw, th, FilterType::Lanczos3);
    let dx = (cell_w.saturating_sub(tw)) / 2;
    let dy = ((cell_h as f32 * (1.0 - margin_ratio)).round() as u32)
        .saturating_sub(th)
        .min(cell_h.saturating_sub(th));

    image::imageops::overlay(&mut canvas, &resized, dx as i64, dy as i64);
    canvas
}

pub fn pack_spritesheet(
    frames: &[(String, String, RgbaImage)],
    cell_w: u32,
    cell_h: u32,
    columns: u32,
) -> Result<(RgbaImage, String), String> {
    if frames.is_empty() {
        return Err("내보낼 프레임이 없어요.".into());
    }
    let cols = columns.max(1).min(frames.len() as u32);
    let rows = (frames.len() as u32 + cols - 1) / cols;
    let mut sheet = RgbaImage::from_pixel(cols * cell_w, rows * cell_h, Rgba([0, 0, 0, 0]));

    let mut entries = Vec::with_capacity(frames.len());
    for (idx, (id, label, img)) in frames.iter().enumerate() {
        let aligned = align_to_foot_pivot(img, cell_w, cell_h, 0.06);
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let x = col * cell_w;
        let y = row * cell_h;
        image::imageops::overlay(&mut sheet, &aligned, x as i64, y as i64);
        entries.push(json!({
            "id": id,
            "label": label,
            "index": idx,
            "x": x,
            "y": y,
            "w": cell_w,
            "h": cell_h,
            "pivot": { "x": 0.5, "y": 0.94 }
        }));
    }

    let meta = json!({
        "meta": {
            "app": "Visual Prompt Studio",
            "version": "1.0.0",
            "size": { "w": sheet.width(), "h": sheet.height() },
            "cell": { "w": cell_w, "h": cell_h },
            "columns": cols,
            "rows": rows,
            "frame_count": frames.len()
        },
        "frames": entries
    });

    Ok((sheet, serde_json::to_string_pretty(&meta).unwrap_or_default()))
}
