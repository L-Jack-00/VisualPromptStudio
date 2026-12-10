//! Pure-Rust unit & integration test suite covering 2.5D rigging, prompts, cutout engine, and guide board.

use crate::clipboard_io::LocalWorkspace;
use crate::cutout::{align_to_foot_pivot, apply_cutout, pack_spritesheet, paint_mask_circle, sample_corner_median};
use crate::guide_board::compose_guide_board;
use crate::model::{
    builtin_pose_presets, depth_scale, ChromaKey, CutoutSettings, FlowArrow, FlowArrowKind,
    Joint3D, ProjectData,
};
use crate::prompt::{compose_prompt, describe_camera, describe_lighting, describe_pose_depth};
use image::{Rgba, RgbaImage};
use std::collections::HashMap;

#[test]
fn skeleton_mirror_bone_length_lock_and_scale() {
    let mut pose = builtin_pose_presets()[0].clone();
    let orig_rw_x = pose.joints["right_wrist"].x;
    pose.mirror_horizontal();
    assert!((pose.joints["left_wrist"].x - (1.0 - orig_rw_x)).abs() < 0.02);

    // Move right_wrist with bone length lock: distance to right_elbow must stay constant.
    let re = pose.joints["right_elbow"].clone();
    let rw = pose.joints["right_wrist"].clone();
    let orig_len = (rw.x - re.x).hypot(rw.y - re.y);
    pose.move_joint("right_wrist", 0.95, 0.05, true, false);
    let rw_after = &pose.joints["right_wrist"];
    let new_len = (rw_after.x - re.x).hypot(rw_after.y - re.y);
    assert!((new_len - orig_len).abs() < 0.015);
}

#[test]
fn multi_project_workspace_create_switch_and_delete() {
    let tmp = std::env::temp_dir().join(format!("vps_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let mut ws = LocalWorkspace::open_at(tmp.clone());
    assert_eq!(ws.projects.len(), 1);

    let mut p2 = ws.create_project("마법사 소녀");
    p2.extra_notes = "별빛 망토".into();
    ws.save_project(&p2).unwrap();
    assert_eq!(ws.projects.len(), 2);

    let default_id = ws.projects[0].id.clone();
    let second_id = ws.projects[1].id.clone();
    let p1 = ws.switch_project(&default_id);
    assert!(p1.extra_notes.is_empty());

    let p2_reloaded = ws.switch_project(&second_id);
    assert_eq!(p2_reloaded.extra_notes, "별빛 망토");

    let fallback = ws.delete_active_project();
    assert!(fallback.is_some());
    assert_eq!(ws.projects.len(), 1);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn skeleton_25d_depth_scale_and_painters_order() {
    assert!(depth_scale(0.9) > 1.4);
    assert!(depth_scale(-0.9) < 0.7);
    assert_eq!(depth_scale(0.0), 1.0);

    let clamped = Joint3D { x: 1.5, y: -0.2, z: 2.0 }.clamped();
    assert_eq!((clamped.x, clamped.y, clamped.z), (1.0, 0.0, 1.0));

    let attack = builtin_pose_presets()
        .into_iter()
        .find(|p| p.id == "attack_thrust")
        .unwrap();
    let bones = attack.sorted_bones();
    let left_forearm = bones.iter().position(|(b, _)| b.from == "left_elbow" && b.to == "left_wrist").unwrap();
    let right_forearm = bones.iter().position(|(b, _)| b.from == "right_elbow" && b.to == "right_wrist").unwrap();
    assert!(left_forearm < right_forearm);

    let cues = describe_pose_depth(&attack);
    assert!(cues.contains("right hand"));
    assert!(cues.contains("foreshortening"));
}

#[test]
fn cutout_handles_occluded_corner_pockets_shrink_and_brush() {
    let mut img = RgbaImage::from_pixel(32, 32, Rgba([0, 255, 0, 255]));
    // Occlude bottom-right corner to verify median corner sampling resilience.
    img.put_pixel(31, 31, Rgba([80, 110, 220, 255]));
    assert_eq!(sample_corner_median(&img), [0, 255, 0]);

    // Draw hollow character ring with an enclosed green pocket in center.
    for y in 6..26 {
        for x in 6..26 {
            img.put_pixel(x, y, Rgba([90, 120, 225, 255]));
        }
    }
    for y in 12..20 {
        for x in 12..20 {
            img.put_pixel(x, y, Rgba([0, 255, 0, 255]));
        }
    }

    let keep_pocket = CutoutSettings {
        chroma_key: ChromaKey::Green,
        tolerance: 50,
        remove_enclosed_pockets: false,
        ..Default::default()
    };
    let out_keep = apply_cutout(&img, &keep_pocket, None);
    assert_eq!(out_keep.get_pixel(0, 0).0[3], 0);
    assert_eq!(out_keep.get_pixel(16, 16).0[3], 255);

    let drop_pocket = CutoutSettings {
        remove_enclosed_pockets: true,
        edge_shrink: 1,
        edge_softness: 0,
        ..keep_pocket
    };
    let out_drop = apply_cutout(&img, &drop_pocket, None);
    assert_eq!(out_drop.get_pixel(16, 16).0[3], 0);
    assert_eq!(out_drop.get_pixel(6, 6).0[3], 0); // eroded by shrink=1
    assert_eq!(out_drop.get_pixel(8, 8).0[3], 255);

    // Manual brush: restore (6, 6) and erase (9, 9)
    let mut mask = vec![0i8; 32 * 32];
    paint_mask_circle(&mut mask, 32, 32, 6.0, 6.0, 1.0, 1);
    paint_mask_circle(&mut mask, 32, 32, 9.0, 9.0, 1.0, -1);
    let out_brush = apply_cutout(&img, &drop_pocket, Some(&mask));
    assert_eq!(out_brush.get_pixel(6, 6).0[3], 255);
    assert_eq!(out_brush.get_pixel(9, 9).0[3], 0);
}

#[test]
fn prompt_and_guide_board_compose_all_modules() {
    let mut proj = ProjectData::default();
    proj.included.pose = true;
    proj.included.camera = true;
    proj.included.lighting = true;
    proj.included.composition = true;
    proj.included.color_style = true;
    proj.included.chroma_backdrop = true;
    proj.flow_arrows.push(FlowArrow {
        kind: FlowArrowKind::Wind,
        points: vec![[0.2, 0.5], [0.8, 0.3]],
    });

    let prompt = compose_prompt(&proj);
    assert!(prompt.contains("2.5D POSE"));
    assert!(prompt.contains("CAMERA:"));
    assert!(prompt.contains("LIGHTING:"));
    assert!(prompt.contains("LAYOUT & FLOW:"));
    assert!(prompt.contains("STYLE & COLOR:"));
    assert!(prompt.contains("#00FF00"));

    assert!(describe_camera(&proj.camera).contains("full-body"));
    assert!(describe_lighting(&proj.lighting).contains("light"));

    let (board, count) = compose_guide_board(&proj, None, &HashMap::new());
    assert!(count >= 5);
    assert!(board.width() >= 900);
    assert!(board.height() >= 900);
}

#[test]
fn spritesheet_packing_and_pivot_alignment() {
    let mut img = RgbaImage::from_pixel(128, 128, Rgba([0, 0, 0, 0]));
    for y in 20..100 {
        for x in 40..88 {
            img.put_pixel(x, y, Rgba([90, 130, 230, 255]));
        }
    }
    let aligned = align_to_foot_pivot(&img, 256, 256, 0.06);
    assert_eq!(aligned.dimensions(), (256, 256));

    let frames = vec![
        ("f1".into(), "A".into(), img.clone()),
        ("f2".into(), "B".into(), img.clone()),
        ("f3".into(), "C".into(), img),
    ];
    let (sheet, meta_json) = pack_spritesheet(&frames, 128, 128, 2).unwrap();
    assert_eq!(sheet.dimensions(), (256, 256));
    assert!(meta_json.contains("\"frame_count\": 3"));
}

#[test]
#[ignore]
fn export_demo_board_for_visual_audit() {
    let mut proj = ProjectData::default();
    proj.active_pose = builtin_pose_presets()
        .into_iter()
        .find(|p| p.id == "attack_thrust")
        .unwrap();
    proj.included.pose = true;
    proj.included.camera = true;
    proj.included.lighting = true;
    proj.included.composition = true;
    proj.included.color_style = true;
    proj.flow_arrows.push(FlowArrow {
        kind: FlowArrowKind::Wind,
        points: vec![[0.15, 0.45], [0.5, 0.35], [0.85, 0.25]],
    });
    proj.flow_arrows.push(FlowArrow {
        kind: FlowArrowKind::Motion,
        points: vec![[0.2, 0.7], [0.55, 0.55], [0.82, 0.42]],
    });

    let (board, _) = compose_guide_board(&proj, None, &HashMap::new());
    if let Ok(out_path) = std::env::var("DEMO_BOARD_OUT") {
        board.save(&out_path).unwrap();
    }
}

