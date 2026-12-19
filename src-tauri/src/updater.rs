use serde::Serialize;
use serde_json::Value;
use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub download_url: String,
    pub asset_name: String,
    pub notes: String,
}

pub fn normalize_repo(raw: &str) -> Option<String> {
    let mut s = raw.trim().to_string();
    if s.is_empty() {
        return None;
    }
    for prefix in [
        "https://github.com/",
        "http://github.com/",
        "github.com/",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_string();
            break;
        }
    }
    let s = s.trim_matches('/').trim_end_matches(".git");
    let mut parts = s.split('/');
    let owner = parts.next()?.trim();
    let repo = parts.next()?.trim();
    if owner.is_empty() || repo.is_empty() || parts.next().is_some() {
        return None;
    }
    let ok_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    if !owner.chars().all(ok_char) || !repo.chars().all(ok_char) {
        return None;
    }
    Some(format!("{}/{}", owner, repo))
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split('-')
        .next()
        .unwrap_or("")
        .trim();
    let mut nums = cleaned.split('.').map(|p| p.parse::<u64>().ok());
    let major = nums.next()??;
    let minor = nums.next().unwrap_or(Some(0))?;
    let patch = nums.next().unwrap_or(Some(0))?;
    Some((major, minor, patch))
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

fn pick_best_asset(assets: &[Value]) -> (String, String) {
    let mut candidates: Vec<(i32, String, String)> = Vec::new();
    for a in assets {
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let url = a
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if name.is_empty() || !url.starts_with("https://") {
            continue;
        }
        let low = name.to_lowercase();
        let score = if cfg!(target_os = "windows") {
            if low.ends_with("-setup.exe") {
                100
            } else if low.ends_with(".msi") {
                80
            } else if low.ends_with(".exe") {
                60
            } else {
                0
            }
        } else if low.ends_with(".appimage") {
            100
        } else if low.ends_with(".deb") {
            80
        } else if low.ends_with(".rpm") {
            60
        } else {
            0
        };
        if score > 0 {
            candidates.push((score, name.to_string(), url.to_string()));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    if let Some((_, name, url)) = candidates.into_iter().next() {
        (name, url)
    } else {
        (String::new(), String::new())
    }
}

pub fn check_github_release(repo_input: &str, current_version: &str) -> Result<UpdateInfo, String> {
    let repo = normalize_repo(repo_input)
        .ok_or_else(|| "Enter a valid GitHub repo (example: username/SB-Reader)".to_string())?;
    let api_url = format!("https://api.github.com/repos/{}/releases/latest", repo);
    let resp = ureq::get(&api_url)
        .set("User-Agent", &format!("SB-Reader/{}", current_version))
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(10))
        .call()
        .map_err(|e| format!("Update check failed: {}", e))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| format!("Invalid GitHub response: {}", e))?;

    let tag = body
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if tag.is_empty() {
        return Err("No published GitHub releases found yet.".to_string());
    }

    let release_url = body
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let notes_raw = body
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let notes: String = notes_raw.chars().take(280).collect();

    let (asset_name, download_url) = body
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|arr| pick_best_asset(arr))
        .unwrap_or_default();

    let available = is_newer_version(&tag, current_version);
    Ok(UpdateInfo {
        available,
        current_version: current_version.to_string(),
        latest_version: tag,
        release_url,
        download_url,
        asset_name,
        notes,
    })
}

/// Setup flags for an in-app update: progress window only, keep the existing
/// install in place, reopen SB-Reader when done.
const SETUP_UPDATE_ARGS: [&str; 3] = ["/P", "/UPDATE", "/R"];

pub fn download_and_launch_installer(download_url: &str, asset_name: &str) -> Result<String, String> {
    if !download_url.starts_with("https://") {
        return Err("Update URL must use HTTPS.".to_string());
    }
    let clean_name = Path::new(asset_name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty() && !n.contains(".."))
        .unwrap_or("SB-Reader-Update.exe");

    let dl_dir = std::env::temp_dir().join("SB-Reader-Updates");
    fs::create_dir_all(&dl_dir).map_err(|e| format!("Cannot create temp folder: {}", e))?;
    let dest = dl_dir.join(clean_name);

    let resp = ureq::get(download_url)
        .set("User-Agent", "SB-Reader")
        .timeout(Duration::from_secs(180))
        .call()
        .map_err(|e| format!("Download failed: {}", e))?;

    let mut out = File::create(&dest).map_err(|e| format!("Cannot write installer: {}", e))?;
    let mut reader = resp.into_reader();
    io::copy(&mut reader, &mut out).map_err(|e| format!("Download interrupted: {}", e))?;
    drop(out);

    let dest_str = dest.to_string_lossy().to_string();
    if cfg!(target_os = "windows") {
        if clean_name.to_lowercase().ends_with(".msi") {
            Command::new("msiexec")
                .args(["/i", &dest_str])
                .spawn()
                .map_err(|e| format!("Could not launch MSI installer: {}", e))?;
        } else {
            Command::new(&dest)
                .args(SETUP_UPDATE_ARGS)
                .spawn()
                .map_err(|e| format!("Could not launch installer: {}", e))?;
        }
    } else {
        let _ = open::that(&dest);
    }

    Ok(dest_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // The setup EXE installs per user without an administrator prompt; the MSI
    // needs one, so it must never win when both are attached.
    #[cfg(windows)]
    #[test]
    fn updates_use_the_setup_exe() {
        let asset = |n: &str| json!({ "name": n, "browser_download_url": format!("https://x/{n}") });
        let assets = [
            asset("SB-Reader_9.0.0_x64_en-US.msi"),
            asset("SB-Reader_9.0.0_x64-setup.exe"),
        ];
        assert_eq!(pick_best_asset(&assets).0, "SB-Reader_9.0.0_x64-setup.exe");
    }
}
