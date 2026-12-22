use serde::Serialize;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{self, Read, Write};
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
    /// SHA-256 that GitHub lists for the file, in hex; empty if it lists none
    pub sha256: String,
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

/// Name, address and SHA-256 of the installer to use
fn pick_best_asset(assets: &[Value]) -> (String, String, String) {
    let mut candidates: Vec<(i32, String, String, String)> = Vec::new();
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
            let digest = a.get("digest").and_then(|v| v.as_str()).unwrap_or("");
            let sha256 = digest.strip_prefix("sha256:").unwrap_or("").to_lowercase();
            candidates.push((score, name.to_string(), url.to_string(), sha256));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates.into_iter().next().map(|(_, name, url, sha256)| (name, url, sha256)).unwrap_or_default()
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

    let (asset_name, download_url, sha256) = body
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
        sha256,
        notes,
    })
}

/// Setup flags for an in-app update: progress window only, keep the existing
/// install in place, reopen SB-Reader when done.
const SETUP_UPDATE_ARGS: [&str; 3] = ["/P", "/UPDATE", "/R"];

/// Copies everything and returns its SHA-256 in hex
fn copy_and_hash(from: &mut impl Read, to: &mut impl Write) -> io::Result<String> {
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        hash.update(&buf[..n]);
        to.write_all(&buf[..n])?;
    }
    to.flush()?;
    Ok(hash.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn download_and_launch_installer(
    download_url: &str,
    asset_name: &str,
    sha256: &str,
) -> Result<String, String> {
    if !download_url.starts_with("https://") {
        return Err("Update URL must use HTTPS.".to_string());
    }
    let clean_name = Path::new(asset_name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty() && !n.contains(".."))
        .unwrap_or("SB-Reader-Update.exe");

    let dl_dir = std::env::temp_dir().join("SB-Reader-Updates");
    let _ = fs::remove_dir_all(&dl_dir); // installers of earlier updates
    fs::create_dir_all(&dl_dir).map_err(|e| format!("Cannot create temp folder: {}", e))?;
    let dest = dl_dir.join(clean_name);

    // No limit on the total time: a slow line may take long, a dead one may not
    let resp = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .build()
        .get(download_url)
        .set("User-Agent", "SB-Reader")
        .call()
        .map_err(|e| format!("Download failed: {}", e))?;

    let mut out = File::create(&dest).map_err(|e| format!("Cannot write installer: {}", e))?;
    let mut reader = resp.into_reader();
    let got = copy_and_hash(&mut reader, &mut out);
    drop(out);
    let problem = match got {
        Err(e) => Some(format!("Download interrupted: {}", e)),
        Ok(hash) if !sha256.is_empty() && hash != sha256 => Some(
            "The downloaded update does not match the one on GitHub, so it was not installed. Try again.".to_string(),
        ),
        Ok(_) => None,
    };
    if let Some(msg) = problem {
        let _ = fs::remove_file(&dest);
        return Err(msg);
    }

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

    #[cfg(windows)]
    #[test]
    fn checksum_comes_with_the_installer() {
        let mut a = json!({ "name": "a-setup.exe", "browser_download_url": "https://x/a", "digest": "sha256:AB12" });
        assert_eq!(pick_best_asset(&[a.clone()]).2, "ab12");
        a["digest"] = Value::Null;
        assert_eq!(pick_best_asset(&[a]).2, "");
        assert_eq!(pick_best_asset(&[]), Default::default());
    }

    #[test]
    fn copies_and_hashes() {
        let mut out = Vec::new();
        let hash = copy_and_hash(&mut &b"abc"[..], &mut out).unwrap();
        assert_eq!(out, b"abc");
        assert_eq!(hash, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
