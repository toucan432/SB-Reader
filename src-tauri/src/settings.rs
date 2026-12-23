use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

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
    /// The design behind the pages; see BACKGROUNDS.
    #[serde(default = "default_background")]
    pub background: String,
    #[serde(default = "default_projects_dir_string")]
    pub projects_dir: String,
    #[serde(default = "default_update_repo")]
    pub update_repo: String,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    /// Interface scale in percent (text, controls and spacing together).
    #[serde(default = "default_font_scale")]
    pub font_scale: u32,
    /// Key of the interface font; see FONT_FAMILIES.
    #[serde(default = "default_font_family")]
    pub font_family: String,
    /// Printed at the top of PDF reports; empty = left out.
    #[serde(default)]
    pub shop_name: String,
}

pub const MAX_SHOP_NAME_CHARS: usize = 60;

/// Interface scale steps offered in Settings (percent).
pub const FONT_SCALES: [u32; 5] = [90, 100, 110, 120, 130];

/// Interface font keys offered in Settings. The frontend maps each key to a
/// CSS font stack that falls back to an installed font.
pub const FONT_FAMILIES: [&str; 5] = ["segoe", "inter", "cascadia", "consolas", "jetbrains"];

/// The designs in frontend/backdrops.js
pub const BACKGROUNDS: [&str; 10] = ["coil", "circuit", "blueprint", "waves", "heat", "solder", "screws", "batteries", "glow", "plain"];

fn default_background() -> String {
    "coil".to_string()
}

fn default_font_scale() -> u32 {
    100
}

fn default_font_family() -> String {
    "segoe".to_string()
}

/// Snap any stored value to the nearest offered step.
pub fn clamp_font_scale(v: u32) -> u32 {
    *FONT_SCALES
        .iter()
        .min_by_key(|s| (**s as i64 - v as i64).abs())
        .unwrap_or(&100)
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
            background: default_background(),
            projects_dir: default_projects_dir_string(),
            update_repo: default_update_repo(),
            auto_check_updates: true,
            font_scale: default_font_scale(),
            font_family: default_font_family(),
            shop_name: String::new(),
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

/// Reads settings.json one value at a time, so a single bad one costs only
/// itself. The flag says whether anything had to be left out.
fn parse_settings(raw: &str) -> (Settings, bool) {
    // Editors and PowerShell may save with a UTF-8 BOM, which serde rejects
    let raw = raw.trim_start_matches('\u{feff}');
    if let Ok(s) = serde_json::from_str::<Settings>(raw) {
        return (s, false);
    }
    let Ok(Value::Object(stored)) = serde_json::from_str::<Value>(raw) else {
        return (Settings::default(), true);
    };
    let mut good = Map::new();
    for (key, value) in stored {
        good.insert(key.clone(), value);
        if serde_json::from_value::<Settings>(Value::Object(good.clone())).is_err() {
            good.remove(&key);
        }
    }
    (serde_json::from_value(Value::Object(good)).unwrap_or_default(), true)
}

/// Settings, and a message for the user if the file was damaged.
pub fn load_settings() -> (Settings, Option<String>) {
    let path = get_settings_path();
    let mut read = fs::read(&path);
    for _ in 0..5 {
        match &read {
            // Another program may be holding it for a moment
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                std::thread::sleep(std::time::Duration::from_millis(200));
                read = fs::read(&path);
            }
            _ => break,
        }
    }
    let (mut s, damaged) = match read {
        Ok(raw) => parse_settings(&String::from_utf8_lossy(&raw)),
        Err(e) => (Settings::default(), e.kind() != std::io::ErrorKind::NotFound),
    };
    let notice = damaged.then(|| {
        // The next change overwrites the file, so keep what was in it
        let _ = fs::copy(&path, path.with_extension("json.bak"));
        "The settings file was damaged or could not be read, so some settings are back to their defaults. Check the shop name and output folder in Settings.".to_string()
    });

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

    s.font_scale = clamp_font_scale(s.font_scale);
    if !FONT_FAMILIES.contains(&s.font_family.as_str()) {
        s.font_family = default_font_family();
    }
    if !BACKGROUNDS.contains(&s.background.as_str()) {
        s.background = default_background();
    }

    let valid_themes = [
        "emerald", "teal", "cyan", "blue", "indigo", "purple", "fuchsia", "rose", "crimson",
        "orange", "amber", "slate",
    ];
    if !valid_themes.contains(&s.accent_theme.as_str()) {
        s.accent_theme = "emerald".to_string();
    }

    (s, notice)
}

pub fn save_settings(s: &Settings) -> Result<(), String> {
    let path = get_settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    write_whole(&path, &data).map_err(|e| e.to_string())
}

/// Replaces a file in one step: a power cut leaves the old one, never half of it.
pub fn write_whole(path: &Path, data: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_scale_snaps_to_offered_steps() {
        assert_eq!(clamp_font_scale(100), 100);
        assert_eq!(clamp_font_scale(0), 90);
        assert_eq!(clamp_font_scale(104), 100);
        assert_eq!(clamp_font_scale(126), 130);
        assert_eq!(clamp_font_scale(999), 130);
    }

    #[test]
    fn old_config_without_font_fields_gets_defaults() {
        let raw = r#"{"auto_scan":true,"temp_unit":"F","color_mode":"light","accent_theme":"rose"}"#;
        let s: Settings = serde_json::from_str(raw).unwrap();
        assert_eq!(s.font_scale, 100);
        assert_eq!(s.font_family, "segoe");
        assert_eq!(s.background, "coil");
        assert_eq!(s.temp_unit, "F");
        assert_eq!(s.update_repo, DEFAULT_UPDATE_REPO);
        assert_eq!(s.shop_name, "");
    }

    #[test]
    fn shop_name_round_trip() {
        let s = Settings { shop_name: "R\u{e9}par & \"Fix\"".into(), ..Default::default() };
        let (back, damaged) = parse_settings(&serde_json::to_string(&s).unwrap());
        assert!(!damaged);
        assert_eq!(back.shop_name, s.shop_name);
    }

    #[test]
    fn corrupted_config_falls_back_to_defaults() {
        let (s, damaged) = parse_settings("{not json");
        assert!(damaged);
        assert_eq!(s.font_scale, 100);
        assert_eq!(s.color_mode, "dark");
        let (s, _) = parse_settings("");
        assert_eq!(s.font_family, "segoe");
    }

    #[test]
    fn one_bad_value_costs_only_itself() {
        let (s, damaged) = parse_settings(
            r#"{"shop_name":"Anna's","font_scale":"120","projects_dir":"D:\\Reports","auto_scan":3,"temp_unit":"F"}"#,
        );
        assert!(damaged);
        assert_eq!((s.shop_name.as_str(), s.projects_dir.as_str()), ("Anna's", "D:\\Reports"));
        assert_eq!((s.temp_unit.as_str(), s.font_scale, s.auto_scan), ("F", 100, true));
    }

    #[test]
    fn whole_file_writes_replace_and_report() {
        let dir = std::env::temp_dir().join(format!("sbr_write_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.json");
        write_whole(&file, "one").unwrap();
        write_whole(&file, "two").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "two");
        assert!(write_whole(&dir.join("missing").join("x.json"), "x").is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1); // no leftovers
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn config_with_bom_still_loads() {
        let (s, _) = parse_settings("\u{feff}{\"temp_unit\": \"F\", \"font_scale\": 120}");
        assert_eq!(s.temp_unit, "F");
        assert_eq!(s.font_scale, 120);
    }

    #[test]
    fn every_background_on_the_page_can_be_saved() {
        let page = include_str!("../../frontend/backdrops.js");
        for b in BACKGROUNDS {
            assert!(page.contains(&format!("    {b}: [\"")), "{b} has no drawing");
        }
        assert_eq!(page.matches(": [\"").count(), BACKGROUNDS.len(), "a drawing cannot be saved");
    }

    #[test]
    fn font_settings_round_trip() {
        let mut s = Settings::default();
        s.font_scale = 120;
        s.font_family = "consolas".into();
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.font_scale, 120);
        assert_eq!(back.font_family, "consolas");
    }
}