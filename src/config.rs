use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditorMode {
    Wysiwyg,
    Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaperSize {
    A4,
    Letter,
    Slides16x9,
}

impl PaperSize {
    pub fn dimensions_pt(self) -> (f32, f32) {
        match self {
            Self::A4 => (595.28, 841.89),
            Self::Letter => (612.0, 792.0),
            Self::Slides16x9 => (720.0, 405.0),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::Letter => "US Letter",
            Self::Slides16x9 => "16:9 Slides",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub dark_mode: bool,
    pub paper_size: PaperSize,
    pub base_font_pt: f32,
    pub margin_pt: f32,
    pub show_file_tree: bool,
    pub show_preview: bool,
    pub last_project_dir: Option<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: false,
            paper_size: PaperSize::A4,
            base_font_pt: 11.0,
            margin_pt: 64.0,
            show_file_tree: true,
            show_preview: true,
            last_project_dir: None,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        #[cfg(windows)]
        {
            env::var_os("APPDATA")
                .map(PathBuf::from)
                .map(|p| p.join("OpenFrond").join("config.json"))
        }
        #[cfg(not(windows))]
        {
            if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
                if !xdg.is_empty() {
                    return Some(PathBuf::from(xdg).join("openfrond").join("config.json"));
                }
            }
            env::var_os("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".config").join("openfrond").join("config.json"))
        }
    }

    #[allow(dead_code)]
    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    #[allow(dead_code)]
    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}
