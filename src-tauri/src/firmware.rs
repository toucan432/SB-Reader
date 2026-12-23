//! Finds and downloads the newest iOS for an iPhone, from Apple's own servers.
//!
//! Nothing here talks to a phone. The order is always:
//! 1. `newest` asks Apple's live version list what the newest iOS is for a model.
//!    The answer is never saved, so an old version cannot be offered later.
//! 2. `signing` asks Apple's signing server whether that version can still be
//!    installed, before anyone downloads several GB.
//! 3. `download` fetches the file, can be stopped and resumed, and only hands it
//!    over once its size and checksum match what Apple published.

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use sha2::Sha256;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Apple's list of the newest software for every device, the one iTunes reads.
const VERSION_LIST: &str = "https://itunes.apple.com/WebObjects/MZStore.woa/wa/com.apple.jingle.appserver.client.MZITunesClientCheck/version";
/// The list is about 6 MB; anything far larger is not the list.
const MAX_LIST: u64 = 64 * 1024 * 1024;
/// Room to leave on the disk after the download.
const SPARE_ROOM: u64 = 2 * 1024 * 1024 * 1024;
const AGENT: &str = "SB-Reader";

#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// No internet, or Apple's server did not answer.
    Offline(String),
    /// Apple lists no iOS for this model.
    UnknownModel(String),
    /// Apple's answer was not in the expected form, so it is not used.
    BadAnswer(String),
    /// The address does not belong to Apple.
    NotApple(String),
    NoRoom {
        need: u64,
        free: u64,
    },
    Disk(String),
    /// The finished file is not the one Apple published. It has been removed.
    Damaged,
    Cancelled,
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fail::Offline(e) => write!(f, "Could not reach Apple's servers. Check the internet connection and try again. ({e})"),
            Fail::UnknownModel(m) => write!(f, "Apple does not list an iOS version for {m}."),
            Fail::BadAnswer(e) => write!(f, "Apple's answer could not be understood, so nothing was downloaded. ({e})"),
            Fail::NotApple(u) => write!(f, "The download address is not an Apple server, so it was not used. ({u})"),
            Fail::NoRoom { need, free } => write!(
                f,
                "Not enough free disk space: {:.1} GB needed, {:.1} GB free.",
                gb(*need),
                gb(*free)
            ),
            Fail::Disk(e) => write!(f, "The file could not be saved. ({e})"),
            Fail::Damaged => write!(f, "The download did not match Apple's checksum, so it was deleted. Please download it again."),
            Fail::Cancelled => write!(f, "The download was stopped. It can continue where it left off."),
        }
    }
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / 1_000_000_000.0
}

/// One iOS version for one model, as Apple publishes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub model: String,
    pub version: String,
    pub build: String,
    pub url: String,
    pub size: u64,
    pub sha1: Option<String>,
    pub sha256: Option<String>,
}

/// Whether Apple still lets this version be installed.
#[derive(Debug, Clone, PartialEq)]
pub enum Signing {
    Yes,
    No,
    /// Apple's server did not give a clear answer. Not the same as yes.
    Unclear(String),
}

/// Looks up the newest iOS for a model such as "iPhone12,1", live from Apple.
pub fn newest(model: &str) -> Result<Release, Fail> {
    let answer = agent()
        .get(VERSION_LIST)
        .set("User-Agent", AGENT)
        .set("Cache-Control", "no-cache")
        .timeout(Duration::from_secs(60))
        .call()
        .map_err(|e| Fail::Offline(short(&e)))?;
    check_address(answer.get_url())?;
    let mut list = Vec::new();
    answer
        .into_reader()
        .take(MAX_LIST)
        .read_to_end(&mut list)
        .map_err(|e| Fail::Offline(e.to_string()))?;
    let mut release = pick_newest(&list, model)?;
    check_address(&release.url)?;
    add_file_details(&mut release)?;
    Ok(release)
}

/// Reads the size and checksum Apple's download server gives for the file.
fn add_file_details(release: &mut Release) -> Result<(), Fail> {
    let head = agent()
        .head(&release.url)
        .set("User-Agent", AGENT)
        .timeout(Duration::from_secs(30))
        .call()
        .map_err(|e| Fail::Offline(short(&e)))?;
    check_address(head.get_url())?;
    release.size = head
        .header("Content-Length")
        .and_then(|v| v.parse().ok())
        .filter(|size| *size > 0)
        .ok_or_else(|| Fail::BadAnswer("no file size".into()))?;
    release.sha256 = head
        .header("x-amz-meta-digest-sha256")
        .and_then(|v| hex(v, 64));
    if release.sha1.is_none() && release.sha256.is_none() {
        return Err(Fail::BadAnswer("no checksum".into()));
    }
    Ok(())
}

/// Finds the highest version Apple lists for a model. The list names each file
/// many times (once per version the phone may have now), so all are compared.
fn pick_newest(list: &[u8], model: &str) -> Result<Release, Fail> {
    let list = plist::Value::from_reader(io::Cursor::new(list))
        .map_err(|_| Fail::BadAnswer("version list".into()))?;
    let groups = list
        .as_dictionary()
        .and_then(|d| d.get("MobileDeviceSoftwareVersionsByVersion"))
        .and_then(|v| v.as_dictionary())
        .ok_or_else(|| Fail::BadAnswer("version list".into()))?;
    let mut found = Vec::new();
    for (_, group) in groups {
        let device = group
            .as_dictionary()
            .and_then(|g| g.get("MobileDeviceSoftwareVersions"))
            .and_then(|v| v.as_dictionary())
            .and_then(|devices| devices.get(model));
        if let Some(device) = device {
            collect(device, model, &mut found);
        }
    }
    found
        .into_iter()
        .max_by(|a, b| {
            (version_key(&a.version), build_key(&a.build))
                .cmp(&(version_key(&b.version), build_key(&b.build)))
        })
        .ok_or_else(|| Fail::UnknownModel(model.to_string()))
}

fn collect(value: &plist::Value, model: &str, found: &mut Vec<Release>) {
    let Some(entry) = value.as_dictionary() else {
        return;
    };
    let text = |key: &str| entry.get(key).and_then(|v| v.as_string()).map(str::trim);
    if let (Some(version), Some(build), Some(url)) = (
        text("ProductVersion"),
        text("BuildVersion"),
        text("FirmwareURL"),
    ) {
        found.push(Release {
            model: model.to_string(),
            version: version.to_string(),
            build: build.to_string(),
            url: url.to_string(),
            size: 0,
            sha1: text("FirmwareSHA1").and_then(|v| hex(v, 40)),
            sha256: None,
        });
        return;
    }
    for (_, inner) in entry {
        collect(inner, model, found);
    }
}

/// "27.10" is newer than "27.3", so versions are compared number by number.
fn version_key(version: &str) -> Vec<u32> {
    let mut key: Vec<u32> = version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    while key.last() == Some(&0) {
        key.pop();
    }
    key
}

/// Splits a build such as "24C69" into 24, "C", 69 and any ending.
fn build_key(build: &str) -> (u32, String, u32, String) {
    let digits = |s: &str| s.chars().take_while(|c| c.is_ascii_digit()).count();
    let (major, rest) = build.split_at(digits(build));
    let letters = rest.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    let (letter, rest) = rest.split_at(letters);
    let (minor, ending) = rest.split_at(digits(rest));
    (
        major.parse().unwrap_or(0),
        letter.to_string(),
        minor.parse().unwrap_or(0),
        ending.to_string(),
    )
}

fn hex(text: &str, len: usize) -> Option<String> {
    let text = text.trim();
    (text.len() == len && text.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| text.to_ascii_lowercase())
}

/// Only secure addresses on Apple's own domains are ever used.
fn check_address(url: &str) -> Result<(), Fail> {
    let host = url
        .strip_prefix("https://")
        .map(|rest| rest.split(['/', '?', '#']).next().unwrap_or(""))
        .filter(|host| {
            host.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        })
        .map(str::to_ascii_lowercase);
    match host {
        Some(h)
            if h == "apple.com" || h.ends_with(".apple.com") || h.ends_with(".cdn-apple.com") =>
        {
            Ok(())
        }
        _ => Err(Fail::NotApple(url.chars().take(120).collect())),
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .https_only(true)
        .build()
}

fn short(error: &ureq::Error) -> String {
    match error {
        ureq::Error::Status(code, _) => format!("error {code}"),
        ureq::Error::Transport(t) => t.kind().to_string(),
    }
}

/// Asks Apple whether a version can still be installed on this kind of phone.
/// `board` and `chip` name the kind of phone. The phone number in the request
/// (ECID) is made up, so nothing about the user's own phone is sent.
pub fn signing(release: &Release, board: u64, chip: u64) -> Result<Signing, Fail> {
    check_address(&release.url)?;
    let manifest = read_manifest(RemoteFile::new(&release.url, release.size))?;
    let identity = idevice::tss::select_build_identity(&manifest, board, chip, Some("Erase"))
        .map_err(|_| Fail::BadAnswer("the file is not for this phone".into()))?;
    let rules = plist::Value::Dictionary(
        [
            ("ApProductionMode", true),
            ("ApSecurityMode", true),
            ("ApSupportsImg4", true),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), plist::Value::Boolean(v)))
        .collect(),
    );
    let rules = rules.as_dictionary().expect("a dictionary was just made");
    let mut request = idevice::tss::TSSRequest::new();
    request.set_ap_img4_ticket(true);
    request.add_common_tags(
        board,
        chip,
        made_up_ecid(),
        Some(vec![0; 32]),
        Some(vec![0; 20]),
    );
    request.add_ap_tags(identity);
    request
        .add_ap_manifest_tags(identity, rules)
        .map_err(|_| Fail::BadAnswer("the file has no part list".into()))?;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Fail::Offline(e.to_string()))?;
    let answer = runtime
        .block_on(async { tokio::time::timeout(Duration::from_secs(45), request.send()).await });
    Ok(match answer {
        Err(_) => Signing::Unclear("no answer in time".into()),
        Ok(Ok(reply)) => match reply.as_dictionary().map(idevice::tss::extract_img4_ticket) {
            Some(Ok(_)) => Signing::Yes,
            _ => Signing::Unclear("no ticket in the answer".into()),
        },
        Ok(Err(e)) => refused(&e.to_string()),
    })
}

/// Status 94 is Apple's "this device isn't eligible for the requested build".
pub fn refused(error: &str) -> Signing {
    let status: Option<String> = error
        .split("STATUS=")
        .nth(1)
        .map(|rest| rest.chars().take_while(|c| c.is_ascii_digit()).collect());
    match status.as_deref() {
        Some("94") => Signing::No,
        Some(code) => Signing::Unclear(format!("status {code}")),
        None => Signing::Unclear("no answer".into()),
    }
}

fn made_up_ecid() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    (now & 0x000F_FFFF_FFFF_FFFF) | 1
}

/// Reads the list of parts inside a firmware file (it is a ZIP).
fn read_manifest(file: impl Read + Seek) -> Result<plist::Dictionary, Fail> {
    let bad = |e: String| Fail::BadAnswer(format!("firmware file: {e}"));
    let mut zip = zip::ZipArchive::new(file).map_err(|e| bad(e.to_string()))?;
    let part = zip
        .by_name("BuildManifest.plist")
        .map_err(|e| bad(e.to_string()))?;
    let mut bytes = Vec::new();
    part.take(MAX_LIST)
        .read_to_end(&mut bytes)
        .map_err(|e| bad(e.to_string()))?;
    plist::Value::from_reader(io::Cursor::new(bytes))
        .ok()
        .and_then(plist::Value::into_dictionary)
        .ok_or_else(|| bad("part list".into()))
}

/// Reads small pieces of a file on Apple's server, so the part list can be
/// checked without downloading several GB.
struct RemoteFile {
    url: String,
    size: u64,
    at: u64,
    piece_start: u64,
    piece: Vec<u8>,
    agent: ureq::Agent,
}

impl RemoteFile {
    const PIECE: u64 = 512 * 1024;

    fn new(url: &str, size: u64) -> Self {
        Self {
            url: url.to_string(),
            size,
            at: 0,
            piece_start: 0,
            piece: Vec::new(),
            agent: agent(),
        }
    }

    fn fetch(&mut self) -> io::Result<()> {
        let start = self.at / Self::PIECE * Self::PIECE;
        let end = (start + Self::PIECE).min(self.size) - 1;
        let answer = self
            .agent
            .get(&self.url)
            .set("User-Agent", AGENT)
            .set("Range", &format!("bytes={start}-{end}"))
            .call()
            .map_err(|e| io::Error::other(short(&e)))?;
        if answer.status() != 206 {
            return Err(io::Error::other("the server sent the whole file"));
        }
        let mut piece = Vec::new();
        answer
            .into_reader()
            .take(Self::PIECE)
            .read_to_end(&mut piece)?;
        if piece.len() as u64 != end - start + 1 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.piece_start = start;
        self.piece = piece;
        Ok(())
    }
}

impl Read for RemoteFile {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.size || out.is_empty() {
            return Ok(0);
        }
        let held = self.piece_start..self.piece_start + self.piece.len() as u64;
        if !held.contains(&self.at) {
            self.fetch()?;
        }
        let from = (self.at - self.piece_start) as usize;
        let count = out.len().min(self.piece.len() - from);
        out[..count].copy_from_slice(&self.piece[from..from + count]);
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for RemoteFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => i128::from(n),
            SeekFrom::End(n) => i128::from(self.size) + i128::from(n),
            SeekFrom::Current(n) => i128::from(self.at) + i128::from(n),
        };
        self.at = u64::try_from(target).map_err(|_| io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

/// Downloads a release into `folder` and returns the checked file.
/// `progress` gets the bytes done and the total. Setting `stop` ends the
/// download and keeps what has arrived, so the next call continues from there.
pub fn download(
    release: &Release,
    folder: &Path,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf, Fail> {
    check_address(&release.url)?;
    fetch_checked(
        &agent(),
        release,
        folder,
        free_space(folder),
        stop,
        progress,
    )
}

fn fetch_checked(
    agent: &ureq::Agent,
    release: &Release,
    folder: &Path,
    free: Option<u64>,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf, Fail> {
    if release.size == 0 || (release.sha1.is_none() && release.sha256.is_none()) {
        return Err(Fail::BadAnswer("no size or checksum".into()));
    }
    let disk = |e: io::Error| Fail::Disk(e.to_string());
    fs::create_dir_all(folder).map_err(disk)?;
    let name = file_name(release);
    let done = folder.join(&name);
    let part = folder.join(format!("{name}.part"));

    // A finished file from before is checked again, never trusted by its name.
    if done.is_file() {
        if matches(&done, release, stop)? {
            return Ok(done);
        }
        fs::remove_file(&done).map_err(disk)?;
    }

    let mut have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > release.size {
        fs::remove_file(&part).map_err(disk)?;
        have = 0;
    }
    let need = release.size - have + SPARE_ROOM;
    if let Some(free) = free.filter(|free| *free < need) {
        return Err(Fail::NoRoom { need, free });
    }
    if have < release.size {
        fetch(agent, release, &part, have, stop, progress)?;
    }
    if !matches(&part, release, stop)? {
        fs::remove_file(&part).map_err(disk)?;
        return Err(Fail::Damaged);
    }
    fs::rename(&part, &done).map_err(disk)?;
    Ok(done)
}

fn fetch(
    agent: &ureq::Agent,
    release: &Release,
    part: &Path,
    mut have: u64,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(), Fail> {
    let disk = |e: io::Error| Fail::Disk(e.to_string());
    let mut request = agent.get(&release.url).set("User-Agent", AGENT);
    if have > 0 {
        request = request.set("Range", &format!("bytes={have}-"));
    }
    let answer = request.call().map_err(|e| Fail::Offline(short(&e)))?;
    let continues = answer.status() == 206
        && answer
            .header("Content-Range")
            .is_some_and(|r| r.starts_with(&format!("bytes {have}-")));
    if !continues {
        // The server is sending the file from the start, so start over too.
        have = 0;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(part)
        .map_err(disk)?;
    file.set_len(have).map_err(disk)?;
    file.seek(SeekFrom::End(0)).map_err(disk)?;

    let mut from = answer.into_reader();
    let mut block = vec![0u8; 256 * 1024];
    progress(have, release.size);
    while have < release.size {
        if stop.load(Ordering::Relaxed) {
            return Err(Fail::Cancelled);
        }
        let count = from
            .read(&mut block)
            .map_err(|e| Fail::Offline(e.to_string()))?;
        if count == 0 {
            return Err(Fail::Offline("the connection was cut off".into()));
        }
        let count = count.min((release.size - have) as usize);
        file.write_all(&block[..count]).map_err(disk)?;
        have += count as u64;
        progress(have, release.size);
    }
    file.sync_all().map_err(disk)
}

/// How much of a release is already in `folder`, in bytes.
pub fn progress_on_disk(release: &Release, folder: &Path) -> u64 {
    let name = file_name(release);
    let size = |name: &str| fs::metadata(folder.join(name)).map(|m| m.len()).ok();
    size(&name)
        .or_else(|| size(&format!("{name}.part")))
        .unwrap_or(0)
}

/// Checks a downloaded file against what Apple published.
pub fn verify(path: &Path, release: &Release) -> Result<bool, Fail> {
    if release.sha1.is_none() && release.sha256.is_none() {
        return Err(Fail::BadAnswer("no checksum".into()));
    }
    matches(path, release, &AtomicBool::new(false))
}

/// Compares a file with the size and every checksum Apple published for it.
fn matches(path: &Path, release: &Release, stop: &AtomicBool) -> Result<bool, Fail> {
    let disk = |e: io::Error| Fail::Disk(e.to_string());
    let mut file = File::open(path).map_err(disk)?;
    if file.metadata().map_err(disk)?.len() != release.size {
        return Ok(false);
    }
    let (mut one, mut two) = (Sha1::new(), Sha256::new());
    let mut block = vec![0u8; 1024 * 1024];
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(Fail::Cancelled);
        }
        let count = file.read(&mut block).map_err(disk)?;
        if count == 0 {
            break;
        }
        if release.sha1.is_some() {
            one.update(&block[..count]);
        }
        if release.sha256.is_some() {
            two.update(&block[..count]);
        }
    }
    let same = |want: &Option<String>, got: String| want.as_ref().is_none_or(|w| *w == got);
    Ok(same(&release.sha1, format!("{:x}", one.finalize()))
        && same(&release.sha256, format!("{:x}", two.finalize())))
}

/// A name of our own making: nothing from the web ends up in a path.
/// Models that share a file, like both kinds of iPhone 8, share the name too.
pub fn file_name(release: &Release) -> String {
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    // The checksum keeps a leftover from a different file from being continued.
    let mark: String = release
        .sha1
        .as_ref()
        .or(release.sha256.as_ref())
        .map(|s| s.chars().take(8).collect())
        .unwrap_or_default();
    format!(
        "iOS_{}_{}_{}.ipsw",
        clean(&release.version),
        clean(&release.build),
        clean(&mark)
    )
}

/// Free bytes on the drive that holds `folder`, if the system can tell.
#[cfg(windows)]
pub fn free_space(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            folder: *const u16,
            free_to_user: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    // The folder may not exist yet, so ask about the nearest one that does.
    let folder = folder.ancestors().find(|p| p.is_dir())?;
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
pub fn free_space(_folder: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    const LIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>MobileDeviceSoftwareVersionsByVersion</key><dict>
 <key>16</key><dict><key>MobileDeviceSoftwareVersions</key><dict><key>iPhone12,1</key><dict>
   <key>17A577</key><dict><key>Restore</key><dict>
    <key>ProductVersion</key><string>27.3</string><key>BuildVersion</key><string>24C69</string>
    <key>FirmwareURL</key><string>https://updates.cdn-apple.com/old.ipsw</string></dict></dict>
 </dict></dict></dict>
 <key>17</key><dict><key>MobileDeviceSoftwareVersions</key><dict><key>iPhone12,1</key><dict>
   <key>17A844</key><dict><key>SameAs</key><string>17A577</string></dict>
   <key>Unknown</key><dict><key>Universal</key><dict><key>Restore</key><dict>
    <key>ProductVersion</key><string>27.10</string><key>BuildVersion</key><string>24L5</string>
    <key>FirmwareSHA1</key><string>AFC933744A40943B3199AC53066C2319BDF4583C</string>
    <key>FirmwareURL</key><string>https://updates.cdn-apple.com/new.ipsw</string></dict></dict></dict>
 </dict></dict></dict>
</dict></dict></plist>"#;

    #[test]
    fn picks_the_highest_version_not_the_first() {
        let r = pick_newest(LIST.as_bytes(), "iPhone12,1").unwrap();
        assert_eq!((r.version.as_str(), r.build.as_str()), ("27.10", "24L5"));
        assert_eq!(r.url, "https://updates.cdn-apple.com/new.ipsw");
        assert_eq!(
            r.sha1.as_deref(),
            Some("afc933744a40943b3199ac53066c2319bdf4583c")
        );
    }

    #[test]
    fn unknown_models_and_broken_lists_are_errors() {
        assert_eq!(
            pick_newest(LIST.as_bytes(), "iPhone99,9"),
            Err(Fail::UnknownModel("iPhone99,9".into()))
        );
        assert!(matches!(
            pick_newest(b"<html>sign in to wifi</html>", "iPhone12,1"),
            Err(Fail::BadAnswer(_))
        ));
        assert!(matches!(
            pick_newest(b"", "iPhone12,1"),
            Err(Fail::BadAnswer(_))
        ));
    }

    #[test]
    fn versions_and_builds_are_ordered_by_number() {
        assert!(version_key("27.10") > version_key("27.3"));
        assert!(version_key("27.3.1") > version_key("27.3"));
        assert_eq!(version_key("27.0"), version_key("27"));
        assert!(build_key("24C101") > build_key("24C69"));
        assert!(build_key("24D1") > build_key("24C999"));
    }

    #[test]
    fn only_apple_addresses_are_used() {
        for good in [
            "https://updates.cdn-apple.com/a.ipsw",
            "https://itunes.apple.com/x",
        ] {
            assert!(check_address(good).is_ok(), "{good}");
        }
        for bad in [
            "http://updates.cdn-apple.com/a.ipsw",
            "https://evilapple.com/a",
            "https://apple.com.evil.example/a",
            "https://updates.cdn-apple.com@evil.example/a",
            "https://evil.example/updates.cdn-apple.com",
            "https://evil.example#.apple.com",
            "",
        ] {
            assert!(check_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_a_clear_no_counts_as_not_signed() {
        assert_eq!(
            refused("(STATUS=94&MESSAGE=This device isn't eligible for the requested build.)"),
            Signing::No
        );
        assert!(matches!(
            refused("STATUS=128&MESSAGE=x"),
            Signing::Unclear(_)
        ));
        assert!(matches!(refused("connection reset"), Signing::Unclear(_)));
    }

    /// A small web server that stands in for Apple's. It can ignore resume
    /// requests, and cut the connection after a number of bytes.
    fn serve(
        body: Vec<u8>,
        resumes: bool,
        cut: Option<usize>,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    if stream.read(&mut byte).unwrap_or(0) == 0 {
                        break;
                    }
                    head.push(byte[0]);
                }
                let head = String::from_utf8_lossy(&head).to_string();
                let range = head
                    .lines()
                    .find_map(|l| l.strip_prefix("Range: bytes="))
                    .map(str::to_string);
                log.lock()
                    .unwrap()
                    .push(range.clone().unwrap_or_else(|| "all".into()));
                let from = range
                    .filter(|_| resumes)
                    .and_then(|r| r.split('-').next().unwrap_or("").parse::<usize>().ok())
                    .unwrap_or(0);
                let rest = &body[from..];
                let first = if from > 0 {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {from}-{}/{}\r\n",
                        body.len() - 1,
                        body.len()
                    )
                } else {
                    "HTTP/1.1 200 OK\r\n".to_string()
                };
                let _ = write!(
                    stream,
                    "{first}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    rest.len()
                );
                let end = cut.unwrap_or(rest.len()).min(rest.len());
                let _ = stream.write_all(&rest[..end]);
            }
        });
        (url, seen)
    }

    fn sample(url: &str, body: &[u8]) -> Release {
        Release {
            model: "iPhone12,1".into(),
            version: "27.3".into(),
            build: "24C69".into(),
            url: url.into(),
            size: body.len() as u64,
            sha1: Some(format!("{:x}", Sha1::digest(body))),
            sha256: Some(format!("{:x}", Sha256::digest(body))),
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sbr-fw-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn body() -> Vec<u8> {
        (0..3_000_000u32).map(|n| (n % 251) as u8).collect()
    }

    fn get(release: &Release, dir: &Path, stop: &AtomicBool) -> Result<PathBuf, Fail> {
        let plain = ureq::AgentBuilder::new().build();
        fetch_checked(&plain, release, dir, None, stop, &mut |_, _| {})
    }

    #[test]
    fn a_good_download_is_kept_and_not_fetched_twice() {
        let (url, seen) = serve(body(), true, None);
        let (release, dir) = (sample(&url, &body()), folder("good"));
        let go = AtomicBool::new(false);
        let path = get(&release, &dir, &go).unwrap();
        assert_eq!(fs::read(&path).unwrap(), body());
        assert_eq!(get(&release, &dir, &go).unwrap(), path);
        assert_eq!(seen.lock().unwrap().len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_cut_download_continues_where_it_stopped() {
        let (cut_url, _) = serve(body(), true, Some(1_000_000));
        let dir = folder("resume");
        let go = AtomicBool::new(false);
        let mut release = sample(&cut_url, &body());
        assert!(matches!(get(&release, &dir, &go), Err(Fail::Offline(_))));
        let part = dir.join(format!("{}.part", file_name(&release)));
        let have = fs::metadata(&part).unwrap().len();
        assert!(have > 0 && have < release.size);

        let (url, seen) = serve(body(), true, None);
        release.url = url;
        let path = get(&release, &dir, &go).unwrap();
        assert_eq!(fs::read(path).unwrap(), body());
        assert_eq!(*seen.lock().unwrap(), vec![format!("{have}-")]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_server_that_cannot_resume_starts_over() {
        let (url, _) = serve(body(), false, None);
        let (release, dir) = (sample(&url, &body()), folder("restart"));
        fs::create_dir_all(&dir).unwrap();
        let part = dir.join(format!("{}.part", file_name(&release)));
        fs::write(&part, vec![9u8; 500_000]).unwrap();
        let path = get(&release, &dir, &AtomicBool::new(false)).unwrap();
        assert_eq!(fs::read(path).unwrap(), body());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_wrong_file_is_deleted_and_never_handed_over() {
        let mut wrong = body();
        wrong[1_500_000] ^= 1;
        let (url, _) = serve(wrong.clone(), true, None);
        let (release, dir) = (sample(&url, &body()), folder("wrong"));
        assert_eq!(
            get(&release, &dir, &AtomicBool::new(false)),
            Err(Fail::Damaged)
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

        // The same goes for a finished file that was changed on the disk.
        let (url, _) = serve(body(), true, None);
        let release = sample(&url, &body());
        fs::write(dir.join(file_name(&release)), &wrong).unwrap();
        let path = get(&release, &dir, &AtomicBool::new(false)).unwrap();
        assert_eq!(fs::read(path).unwrap(), body());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stopping_keeps_the_part_and_a_full_disk_downloads_nothing() {
        let (url, seen) = serve(body(), true, None);
        let (release, dir) = (sample(&url, &body()), folder("stop"));
        let stop = AtomicBool::new(false);
        let plain = ureq::AgentBuilder::new().build();
        let result = fetch_checked(&plain, &release, &dir, None, &stop, &mut |done, _| {
            if done > 500_000 {
                stop.store(true, Ordering::Relaxed);
            }
        });
        assert_eq!(result, Err(Fail::Cancelled));
        assert!(dir.join(format!("{}.part", file_name(&release))).is_file());

        let before = seen.lock().unwrap().len();
        let other = folder("full");
        let go = AtomicBool::new(false);
        let full = fetch_checked(&plain, &release, &other, Some(1000), &go, &mut |_, _| {});
        assert!(matches!(full, Err(Fail::NoRoom { free: 1000, .. })));
        assert_eq!(seen.lock().unwrap().len(), before);
        fs::remove_dir_all(dir).unwrap();
        let _ = fs::remove_dir_all(other);
    }

    #[test]
    fn file_names_cannot_leave_the_folder() {
        let mut release = sample("x", b"x");
        release.version = "..\\..\\evil/27".into();
        let name = file_name(&release);
        assert!(!name.contains(['\\', '/', ':']), "{name}");
    }

    #[cfg(windows)]
    #[test]
    fn free_space_is_known_even_before_the_folder_exists() {
        let missing = std::env::temp_dir().join("sbr-not-there").join("deeper");
        assert!(free_space(&missing).is_some_and(|free| free > 0));
    }

    /// Asks Apple for real, so it only runs when asked for:
    /// `cargo test --lib firmware -- --ignored --nocapture`
    /// It reads the version list and small pieces of each file, never a whole one.
    #[test]
    #[ignore = "needs the internet"]
    fn live_lookup() {
        // Model, board and chip.
        for (model, board, chip) in [
            ("iPhone8,1", 0x04, 0x8000),
            ("iPhone8,1", 0x04, 0x8003),
            ("iPhone8,2", 0x06, 0x8000),
            ("iPhone8,2", 0x06, 0x8003),
            ("iPhone10,4", 0x0A, 0x8015),
            ("iPhone12,1", 0x04, 0x8030),
            ("iPhone14,7", 0x18, 0x8110),
            ("iPhone15,4", 0x08, 0x8120),
            ("iPhone17,3", 0x08, 0x8140),
        ] {
            let release = newest(model).unwrap();
            let answer = signing(&release, board, chip).unwrap();
            // Apple answers "status 8" for A16 and newer chips when the ECID is
            // made up. That must stay unclear, never a yes or a no.
            match chip {
                chip if chip == 0x8120 || chip == 0x8140 => {
                    assert!(matches!(answer, Signing::Unclear(_)))
                }
                _ => assert_eq!(answer, Signing::Yes),
            }
            println!(
                "{model}: iOS {} ({}), {:.1} GB, sha1 {}, sha256 {}, signed: {:?}",
                release.version,
                release.build,
                gb(release.size),
                release.sha1.is_some(),
                release.sha256.is_some(),
                answer
            );
        }
    }

    /// An iOS version Apple stopped signing must come back as "no".
    #[test]
    #[ignore = "needs the internet"]
    fn live_old_version_is_refused() {
        let (Ok(url), Ok(size)) = (std::env::var("SBR_OLD_IPSW"), std::env::var("SBR_OLD_SIZE"))
        else {
            panic!("set SBR_OLD_IPSW and SBR_OLD_SIZE to an old iPhone12,1 file");
        };
        let mut release = sample(&url, b"");
        release.size = size.parse().unwrap();
        assert_eq!(signing(&release, 0x04, 0x8030), Ok(Signing::No));
    }
}
