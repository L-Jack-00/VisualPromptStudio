//! Core data structures, presets, and serialization schema for Visual Prompt Studio.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const JOINT_IDS: [&str; 18] = [
    "head",
    "gaze_target",
    "neck",
    "chest",
    "mid_spine",
    "pelvis",
    "left_shoulder",
    "left_elbow",
    "left_wrist",
    "right_shoulder",
    "right_elbow",
    "right_wrist",
    "left_hip",
    "left_knee",
    "left_ankle",
    "right_hip",
    "right_knee",
    "right_ankle",
];

pub fn joint_label_ko(id: &str) -> &'static str {
    match id {
        "head" => "머리",
        "gaze_target" => "시선",
        "neck" => "목",
        "chest" => "가슴",
        "mid_spine" => "허리",
        "pelvis" => "골반",
        "left_shoulder" => "왼어깨",
        "left_elbow" => "왼팔꿈치",
        "left_wrist" => "왼손목",
        "right_shoulder" => "오른어깨",
        "right_elbow" => "오른팔꿈치",
        "right_wrist" => "오른손목",
        "left_hip" => "왼골반",
        "left_knee" => "왼무릎",
        "left_ankle" => "왼발목",
        "right_hip" => "오른골반",
        "right_knee" => "오른무릎",
        "right_ankle" => "오른발목",
        _ => "관절",
    }
}

pub fn joint_parent(id: &str) -> Option<&'static str> {
    match id {
        "gaze_target" => Some("head"),
        "head" => Some("neck"),
        "neck" => Some("chest"),
        "chest" => Some("mid_spine"),
        "mid_spine" => Some("pelvis"),
        "left_shoulder" => Some("chest"),
        "left_elbow" => Some("left_shoulder"),
        "left_wrist" => Some("left_elbow"),
        "right_shoulder" => Some("chest"),
        "right_elbow" => Some("right_shoulder"),
        "right_wrist" => Some("right_elbow"),
        "left_hip" => Some("pelvis"),
        "left_knee" => Some("left_hip"),
        "left_ankle" => Some("left_knee"),
        "right_hip" => Some("pelvis"),
        "right_knee" => Some("right_hip"),
        "right_ankle" => Some("right_knee"),
        _ => None,
    }
}

pub fn joint_children(id: &str) -> &'static [&'static str] {
    match id {
        "chest" => &[
            "neck",
            "head",
            "gaze_target",
            "left_shoulder",
            "left_elbow",
            "left_wrist",
            "right_shoulder",
            "right_elbow",
            "right_wrist",
        ],
        "neck" => &["head", "gaze_target"],
        "head" => &["gaze_target"],
        "left_shoulder" => &["left_elbow", "left_wrist"],
        "left_elbow" => &["left_wrist"],
        "right_shoulder" => &["right_elbow", "right_wrist"],
        "right_elbow" => &["right_wrist"],
        "left_hip" => &["left_knee", "left_ankle"],
        "left_knee" => &["left_ankle"],
        "right_hip" => &["right_knee", "right_ankle"],
        "right_knee" => &["right_ankle"],
        _ => &[],
    }
}

#[derive(Clone, Copy)]
pub struct BoneDef {
    pub from: &'static str,
    pub to: &'static str,
    pub rgb: [u8; 3],
    pub is_gaze: bool,
}

pub const BONE_DEFS: [BoneDef; 17] = [
    BoneDef { from: "pelvis", to: "mid_spine", rgb: [215, 222, 240], is_gaze: false },
    BoneDef { from: "mid_spine", to: "chest", rgb: [226, 232, 248], is_gaze: false },
    BoneDef { from: "chest", to: "neck", rgb: [236, 242, 255], is_gaze: false },
    BoneDef { from: "neck", to: "head", rgb: [255, 214, 102], is_gaze: false },
    BoneDef { from: "head", to: "gaze_target", rgb: [255, 238, 150], is_gaze: true },
    BoneDef { from: "chest", to: "left_shoulder", rgb: [56, 189, 248], is_gaze: false },
    BoneDef { from: "left_shoulder", to: "left_elbow", rgb: [34, 211, 238], is_gaze: false },
    BoneDef { from: "left_elbow", to: "left_wrist", rgb: [45, 212, 191], is_gaze: false },
    BoneDef { from: "chest", to: "right_shoulder", rgb: [251, 113, 133], is_gaze: false },
    BoneDef { from: "right_shoulder", to: "right_elbow", rgb: [249, 115, 22], is_gaze: false },
    BoneDef { from: "right_elbow", to: "right_wrist", rgb: [250, 204, 21], is_gaze: false },
    BoneDef { from: "pelvis", to: "left_hip", rgb: [99, 102, 241], is_gaze: false },
    BoneDef { from: "left_hip", to: "left_knee", rgb: [129, 140, 248], is_gaze: false },
    BoneDef { from: "left_knee", to: "left_ankle", rgb: [167, 139, 250], is_gaze: false },
    BoneDef { from: "pelvis", to: "right_hip", rgb: [16, 185, 129], is_gaze: false },
    BoneDef { from: "right_hip", to: "right_knee", rgb: [52, 211, 153], is_gaze: false },
    BoneDef { from: "right_knee", to: "right_ankle", rgb: [163, 230, 53], is_gaze: false },
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Joint3D {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Joint3D {
    pub fn clamped(&self) -> Self {
        Self {
            x: self.x.clamp(0.0, 1.0),
            y: self.y.clamp(0.0, 1.0),
            z: (self.z.clamp(-1.0, 1.0) * 100.0).round() / 100.0,
        }
    }
}

pub fn depth_scale(z: f32) -> f32 {
    let cz = z.clamp(-1.0, 1.0);
    if cz >= 0.0 {
        1.0 + 0.55 * cz
    } else {
        1.0 + 0.42 * cz
    }
}

pub fn shade_rgb_by_depth(rgb: [u8; 3], z: f32) -> [u8; 3] {
    let cz = z.clamp(-1.0, 1.0);
    let factor = if cz >= 0.0 { 1.0 + 0.16 * cz } else { 1.0 + 0.48 * cz };
    [
        (rgb[0] as f32 * factor).clamp(24.0, 255.0) as u8,
        (rgb[1] as f32 * factor).clamp(24.0, 255.0) as u8,
        (rgb[2] as f32 * factor).clamp(24.0, 255.0) as u8,
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkeletonPose {
    pub id: String,
    pub name: String,
    pub ground_y: f32,
    pub joints: BTreeMap<String, Joint3D>,
}

impl SkeletonPose {
    pub fn sorted_bones(&self) -> Vec<(BoneDef, f32)> {
        let mut list: Vec<(BoneDef, f32, usize)> = BONE_DEFS
            .iter()
            .enumerate()
            .filter_map(|(idx, &b)| {
                let a = self.joints.get(b.from)?;
                let c = self.joints.get(b.to)?;
                Some((b, (a.z + c.z) * 0.5, idx))
            })
            .collect();
        list.sort_by(|x, y| {
            x.1.partial_cmp(&y.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(x.2.cmp(&y.2))
        });
        list.into_iter().map(|(b, z, _)| (b, z)).collect()
    }

    /// Flip pose horizontally and swap left/right limbs cleanly.
    pub fn mirror_horizontal(&mut self) {
        let mut next = BTreeMap::new();
        for (jid, j) in &self.joints {
            let target_id = if let Some(rest) = jid.strip_prefix("left_") {
                format!("right_{rest}")
            } else if let Some(rest) = jid.strip_prefix("right_") {
                format!("left_{rest}")
            } else {
                jid.clone()
            };
            next.insert(
                target_id,
                Joint3D {
                    x: (1.0 - j.x).clamp(0.0, 1.0),
                    y: j.y,
                    z: j.z,
                }
                .clamped(),
            );
        }
        self.joints = next;
    }

    /// Translate the entire skeleton smoothly by (dx, dy).
    pub fn translate_all(&mut self, dx: f32, dy: f32) {
        for j in self.joints.values_mut() {
            j.x = (j.x + dx).clamp(0.02, 0.98);
            j.y = (j.y + dy).clamp(0.02, 0.98);
        }
    }

    /// Scale skeleton uniformly around pelvis/ground center.
    pub fn scale_uniform(&mut self, factor: f32) {
        let pivot_x = self.joints.get("pelvis").map(|p| p.x).unwrap_or(0.5);
        let pivot_y = self.ground_y;
        for j in self.joints.values_mut() {
            j.x = (pivot_x + (j.x - pivot_x) * factor).clamp(0.02, 0.98);
            j.y = (pivot_y + (j.y - pivot_y) * factor).clamp(0.02, 0.98);
        }
    }

    /// Move a joint toward (target_x, target_y) while optionally keeping its 2D bone length from its parent.
    pub fn move_joint(&mut self, jid: &str, target_x: f32, target_y: f32, keep_bone_length: bool, move_children: bool) {
        let Some(orig) = self.joints.get(jid).cloned() else {
            return;
        };
        let (mut nx, mut ny) = (target_x.clamp(0.0, 1.0), target_y.clamp(0.0, 1.0));
        if keep_bone_length {
            if let Some(pid) = joint_parent(jid) {
                if let Some(parent) = self.joints.get(pid) {
                    let orig_len = (orig.x - parent.x).hypot(orig.y - parent.y);
                    let cur_dx = nx - parent.x;
                    let cur_dy = ny - parent.y;
                    let cur_len = cur_dx.hypot(cur_dy);
                    if orig_len > 0.005 && cur_len > 0.0001 {
                        nx = (parent.x + (cur_dx / cur_len) * orig_len).clamp(0.0, 1.0);
                        ny = (parent.y + (cur_dy / cur_len) * orig_len).clamp(0.0, 1.0);
                    }
                }
            }
        }
        let dx = nx - orig.x;
        let dy = ny - orig.y;
        self.joints.insert(jid.to_string(), Joint3D { x: nx, y: ny, z: orig.z }.clamped());
        if move_children {
            for &cid in joint_children(jid) {
                if let Some(c) = self.joints.get_mut(cid) {
                    c.x = (c.x + dx).clamp(0.0, 1.0);
                    c.y = (c.y + dy).clamp(0.0, 1.0);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotType {
    Closeup,
    Bust,
    Waist,
    Full,
    Wide,
}

impl ShotType {
    pub fn label_ko(self) -> &'static str {
        match self {
            ShotType::Closeup => "얼굴 클로즈업",
            ShotType::Bust => "상반신",
            ShotType::Waist => "반신",
            ShotType::Full => "전신",
            ShotType::Wide => "원경",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LensType {
    Wide,
    Standard,
    Telephoto,
}

impl LensType {
    pub fn label_ko(self) -> &'static str {
        match self {
            LensType::Wide => "광각 (24mm)",
            LensType::Standard => "표준 (50mm)",
            LensType::Telephoto => "망원 (85mm)",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CameraState {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub shot: ShotType,
    pub lens: LensType,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LightSource {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rgb: [u8; 3],
    pub intensity: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LightingState {
    pub lights: Vec<LightSource>,
    pub ambient_rgb: [u8; 3],
    pub ambient_intensity: f32,
    pub shadow_softness: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneBlock {
    pub id: String,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub z: f32,
    pub rgb: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlowArrowKind {
    Wind,
    Motion,
    Gaze,
}

impl FlowArrowKind {
    pub fn label_ko(self) -> &'static str {
        match self {
            FlowArrowKind::Wind => "바람·휘날림",
            FlowArrowKind::Motion => "액션 궤적",
            FlowArrowKind::Gaze => "시선 방향",
        }
    }

    pub fn rgb(self) -> [u8; 3] {
        match self {
            FlowArrowKind::Wind => [56, 189, 248],
            FlowArrowKind::Motion => [251, 113, 133],
            FlowArrowKind::Gaze => [250, 204, 21],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FlowArrow {
    pub kind: FlowArrowKind,
    pub points: Vec<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionColor {
    Red,
    Blue,
    Green,
    Yellow,
}

impl RegionColor {
    pub const ALL: [RegionColor; 4] = [
        RegionColor::Red,
        RegionColor::Blue,
        RegionColor::Green,
        RegionColor::Yellow,
    ];

    pub fn label_ko(self) -> &'static str {
        match self {
            RegionColor::Red => "빨강",
            RegionColor::Blue => "파랑",
            RegionColor::Green => "초록",
            RegionColor::Yellow => "노랑",
        }
    }

    pub fn name_en(self) -> &'static str {
        match self {
            RegionColor::Red => "RED",
            RegionColor::Blue => "BLUE",
            RegionColor::Green => "GREEN",
            RegionColor::Yellow => "YELLOW",
        }
    }

    pub fn rgb(self) -> [u8; 3] {
        match self {
            RegionColor::Red => [239, 68, 68],
            RegionColor::Blue => [59, 130, 246],
            RegionColor::Green => [34, 197, 94],
            RegionColor::Yellow => [234, 179, 8],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegionSlot {
    pub color: RegionColor,
    pub instruction: String,
    pub ref_image_file: Option<String>,
    pub ref_image_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SketchStroke {
    pub rgb: [u8; 3],
    pub width: f32,
    pub is_eraser: bool,
    pub points: Vec<[f32; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MarkupOp {
    pub color: RegionColor,
    pub is_box: bool,
    pub is_erase: bool,
    pub size: f32,
    pub points: Vec<[f32; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColorSwatch {
    pub role: String,
    pub rgb: [u8; 3],
    pub ratio: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StylePadState {
    pub realism: f32,
    pub painterly: f32,
    pub line_weight: f32,
    pub gloss: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChromaKey {
    Auto,
    Green,
    Magenta,
    Blue,
    White,
    Custom,
}

impl ChromaKey {
    pub fn label_ko(self) -> &'static str {
        match self {
            ChromaKey::Auto => "자동",
            ChromaKey::Green => "초록",
            ChromaKey::Magenta => "마젠타",
            ChromaKey::Blue => "파랑",
            ChromaKey::White => "흰색",
            ChromaKey::Custom => "직접 선택",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CutoutSettings {
    pub enabled: bool,
    pub chroma_key: ChromaKey,
    pub custom_rgb: [u8; 3],
    pub tolerance: i32,
    pub edge_softness: i32,
    pub edge_shrink: i32,
    pub despill: f32,
    pub remove_enclosed_pockets: bool,
}

impl Default for CutoutSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            chroma_key: ChromaKey::Auto,
            custom_rgb: [0, 255, 0],
            tolerance: 56,
            edge_softness: 18,
            edge_shrink: 0,
            despill: 0.72,
            remove_enclosed_pockets: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IncludedModules {
    pub pose: bool,
    pub expression: bool,
    pub camera: bool,
    pub lighting: bool,
    pub composition: bool,
    pub region_edit: bool,
    pub color_style: bool,
    pub chroma_backdrop: bool,
}

impl Default for IncludedModules {
    fn default() -> Self {
        Self {
            pose: true,
            expression: false,
            camera: true,
            lighting: false,
            composition: false,
            region_edit: false,
            color_style: false,
            chroma_backdrop: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrameRecord {
    pub id: String,
    pub label: String,
    pub processed_file: String,
    pub raw_file: String,
    pub cutout_settings: CutoutSettings,
    pub prompt_used: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudioTab {
    PoseExpr,
    CameraLight,
    CompositionFlow,
    RegionRef,
    ColorStyle,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectData {
    pub version: String,
    pub active_tab: StudioTab,
    pub base_image_file: Option<String>,
    pub base_image_name: String,
    pub active_pose: SkeletonPose,
    pub custom_presets: Vec<SkeletonPose>,
    pub expression_tags: Vec<String>,
    pub expression_strokes: Vec<SketchStroke>,
    pub camera: CameraState,
    pub lighting: LightingState,
    pub scene_blocks: Vec<SceneBlock>,
    pub flow_arrows: Vec<FlowArrow>,
    pub region_slots: Vec<RegionSlot>,
    pub region_ops: Vec<MarkupOp>,
    pub swatches: Vec<ColorSwatch>,
    pub style_pad: StylePadState,
    pub included: IncludedModules,
    pub chroma_key: ChromaKey,
    pub lock_outside_mask: bool,
    pub default_cutout: CutoutSettings,
    pub extra_notes: String,
    pub frames: Vec<FrameRecord>,
}

pub fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

fn make_pose(id: &str, name: &str, pairs: &[(&str, f32, f32, f32)]) -> SkeletonPose {
    let mut joints = BTreeMap::new();
    for &(jid, x, y, z) in pairs {
        joints.insert(jid.to_string(), Joint3D { x, y, z }.clamped());
    }
    SkeletonPose {
        id: id.to_string(),
        name: name.to_string(),
        ground_y: 0.90,
        joints,
    }
}

pub fn builtin_pose_presets() -> Vec<SkeletonPose> {
    vec![
        make_pose("idle", "기본 서기", &[
            ("head", 0.50, 0.17, 0.05), ("gaze_target", 0.50, 0.17, 0.35),
            ("neck", 0.50, 0.25, 0.00), ("chest", 0.50, 0.33, 0.02),
            ("mid_spine", 0.50, 0.43, 0.00), ("pelvis", 0.50, 0.52, 0.00),
            ("left_shoulder", 0.59, 0.30, -0.05), ("left_elbow", 0.63, 0.43, -0.05), ("left_wrist", 0.61, 0.56, 0.05),
            ("right_shoulder", 0.41, 0.30, 0.05), ("right_elbow", 0.37, 0.43, 0.05), ("right_wrist", 0.39, 0.56, 0.10),
            ("left_hip", 0.55, 0.54, -0.04), ("left_knee", 0.56, 0.72, -0.02), ("left_ankle", 0.57, 0.89, -0.04),
            ("right_hip", 0.45, 0.54, 0.04), ("right_knee", 0.44, 0.72, 0.08), ("right_ankle", 0.43, 0.89, 0.06),
        ]),
        make_pose("walk_a", "걷기", &[
            ("head", 0.51, 0.17, 0.08), ("gaze_target", 0.57, 0.17, 0.35),
            ("neck", 0.50, 0.25, 0.02), ("chest", 0.50, 0.33, 0.04),
            ("mid_spine", 0.50, 0.43, 0.00), ("pelvis", 0.50, 0.52, 0.00),
            ("left_shoulder", 0.58, 0.30, -0.18), ("left_elbow", 0.60, 0.42, -0.28), ("left_wrist", 0.56, 0.53, -0.35),
            ("right_shoulder", 0.42, 0.30, 0.18), ("right_elbow", 0.40, 0.42, 0.30), ("right_wrist", 0.45, 0.52, 0.42),
            ("left_hip", 0.54, 0.54, 0.15), ("left_knee", 0.58, 0.71, 0.35), ("left_ankle", 0.62, 0.88, 0.30),
            ("right_hip", 0.46, 0.54, -0.15), ("right_knee", 0.43, 0.72, -0.25), ("right_ankle", 0.37, 0.88, -0.40),
        ]),
        make_pose("run_forward", "달리기", &[
            ("head", 0.52, 0.20, 0.35), ("gaze_target", 0.56, 0.21, 0.65),
            ("neck", 0.50, 0.28, 0.22), ("chest", 0.49, 0.36, 0.15),
            ("mid_spine", 0.48, 0.46, 0.04), ("pelvis", 0.47, 0.55, -0.05),
            ("left_shoulder", 0.58, 0.34, -0.15), ("left_elbow", 0.64, 0.45, -0.40), ("left_wrist", 0.67, 0.52, -0.60),
            ("right_shoulder", 0.40, 0.33, 0.25), ("right_elbow", 0.36, 0.44, 0.48), ("right_wrist", 0.43, 0.48, 0.70),
            ("left_hip", 0.52, 0.57, 0.12), ("left_knee", 0.57, 0.69, 0.55), ("left_ankle", 0.53, 0.85, 0.35),
            ("right_hip", 0.43, 0.57, -0.20), ("right_knee", 0.39, 0.73, -0.45), ("right_ankle", 0.30, 0.84, -0.75),
        ]),
        make_pose("jump", "점프", &[
            ("head", 0.50, 0.13, 0.10), ("gaze_target", 0.54, 0.11, 0.35),
            ("neck", 0.50, 0.21, 0.04), ("chest", 0.50, 0.29, 0.05),
            ("mid_spine", 0.50, 0.39, 0.00), ("pelvis", 0.50, 0.47, -0.04),
            ("left_shoulder", 0.59, 0.26, -0.10), ("left_elbow", 0.68, 0.20, -0.15), ("left_wrist", 0.74, 0.12, 0.05),
            ("right_shoulder", 0.41, 0.26, 0.12), ("right_elbow", 0.32, 0.21, 0.28), ("right_wrist", 0.28, 0.13, 0.45),
            ("left_hip", 0.55, 0.49, 0.15), ("left_knee", 0.61, 0.61, 0.50), ("left_ankle", 0.54, 0.74, 0.20),
            ("right_hip", 0.45, 0.49, -0.12), ("right_knee", 0.41, 0.66, -0.20), ("right_ankle", 0.37, 0.81, -0.35),
        ]),
        make_pose("attack_thrust", "앞으로 찌르기", &[
            ("head", 0.48, 0.20, 0.18), ("gaze_target", 0.52, 0.20, 0.55),
            ("neck", 0.48, 0.28, 0.08), ("chest", 0.49, 0.36, 0.05),
            ("mid_spine", 0.50, 0.46, -0.04), ("pelvis", 0.50, 0.55, -0.08),
            ("left_shoulder", 0.59, 0.33, -0.38), ("left_elbow", 0.68, 0.42, -0.55), ("left_wrist", 0.73, 0.48, -0.68),
            ("right_shoulder", 0.41, 0.33, 0.32), ("right_elbow", 0.43, 0.36, 0.62), ("right_wrist", 0.47, 0.38, 0.90),
            ("left_hip", 0.56, 0.57, -0.25), ("left_knee", 0.62, 0.74, -0.40), ("left_ankle", 0.68, 0.89, -0.58),
            ("right_hip", 0.44, 0.57, 0.22), ("right_knee", 0.41, 0.72, 0.42), ("right_ankle", 0.38, 0.89, 0.32),
        ]),
        make_pose("hit_recoil", "뒤로 밀림", &[
            ("head", 0.44, 0.20, -0.45), ("gaze_target", 0.50, 0.16, -0.15),
            ("neck", 0.46, 0.28, -0.32), ("chest", 0.48, 0.36, -0.20),
            ("mid_spine", 0.50, 0.46, -0.05), ("pelvis", 0.52, 0.55, 0.10),
            ("left_shoulder", 0.56, 0.34, -0.25), ("left_elbow", 0.66, 0.41, 0.05), ("left_wrist", 0.74, 0.35, 0.30),
            ("right_shoulder", 0.39, 0.34, -0.15), ("right_elbow", 0.30, 0.42, 0.15), ("right_wrist", 0.25, 0.34, 0.38),
            ("left_hip", 0.57, 0.57, 0.15), ("left_knee", 0.60, 0.73, 0.28), ("left_ankle", 0.62, 0.89, 0.22),
            ("right_hip", 0.47, 0.57, 0.05), ("right_knee", 0.45, 0.74, -0.10), ("right_ankle", 0.42, 0.89, -0.25),
        ]),
    ]
}

pub fn builtin_camera_presets() -> Vec<(&'static str, CameraState)> {
    vec![
        ("정면 전신", CameraState { yaw: 0.0, pitch: 0.0, roll: 0.0, shot: ShotType::Full, lens: LensType::Standard }),
        ("반측면 상반신", CameraState { yaw: -32.0, pitch: 4.0, roll: 0.0, shot: ShotType::Bust, lens: LensType::Standard }),
        ("로우 앵글", CameraState { yaw: 24.0, pitch: -28.0, roll: -8.0, shot: ShotType::Full, lens: LensType::Wide }),
        ("하이 앵글", CameraState { yaw: -18.0, pitch: 38.0, roll: 0.0, shot: ShotType::Full, lens: LensType::Wide }),
        ("클로즈업", CameraState { yaw: -12.0, pitch: 0.0, roll: 0.0, shot: ShotType::Closeup, lens: LensType::Telephoto }),
        ("뒤돌아보기", CameraState { yaw: 145.0, pitch: 6.0, roll: 0.0, shot: ShotType::Waist, lens: LensType::Standard }),
    ]
}

pub fn builtin_lighting_presets() -> Vec<(&'static str, LightingState)> {
    vec![
        ("자연광", LightingState {
            lights: vec![
                LightSource { id: "key".into(), name: "주광".into(), enabled: true, x: -0.58, y: -0.62, z: 0.55, rgb: [255, 244, 220], intensity: 1.15 },
                LightSource { id: "rim".into(), name: "역광".into(), enabled: true, x: 0.72, y: -0.45, z: -0.65, rgb: [142, 202, 255], intensity: 0.85 },
                LightSource { id: "fill".into(), name: "보조광".into(), enabled: true, x: 0.55, y: 0.45, z: 0.40, rgb: [196, 212, 255], intensity: 0.35 },
            ],
            ambient_rgb: [38, 52, 82],
            ambient_intensity: 0.24,
            shadow_softness: 0.45,
        }),
        ("강한 역광", LightingState {
            lights: vec![
                LightSource { id: "key".into(), name: "주광".into(), enabled: true, x: 0.15, y: -0.60, z: -0.82, rgb: [255, 227, 168], intensity: 1.40 },
                LightSource { id: "rim".into(), name: "역광".into(), enabled: true, x: -0.65, y: -0.35, z: -0.70, rgb: [255, 181, 112], intensity: 1.00 },
                LightSource { id: "fill".into(), name: "보조광".into(), enabled: true, x: -0.20, y: 0.30, z: 0.65, rgb: [126, 162, 219], intensity: 0.35 },
            ],
            ambient_rgb: [27, 35, 56],
            ambient_intensity: 0.18,
            shadow_softness: 0.20,
        }),
        ("사이버 네온", LightingState {
            lights: vec![
                LightSource { id: "key".into(), name: "주광".into(), enabled: true, x: -0.75, y: -0.25, z: 0.55, rgb: [56, 242, 255], intensity: 1.25 },
                LightSource { id: "rim".into(), name: "역광".into(), enabled: true, x: 0.78, y: -0.30, z: -0.35, rgb: [255, 63, 164], intensity: 1.25 },
                LightSource { id: "fill".into(), name: "보조광".into(), enabled: false, x: 0.0, y: 0.60, z: 0.50, rgb: [139, 92, 246], intensity: 0.40 },
            ],
            ambient_rgb: [24, 19, 48],
            ambient_intensity: 0.16,
            shadow_softness: 0.25,
        }),
        ("노을빛", LightingState {
            lights: vec![
                LightSource { id: "key".into(), name: "주광".into(), enabled: true, x: 0.82, y: -0.15, z: 0.35, rgb: [255, 144, 82], intensity: 1.30 },
                LightSource { id: "rim".into(), name: "역광".into(), enabled: true, x: 0.65, y: -0.40, z: -0.65, rgb: [255, 209, 102], intensity: 0.90 },
                LightSource { id: "fill".into(), name: "보조광".into(), enabled: true, x: -0.60, y: -0.20, z: 0.50, rgb: [107, 127, 215], intensity: 0.40 },
            ],
            ambient_rgb: [54, 36, 61],
            ambient_intensity: 0.22,
            shadow_softness: 0.55,
        }),
        ("스튜디오 3점", LightingState {
            lights: vec![
                LightSource { id: "key".into(), name: "주광".into(), enabled: true, x: -0.50, y: -0.50, z: 0.75, rgb: [255, 255, 255], intensity: 1.10 },
                LightSource { id: "rim".into(), name: "역광".into(), enabled: true, x: 0.60, y: -0.60, z: -0.60, rgb: [226, 236, 255], intensity: 0.90 },
                LightSource { id: "fill".into(), name: "보조광".into(), enabled: true, x: 0.60, y: 0.15, z: 0.60, rgb: [219, 231, 255], intensity: 0.55 },
            ],
            ambient_rgb: [45, 53, 72],
            ambient_intensity: 0.30,
            shadow_softness: 0.70,
        }),
    ]
}

pub fn builtin_palette_presets() -> Vec<(&'static str, Vec<ColorSwatch>)> {
    vec![
        ("애니 파스텔", vec![
            ColorSwatch { role: "배경".into(), rgb: [238, 244, 255], ratio: 55 },
            ColorSwatch { role: "주색·의상".into(), rgb: [91, 141, 239], ratio: 30 },
            ColorSwatch { role: "포인트".into(), rgb: [255, 107, 157], ratio: 15 },
        ]),
        ("다크 판타지", vec![
            ColorSwatch { role: "배경".into(), rgb: [22, 27, 46], ratio: 60 },
            ColorSwatch { role: "의상".into(), rgb: [76, 58, 122], ratio: 25 },
            ColorSwatch { role: "금속·빛".into(), rgb: [245, 184, 65], ratio: 15 },
        ]),
        ("사이버 네온", vec![
            ColorSwatch { role: "배경".into(), rgb: [13, 16, 33], ratio: 60 },
            ColorSwatch { role: "네온 주광".into(), rgb: [0, 229, 255], ratio: 25 },
            ColorSwatch { role: "포인트".into(), rgb: [255, 46, 147], ratio: 15 },
        ]),
        ("봄 햇살", vec![
            ColorSwatch { role: "하늘·배경".into(), rgb: [255, 247, 232], ratio: 55 },
            ColorSwatch { role: "자연".into(), rgb: [124, 196, 127], ratio: 30 },
            ColorSwatch { role: "포인트".into(), rgb: [255, 138, 101], ratio: 15 },
        ]),
    ]
}

pub fn builtin_style_presets() -> Vec<(&'static str, StylePadState)> {
    vec![
        ("애니 셀 채색", StylePadState { realism: 0.10, painterly: 0.12, line_weight: 0.55, gloss: 0.30 }),
        ("라노벨 일러", StylePadState { realism: 0.25, painterly: 0.50, line_weight: 0.38, gloss: 0.55 }),
        ("수채화 동화", StylePadState { realism: 0.22, painterly: 0.88, line_weight: 0.28, gloss: 0.15 }),
        ("반실사 원화", StylePadState { realism: 0.62, painterly: 0.65, line_weight: 0.15, gloss: 0.65 }),
        ("실사 시네마틱", StylePadState { realism: 0.92, painterly: 0.25, line_weight: 0.00, gloss: 0.60 }),
    ]
}

impl Default for ProjectData {
    fn default() -> Self {
        let poses = builtin_pose_presets();
        let cams = builtin_camera_presets();
        let lights = builtin_lighting_presets();
        let palettes = builtin_palette_presets();
        let styles = builtin_style_presets();
        Self {
            version: "1.0.0".to_string(),
            active_tab: StudioTab::PoseExpr,
            base_image_file: None,
            base_image_name: String::new(),
            active_pose: poses[0].clone(),
            custom_presets: Vec::new(),
            expression_tags: Vec::new(),
            expression_strokes: Vec::new(),
            camera: cams[0].1.clone(),
            lighting: lights[0].1.clone(),
            scene_blocks: vec![
                SceneBlock { id: "blk_1".into(), label: "주인공".into(), x: 0.36, y: 0.24, w: 0.28, h: 0.62, z: 0.15, rgb: [79, 134, 247] },
                SceneBlock { id: "blk_2".into(), label: "배경 건물".into(), x: 0.65, y: 0.16, w: 0.26, h: 0.44, z: -0.65, rgb: [139, 92, 246] },
            ],
            flow_arrows: Vec::new(),
            region_slots: RegionColor::ALL
                .iter()
                .map(|&color| RegionSlot {
                    color,
                    instruction: String::new(),
                    ref_image_file: None,
                    ref_image_name: String::new(),
                })
                .collect(),
            region_ops: Vec::new(),
            swatches: palettes[0].1.clone(),
            style_pad: styles[0].1.clone(),
            included: IncludedModules::default(),
            chroma_key: ChromaKey::Green,
            lock_outside_mask: true,
            default_cutout: CutoutSettings::default(),
            extra_notes: String::new(),
            frames: Vec::new(),
        }
    }
}
