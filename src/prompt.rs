//! Structured prompt compiler translating visual studio modules into text directives.

use crate::model::{
    rgb_to_hex, CameraState, ChromaKey, ColorSwatch, FlowArrow, FlowArrowKind, LensType,
    LightingState, ProjectData, SceneBlock, ShotType, SkeletonPose, StylePadState,
};

pub fn describe_pose_depth(pose: &SkeletonPose) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let (Some(ls), Some(rs)) = (pose.joints.get("left_shoulder"), pose.joints.get("right_shoulder")) {
        let diff = rs.z - ls.z;
        if diff >= 0.22 {
            parts.push("torso turned 3/4 with right side closer to camera".into());
        } else if diff <= -0.22 {
            parts.push("torso turned 3/4 with left side closer to camera".into());
        }
    }

    let keys = [
        ("right_wrist", "right hand"),
        ("right_elbow", "right elbow"),
        ("left_wrist", "left hand"),
        ("left_elbow", "left elbow"),
        ("right_knee", "right knee"),
        ("right_ankle", "right foot"),
        ("left_knee", "left knee"),
        ("left_ankle", "left foot"),
        ("head", "head"),
    ];

    let mut front = Vec::new();
    let mut back = Vec::new();
    for (jid, label) in keys {
        if let Some(j) = pose.joints.get(jid) {
            if j.z >= 0.50 {
                front.push(format!("{label} strongly forward toward camera (z=+{:.2}, pronounced foreshortening)", j.z));
            } else if j.z >= 0.25 {
                front.push(format!("{label} in foreground (z=+{:.2})", j.z));
            } else if j.z <= -0.50 {
                back.push(format!("{label} far back behind body (z={:.2})", j.z));
            } else if j.z <= -0.25 {
                back.push(format!("{label} behind torso plane (z={:.2})", j.z));
            }
        }
    }

    if !front.is_empty() {
        parts.push(format!("Foreground: {}", front.join("; ")));
    }
    if !back.is_empty() {
        parts.push(format!("Background: {}", back.join("; ")));
    }

    if parts.is_empty() {
        "Balanced neutral depth plane.".into()
    } else {
        format!("{}.", parts.join(". "))
    }
}

pub fn describe_camera(cam: &CameraState) -> String {
    let shot = match cam.shot {
        ShotType::Closeup => "tight face close-up shot",
        ShotType::Bust => "bust-up / head-and-shoulders shot",
        ShotType::Waist => "waist-up medium shot",
        ShotType::Full => "full-body shot from head to toe",
        ShotType::Wide => "wide establishing shot",
    };
    let lens = match cam.lens {
        LensType::Wide => "24mm wide-angle dynamic perspective",
        LensType::Standard => "50mm natural standard lens",
        LensType::Telephoto => "85mm telephoto compressed perspective",
    };

    let yaw_abs = cam.yaw.abs();
    let yaw_desc = if yaw_abs >= 155.0 {
        "rear back view".into()
    } else if yaw_abs >= 115.0 {
        if cam.yaw > 0.0 {
            "over-the-right-shoulder back 3/4 view".into()
        } else {
            "over-the-left-shoulder back 3/4 view".into()
        }
    } else if yaw_abs >= 70.0 {
        if cam.yaw > 0.0 {
            "right profile view".into()
        } else {
            "left profile view".into()
        }
    } else if yaw_abs >= 18.0 {
        let dir = if cam.yaw > 0.0 { "right" } else { "left" };
        format!("3/4 view rotated {} deg {dir}", yaw_abs.round() as i32)
    } else {
        "front-facing view".into()
    };

    let pitch_desc = if cam.pitch >= 28.0 {
        format!("steep high-angle camera (+{} deg looking down)", cam.pitch.round() as i32)
    } else if cam.pitch >= 10.0 {
        format!("slight high-angle camera (+{} deg)", cam.pitch.round() as i32)
    } else if cam.pitch <= -22.0 {
        format!("dramatic low-angle hero camera ({} deg looking up)", cam.pitch.round() as i32)
    } else if cam.pitch <= -8.0 {
        format!("slight low-angle camera ({} deg)", cam.pitch.round() as i32)
    } else {
        "eye-level camera".into()
    };

    let roll_desc = if cam.roll.abs() >= 4.0 {
        format!(", Dutch tilt {} deg", cam.roll.round() as i32)
    } else {
        String::new()
    };

    format!("{shot}, {yaw_desc}, {pitch_desc}{roll_desc}, {lens}.")
}

pub fn describe_lighting(lighting: &LightingState) -> String {
    let active: Vec<String> = lighting
        .lights
        .iter()
        .filter(|l| l.enabled && l.intensity > 0.05)
        .map(|l| {
            let horiz = if l.x < -0.25 { "left" } else if l.x > 0.25 { "right" } else { "center" };
            let vert = if l.y < -0.25 { "above" } else if l.y > 0.25 { "below" } else { "eye-level" };
            let depth = if l.z < -0.25 {
                "from behind (back/rim light)"
            } else if l.z > 0.25 {
                "from front"
            } else {
                "from side"
            };
            let strength = if l.intensity >= 1.15 { "strong" } else if l.intensity >= 0.65 { "moderate" } else { "subtle" };
            format!("{}: {strength} {} light from {horiz}-{vert} {depth}", l.name, rgb_to_hex(l.rgb))
        })
        .collect();

    if active.is_empty() {
        return "Soft flat ambient lighting.".into();
    }

    let shadow = if lighting.shadow_softness < 0.3 {
        "crisp hard-edged cel shadows"
    } else if lighting.shadow_softness > 0.7 {
        "soft diffused gradual shadows"
    } else {
        "balanced medium-soft shadows"
    };

    format!(
        "{}. Ambient tint {} with {shadow}.",
        active.join("; "),
        rgb_to_hex(lighting.ambient_rgb)
    )
}

pub fn describe_composition(blocks: &[SceneBlock], arrows: &[FlowArrow]) -> String {
    let mut parts = Vec::new();
    if !blocks.is_empty() {
        let mut sorted = blocks.to_vec();
        sorted.sort_by(|a, b| b.z.partial_cmp(&a.z).unwrap_or(std::cmp::Ordering::Equal));
        let items: Vec<String> = sorted
            .iter()
            .map(|b| {
                let cx = b.x + b.w * 0.5;
                let cy = b.y + b.h * 0.5;
                let h = if cx < 0.35 { "left" } else if cx > 0.65 { "right" } else { "center" };
                let v = if cy < 0.35 { "upper" } else if cy > 0.65 { "lower" } else { "middle" };
                let d = if b.z >= 0.35 {
                    "foreground (closest, overlapping)"
                } else if b.z <= -0.35 {
                    "distant background"
                } else {
                    "midground"
                };
                format!("\"{}\" at {v}-{h} in {d}", b.label)
            })
            .collect();
        parts.push(format!("Scene blocks: {}.", items.join("; ")));
    }

    if !arrows.is_empty() {
        let arrow_items: Vec<String> = arrows
            .iter()
            .filter(|a| a.points.len() >= 2)
            .map(|a| {
                let first = a.points[0];
                let last = *a.points.last().unwrap();
                let dx = last[0] - first[0];
                let dy = last[1] - first[1];
                let mut dirs = Vec::new();
                if dx > 0.08 {
                    dirs.push("right");
                } else if dx < -0.08 {
                    dirs.push("left");
                }
                if dy < -0.08 {
                    dirs.push("upward");
                } else if dy > 0.08 {
                    dirs.push("downward");
                }
                let dir_str = if dirs.is_empty() { "forward".into() } else { dirs.join("-") };
                let kind = match a.kind {
                    FlowArrowKind::Wind => "BLUE wind/hair/cloth flow",
                    FlowArrowKind::Motion => "RED action swing trajectory",
                    FlowArrowKind::Gaze => "YELLOW gaze/focus line",
                };
                format!("{kind} moving {dir_str}")
            })
            .collect();
        if !arrow_items.is_empty() {
            parts.push(format!(
                "Directional flow arrows (follow without drawing arrows): {}.",
                arrow_items.join("; ")
            ));
        }
    }

    parts.join(" ")
}

pub fn describe_style_and_color(swatches: &[ColorSwatch], style: &StylePadState) -> String {
    let total: f32 = swatches.iter().map(|s| s.ratio.max(1) as f32).sum::<f32>().max(1.0);
    let palette_str: Vec<String> = swatches
        .iter()
        .map(|s| {
            let pct = ((s.ratio.max(1) as f32 / total) * 100.0).round() as i32;
            format!("{} {} ({pct}%)", s.role, rgb_to_hex(s.rgb))
        })
        .collect();

    let realism = if style.realism < 0.25 {
        "2D Japanese anime style"
    } else if style.realism < 0.60 {
        "semi-realistic anime illustration"
    } else if style.realism < 0.82 {
        "stylized 3D/semi-realistic concept art"
    } else {
        "photorealistic cinematic style"
    };
    let shading = if style.painterly < 0.28 {
        "clean crisp cel-shading"
    } else if style.painterly < 0.68 {
        "soft blended digital painting"
    } else {
        "expressive watercolor painterly brushwork"
    };
    let lines = if style.line_weight < 0.15 {
        "lineless edges"
    } else if style.line_weight < 0.65 {
        "refined clean lineart"
    } else {
        "bold graphic ink outlines"
    };
    let finish = if style.gloss > 0.68 {
        "glossy highlights"
    } else if style.gloss < 0.25 {
        "soft matte finish"
    } else {
        "balanced natural highlights"
    };

    format!("Style: {realism}, {shading}, {lines}, {finish}. Palette: {}.", palette_str.join(", "))
}

pub fn compose_prompt(project: &ProjectData) -> String {
    let inc = &project.included;
    let mut sections: Vec<String> = Vec::new();

    if project.base_image_file.is_some() {
        sections.push(
            "BASE SUBJECT: Keep the exact character/subject identity, proportions, face design, and outfit details from the [Base] panel of the attached Guide Board.".into(),
        );
    }

    if inc.region_edit && !project.region_ops.is_empty() {
        let mut lines = Vec::new();
        for slot in &project.region_slots {
            if slot.instruction.trim().is_empty() && slot.ref_image_file.is_none() {
                continue;
            }
            let ref_note = if slot.ref_image_file.is_some() {
                format!(" [Apply visual details from Ref Pin ({})]", slot.color.name_en())
            } else {
                String::new()
            };
            let body = if slot.instruction.trim().is_empty() {
                "apply attached reference naturally into this region"
            } else {
                slot.instruction.trim()
            };
            lines.push(format!("- {} region: {body}{ref_note}", slot.color.name_en()));
        }
        sections.push(format!(
            "REGION EDIT: Modify ONLY the translucent colored markup regions in the [Region Edit] panel. Keep outside pixels identical to [Base] and remove all markup colors from the output.\n{}",
            lines.join("\n")
        ));
    } else if inc.pose {
        sections.push(format!(
            "2.5D POSE: Match the exact pose in the [2.5D Pose] panel. Thicker joints/limbs painted on top are CLOSER to camera (foreshortened); thinner darker limbs behind are FURTHER away. Do NOT draw skeleton lines.\nDEPTH CUES: {}",
            describe_pose_depth(&project.active_pose)
        ));
    }

    if inc.expression && (!project.expression_strokes.is_empty() || !project.expression_tags.is_empty()) {
        let mut expr = Vec::new();
        if !inc.pose && !inc.region_edit {
            expr.push("Keep body pose, hair silhouette, outfit, and framing identical to [Base]; change ONLY facial expression.".into());
        }
        if !project.expression_strokes.is_empty() {
            expr.push("Follow the rough facial sketch in the [Expression] panel cleanly in the subject's art style.".into());
        }
        if !project.expression_tags.is_empty() {
            expr.push(format!("Mood tags: {}.", project.expression_tags.join(", ")));
        }
        sections.push(format!("EXPRESSION: {}", expr.join(" ")));
    }

    if inc.camera {
        sections.push(format!("CAMERA: {}", describe_camera(&project.camera)));
    }

    if inc.lighting {
        sections.push(format!(
            "LIGHTING: Match the light direction and color mood shown on the [Lighting] sphere. {}",
            describe_lighting(&project.lighting)
        ));
    }

    if inc.composition && (!project.scene_blocks.is_empty() || !project.flow_arrows.is_empty()) {
        sections.push(format!(
            "LAYOUT & FLOW: Follow the [Layout & Flow] panel without rendering guide boxes or arrows. {}",
            describe_composition(&project.scene_blocks, &project.flow_arrows)
        ));
    }

    if inc.color_style {
        sections.push(format!(
            "STYLE & COLOR: {}",
            describe_style_and_color(&project.swatches, &project.style_pad)
        ));
    }

    if !project.extra_notes.trim().is_empty() {
        sections.push(format!("NOTES: {}", project.extra_notes.trim()));
    }

    if inc.chroma_backdrop {
        let bg = match project.chroma_key {
            ChromaKey::Green | ChromaKey::Auto => "flat solid chroma-key bright green (#00FF00)",
            ChromaKey::Magenta => "flat solid chroma-key bright magenta (#FF00FF)",
            ChromaKey::Blue => "flat solid chroma-key bright blue (#0066FF)",
            ChromaKey::White => "flat solid pure white (#FFFFFF)",
            ChromaKey::Custom => "flat solid single-color",
        };
        sections.push(format!(
            "CUTOUT BACKDROP: Render the subject cleanly isolated on a {bg} background with ZERO floor shadows, ZERO gradients, and ZERO guide borders."
        ));
    } else {
        sections.push("OUTPUT: Produce one clean finished image without any Guide Board frames, text labels, or guide lines.".into());
    }

    sections.join("\n\n")
}
