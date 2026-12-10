//! Native clipboard (image/text), file dialogs, and multi-project atomic local workspace persistence.

use crate::model::ProjectData;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct WorkspaceIndex {
    active_project_id: String,
    projects: Vec<ProjectMeta>,
}

pub struct LocalWorkspace {
    pub root: PathBuf,
    pub active_project_id: String,
    pub projects: Vec<ProjectMeta>,
    pub assets_dir: PathBuf,
    pub frames_dir: PathBuf,
    pub raw_dir: PathBuf,
    pub state_file: PathBuf,
}

impl LocalWorkspace {
    pub fn open_default() -> Self {
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        Self::open_at(base.join("studio_data"))
    }

    pub fn open_at(root: PathBuf) -> Self {
        let _ = fs::create_dir_all(root.join("projects"));
        let index_file = root.join("workspace_index.json");

        let mut index = match fs::read_to_string(&index_file) {
            Ok(txt) => serde_json::from_str::<WorkspaceIndex>(&txt).unwrap_or_else(|_| default_index()),
            Err(_) => default_index(),
        };
        if index.projects.is_empty() {
            index = default_index();
        }
        if !index.projects.iter().any(|p| p.id == index.active_project_id) {
            index.active_project_id = index.projects[0].id.clone();
        }

        let mut ws = Self {
            root: root.clone(),
            active_project_id: index.active_project_id.clone(),
            projects: index.projects.clone(),
            assets_dir: PathBuf::new(),
            frames_dir: PathBuf::new(),
            raw_dir: PathBuf::new(),
            state_file: PathBuf::new(),
        };
        ws.bind_active_dirs(&index.active_project_id);

        // Migrate single-project files seamlessly if present in root.
        let legacy_state = root.join("project.json");
        if legacy_state.exists() && !ws.state_file.exists() {
            let _ = fs::rename(&legacy_state, &ws.state_file);
            for sub in ["assets", "frames", "frames_raw"] {
                let src = root.join(sub);
                let dst = root.join("projects").join(&ws.active_project_id).join(sub);
                if src.exists() {
                    let _ = copy_dir_files(&src, &dst);
                }
            }
        }
        ws.save_index();
        ws
    }

    fn bind_active_dirs(&mut self, project_id: &str) {
        let pdir = self.root.join("projects").join(project_id);
        self.assets_dir = pdir.join("assets");
        self.frames_dir = pdir.join("frames");
        self.raw_dir = pdir.join("frames_raw");
        self.state_file = pdir.join("project.json");
        for d in [&pdir, &self.assets_dir, &self.frames_dir, &self.raw_dir] {
            let _ = fs::create_dir_all(d);
        }
    }

    fn save_index(&self) {
        let index_file = self.root.join("workspace_index.json");
        let idx = WorkspaceIndex {
            active_project_id: self.active_project_id.clone(),
            projects: self.projects.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&idx) {
            let tmp = index_file.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &index_file);
            }
        }
    }

    pub fn active_project_name(&self) -> String {
        self.projects
            .iter()
            .find(|p| p.id == self.active_project_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "기본 프로젝트".into())
    }

    pub fn switch_project(&mut self, project_id: &str) -> ProjectData {
        if self.projects.iter().any(|p| p.id == project_id) {
            self.active_project_id = project_id.to_string();
            self.bind_active_dirs(project_id);
            self.save_index();
        }
        self.load_project()
    }

    pub fn create_project(&mut self, name: &str) -> ProjectData {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(1);
        let id = format!("proj_{ts}");
        let clean_name = if name.trim().is_empty() {
            format!("프로젝트 {}", self.projects.len() + 1)
        } else {
            name.trim().to_string()
        };
        self.projects.push(ProjectMeta {
            id: id.clone(),
            name: clean_name,
        });
        self.active_project_id = id.clone();
        self.bind_active_dirs(&id);
        self.save_index();
        let data = ProjectData::default();
        let _ = self.save_project(&data);
        data
    }

    pub fn delete_active_project(&mut self) -> Option<ProjectData> {
        if self.projects.len() <= 1 {
            return None;
        }
        let removing = self.active_project_id.clone();
        self.projects.retain(|p| p.id != removing);
        let pdir = self.root.join("projects").join(&removing);
        let _ = fs::remove_dir_all(pdir);
        let next_id = self.projects[0].id.clone();
        Some(self.switch_project(&next_id))
    }

    pub fn load_project(&self) -> ProjectData {
        match fs::read_to_string(&self.state_file) {
            Ok(txt) => serde_json::from_str(&txt).unwrap_or_default(),
            Err(_) => ProjectData::default(),
        }
    }

    pub fn save_project(&self, project: &ProjectData) -> Result<(), String> {
        let json = serde_json::to_string_pretty(project).map_err(|e| e.to_string())?;
        let tmp = self.state_file.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &self.state_file).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn save_png(&self, dir: &Path, filename: &str, img: &RgbaImage) -> Result<PathBuf, String> {
        let path = dir.join(filename);
        let tmp = path.with_extension("png.tmp");
        img.save_with_format(&tmp, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        Ok(path)
    }

    pub fn load_png(&self, dir: &Path, filename: &str) -> Option<RgbaImage> {
        image::open(dir.join(filename)).ok().map(|d| d.to_rgba8())
    }
}

fn default_index() -> WorkspaceIndex {
    WorkspaceIndex {
        active_project_id: "default".into(),
        projects: vec![ProjectMeta {
            id: "default".into(),
            name: "기본 프로젝트".into(),
        }],
    }
}

fn copy_dir_files(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        if entry.path().is_file() {
            let target = dst.join(entry.file_name());
            if !target.exists() {
                let _ = fs::copy(entry.path(), target);
            }
        }
    }
    Ok(())
}

pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("클립보드 열기 실패: {e}"))?;
    cb.set_text(text.to_string())
        .map_err(|e| format!("텍스트 복사 실패: {e}"))
}

pub fn copy_image_to_clipboard(img: &RgbaImage) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("클립보드 열기 실패: {e}"))?;
    let data = arboard::ImageData {
        width: img.width() as usize,
        height: img.height() as usize,
        bytes: Cow::Borrowed(img.as_raw()),
    };
    cb.set_image(data).map_err(|e| format!("이미지 복사 실패: {e}"))
}

pub fn paste_image_from_clipboard() -> Result<RgbaImage, String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("클립보드 열기 실패: {e}"))?;
    let data = cb
        .get_image()
        .map_err(|_| "클립보드에 이미지가 없어요.".to_string())?;
    RgbaImage::from_raw(data.width as u32, data.height as u32, data.bytes.into_owned())
        .ok_or_else(|| "클립보드 이미지를 읽지 못했어요.".to_string())
}

pub fn pick_image_file_dialog(title: &str) -> Option<(String, RgbaImage)> {
    let path = rfd::FileDialog::new()
        .set_title(title)
        .add_filter("이미지 파일", &["png", "jpg", "jpeg", "webp"])
        .pick_file()?;
    load_image_from_path(&path)
}

pub fn load_image_from_path(path: &Path) -> Option<(String, RgbaImage)> {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "image.png".into());
    let img = image::open(path).ok()?.to_rgba8();
    Some((name, img))
}

pub fn save_png_dialog(default_name: &str, img: &RgbaImage) -> Result<Option<PathBuf>, String> {
    let Some(path) = rfd::FileDialog::new()
        .set_file_name(default_name)
        .add_filter("PNG 이미지", &["png"])
        .save_file()
    else {
        return Ok(None);
    };
    img.save_with_format(&path, image::ImageFormat::Png)
        .map_err(|e| format!("저장 실패: {e}"))?;
    Ok(Some(path))
}

pub fn rgba_to_egui_color_image(img: &RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    )
}
