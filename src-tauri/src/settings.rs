use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Shown in the UI and window title; follows the version in Cargo.toml.
pub const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_true")]
    pub auto_scan: bool,
    #[serde(default = "default_true")]
    pub auto_switch_overview: bool,
    #[serde(default = "default_temp_unit")]
    pub temp_unit: String,
    #[serde(default = "default_color_mode")]
    pub color_mode: String,
    #[serde(default = "default_theme")]
    pub accent_theme: String,
    #[serde(default = "default_projects_dir_string")]
    pub projects_dir: String,
    #[serde(default = "default_update_repo")]
    pub update_repo: String,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
}

fn default_true() -> bool {
    true
}

/// Official release repo, so in-app updates work without setup.
pub const DEFAULT_UPDATE_REPO: &str = "toucan432/SB-Reader";

fn default_update_repo() -> String {
    DEFAULT_UPDATE_REPO.to_string()
}

fn default_temp_unit() -> String {
    "C".to_string()
}

fn default_color_mode() -> String {
    "dark".to_string()
}

fn default_theme() -> String {
    "emerald".to_string()
}

fn default_projects_dir_string() -> String {
    get_default_scans_dir().to_string_lossy().to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_scan: true,
            auto_switch_overview: true,
            temp_unit: default_temp_unit(),
            color_mode: default_color_mode(),
            accent_theme: default_theme(),
            projects_dir: default_projects_dir_string(),
            update_repo: default_update_repo(),
            auto_check_updates: true,
        }
    }
}

pub fn get_settings_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("SB-Reader").join("settings.json")
}

pub fn get_default_scans_dir() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("SB-Reader").join("Scans")
}

pub fn load_settings() -> Settings {
    let path = get_settings_path();
    let mut s = if let Ok(raw) = fs::read_to_string(&path) {
        serde_json::from_str::<Settings>(&raw).unwrap_or_default()
    } else {
        Settings::default()
    };

    if s.projects_dir.trim().is_empty() {
        s.projects_dir = default_projects_dir_string();
    } else if let Some(desktop) = dirs::desktop_dir() {
        let legacy = desktop.join("SB_Reader_Projects");
        if PathBuf::from(&s.projects_dir) == legacy {
            s.projects_dir = default_projects_dir_string();
            let _ = save_settings(&s);
        }
    }

    // Older versions saved an empty repo; point those installs at the official one
    if s.update_repo.trim().is_empty() {
        s.update_repo = default_update_repo();
    }

    if s.temp_unit != "F" {
        s.temp_unit = "C".to_string();
    }

    if s.color_mode != "light" {
        s.color_mode = "dark".to_string();
    }

    let valid_themes = [
        "emerald", "teal", "cyan", "blue", "indigo", "purple", "fuchsia", "rose", "crimson",
        "orange", "amber", "slate",
    ];
    if !valid_themes.contains(&s.accent_theme.as_str()) {
        s.accent_theme = "emerald".to_string();
    }

    s
}

pub fn save_settings(s: &Settings) -> Result<(), String> {
    let path = get_settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    fs::write(&path, data).map_err(|e| e.to_string())
}
