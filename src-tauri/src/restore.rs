//! Restores an iPhone to the newest iOS.
//!
//! The work is done by a second copy of the app without a window (`worker`), so
//! a crash cannot take the app down, and closing the app cannot cut a restore
//! short. Order of events, and what each stage means for the phone:
//! 1. `Untouched`: every check, the file, and Apple's permission for this phone.
//! 2. `Recovery`: the phone is in recovery mode. Its data is still there and the
//!    phone is started normally again if anything goes wrong.
//! 3. `Installing`: iOS is being written. From here it has to finish.
//!
//! Every phone has its own worker, which knows its phone by the chip's number
//! (ECID). Workers take turns with stage 2, see `Turn`.

use crate::apple::{self, Facts};
use crate::firmware::{self, Release, Signing};
use crate::recovery_usb;
use idevice::lockdown::LockdownClient;
use idevice::preboard_service::{PreboardServiceClient, StashbagOutcome};
use idevice::restore::{
    fdr::{FdrClient, FdrConnector, FDR_CTRL_PORT},
    img4, ipsw, progress_channel,
    recovery::RecoveryDevice,
    run_fdr_listener, run_restore, DataPortConnector, FilesystemImage, RecoveryTransport,
    RestoreContext, RestoreOptions, RestoreProgressEvent, RestoredClient,
};
use idevice::tss::{extract_img4_ticket, TSSRequest};
use idevice::usbmuxd::{Connection, UsbmuxdAddr};
use idevice::{Idevice, IdeviceError, IdeviceService};
use plist::Dictionary;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::future::Future;
use std::io::{BufRead, BufReader as StdReader, Write};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncSeekExt, BufReader};

pub const WORKER_ARG: &str = "--restore-worker";
const LABEL: &str = "SB-Reader";
const MIN_BATTERY: i64 = 30;
/// iPhones that can be flashed at the same time
pub const MAX_PHONES: usize = 4;
/// Some steps are silent for minutes, none for this long
const SILENCE: Duration = Duration::from_secs(30 * 60);
const BOOT_ARGS: &str = "rd=md0 nand-enable-reformat=1 -progress -restore";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    /// Keeps the data on the phone
    Update,
    /// Deletes everything on the phone
    Erase,
}

impl Choice {
    fn behavior(self) -> &'static str {
        match self {
            Choice::Update => "Update",
            Choice::Erase => "Erase",
        }
    }

    fn variant(self) -> &'static str {
        match self {
            Choice::Update => "Customer Upgrade Install",
            Choice::Erase => "Customer Erase Install",
        }
    }
}

// ---------------------------------------------------------------- models

/// Chip, board and model of the iPhones that can be restored: every one from the
/// iPhone 6 to the iPhone 14 Pro Max, as listed in Apple's own iOS files. The 6s
/// and the first SE were made with two chips, and each has its own part there.
const MODELS: &[(u64, u64, &str)] = &[
    (0x7000, 0x06, "iPhone7,2"),
    (0x7000, 0x04, "iPhone7,1"),
    (0x8000, 0x02, "iPhone8,4"),
    (0x8003, 0x02, "iPhone8,4"),
    (0x8010, 0x08, "iPhone9,1"),
    (0x8010, 0x0C, "iPhone9,3"),
    (0x8010, 0x0A, "iPhone9,2"),
    (0x8010, 0x0E, "iPhone9,4"),
    (0x8120, 0x0C, "iPhone15,2"),
    (0x8120, 0x0E, "iPhone15,3"),
    (0x8000, 0x04, "iPhone8,1"),
    (0x8003, 0x04, "iPhone8,1"),
    (0x8000, 0x06, "iPhone8,2"),
    (0x8003, 0x06, "iPhone8,2"),
    (0x8015, 0x02, "iPhone10,1"),
    (0x8015, 0x0A, "iPhone10,4"),
    (0x8015, 0x04, "iPhone10,2"),
    (0x8015, 0x0C, "iPhone10,5"),
    (0x8015, 0x06, "iPhone10,3"),
    (0x8015, 0x0E, "iPhone10,6"),
    (0x8020, 0x0E, "iPhone11,2"),
    (0x8020, 0x0A, "iPhone11,4"),
    (0x8020, 0x1A, "iPhone11,6"),
    (0x8020, 0x0C, "iPhone11,8"),
    (0x8030, 0x04, "iPhone12,1"),
    (0x8030, 0x06, "iPhone12,3"),
    (0x8030, 0x02, "iPhone12,5"),
    (0x8030, 0x10, "iPhone12,8"),
    (0x8101, 0x0A, "iPhone13,1"),
    (0x8101, 0x0C, "iPhone13,2"),
    (0x8101, 0x0E, "iPhone13,3"),
    (0x8101, 0x08, "iPhone13,4"),
    (0x8110, 0x0C, "iPhone14,2"),
    (0x8110, 0x0E, "iPhone14,3"),
    (0x8110, 0x08, "iPhone14,4"),
    (0x8110, 0x0A, "iPhone14,5"),
    (0x8110, 0x10, "iPhone14,6"),
    (0x8110, 0x18, "iPhone14,7"),
    (0x8110, 0x1A, "iPhone14,8"),
];

fn model_of(chip: u64, board: u64) -> Option<&'static str> {
    MODELS.iter().find(|m| (m.0, m.1) == (chip, board)).map(|m| m.2)
}

/// Models that were really flashed with SB-Reader. The page says so for the others.
const TRIED: &[&str] = &["iPhone10,1", "iPhone10,4"];

/// Models whose data is not risked before an erase has been tried on a real one
fn erase_only(model: &str) -> bool {
    model.starts_with("iPhone7,") || model.starts_with("iPhone9,") || matches!(model, "iPhone8,4" | "iPhone15,2" | "iPhone15,3")
}

/// The buttons that restart a phone from DFU mode
fn restart_buttons(chip: u64) -> &'static str {
    match chip {
        // A Home button that is a real button
        0x7000 | 0x8000 | 0x8003 => "hold the Home button and the side (or top) button together until the Apple logo shows",
        0x8010 => "hold volume down and the side button together until the Apple logo shows",
        _ => "press volume up, press volume down, then hold the side button until the Apple logo shows",
    }
}

// ---------------------------------------------------------------- what is plugged in

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Normal,
    Recovery,
    Dfu,
}

/// An iPhone a restore can act on.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub mode: Mode,
    pub model: String,
    pub ecid: u64,
    pub chip: u64,
    pub board: u64,
    pub serial: Option<String>,
    /// Only told by a phone that is switched on normally
    pub imei: Option<String>,
    pub udid: Option<String>,
    pub ios: Option<String>,
    pub battery: Option<i64>,
    /// None when the phone does not say
    pub find_my: Option<bool>,
}

impl Target {
    /// Enough of the serial number to tell phones apart
    fn serial_end(&self) -> Option<String> {
        let serial: Vec<char> = self.serial.as_ref()?.chars().collect();
        (serial.len() >= 4).then(|| serial[serial.len() - 4..].iter().collect())
    }

    /// What the page calls this phone
    pub fn id(&self) -> String {
        format!("{:016X}", self.ecid)
    }

    /// A message that says which phone it is about, when there are more
    fn said(&self, phones: usize, why: String) -> String {
        if phones < 2 {
            return why;
        }
        let end = self.serial_end().map(|s| format!(", serial number ending in {s}")).unwrap_or_default();
        format!("{}{end}: {why}", apple::marketing_name(&self.model))
    }

    pub fn payload(&self) -> Value {
        json!({
            "mode": self.mode,
            "name": apple::marketing_name(&self.model),
            "id": self.id(),
            "serial_end": self.serial_end(),
            "imei": self.imei,
            "ios": self.ios,
            "battery": self.battery,
            "find_my": self.find_my,
            "tried": TRIED.contains(&self.model.as_str()),
            "update_block": self.problem(Choice::Update),
            "erase_block": self.problem(Choice::Erase),
        })
    }

    /// Why this phone cannot be restored now, if there is a reason.
    pub fn problem(&self, choice: Choice) -> Option<String> {
        if model_of(self.chip, self.board) != Some(self.model.as_str()) {
            return Some("SB-Reader can restore the iPhone 6 to the iPhone 14 Pro Max for now.".into());
        }
        if choice == Choice::Update && erase_only(&self.model) {
            return Some("Keep data is not ready for this model yet.".into());
        }
        if choice == Choice::Update && self.mode != Mode::Normal {
            return Some(
                "To keep the data, the iPhone has to be switched on normally. Try Exit recovery first.".into(),
            );
        }
        if self.mode == Mode::Normal {
            match self.battery {
                None => return Some("The battery level could not be read. Unlock the iPhone and check again.".into()),
                Some(b) if b < MIN_BATTERY => {
                    return Some(format!("The battery is at {b}%. Charge it to at least {MIN_BATTERY}%, then press Check again."))
                }
                _ => {}
            }
        }
        if choice == Choice::Erase && self.find_my == Some(true) {
            return Some(
                "Find My is on, so the iPhone would be locked to its owner's Apple Account after the erase. Turn it off on the phone first: Settings, the name at the top, Find My. Then press Check again.".into(),
            );
        }
        None
    }
}

/// Every iPhone that is plugged in, or what to do about one that cannot be read.
pub fn targets() -> Vec<Result<Target, String>> {
    let normal = apple::connected();
    // Reading takes a second or two each, so read them side by side
    let mut all: Vec<_> = std::thread::scope(|s| {
        let reads: Vec<_> = normal
            .iter()
            .map(|(udid, ready)| {
                s.spawn(move || match ready {
                    true => apple::facts(udid).map(from_facts),
                    false => Err(apple::hint(udid).1.to_string()),
                })
            })
            .collect();
        reads.into_iter().map(|r| r.join().unwrap_or_else(|_| Err("The iPhone could not be read.".into()))).collect()
    });
    all.extend(recovery_usb::list().into_iter().map(|w| {
        Ok(Target {
            mode: if w.dfu { Mode::Dfu } else { Mode::Recovery },
            model: model_of(w.chip, w.board).unwrap_or_default().to_string(),
            ecid: w.ecid,
            chip: w.chip,
            board: w.board,
            serial: w.serial,
            imei: None,
            udid: None,
            ios: None,
            battery: None,
            find_my: None,
        })
    }));
    all
}

fn from_facts(f: Facts) -> Target {
    Target {
        mode: Mode::Normal,
        model: f.model,
        ecid: f.ecid,
        chip: f.chip,
        board: f.board,
        serial: (!f.serial.is_empty()).then_some(f.serial),
        imei: f.imei,
        udid: Some(f.udid),
        ios: f.ios,
        battery: f.battery,
        find_my: f.find_my,
    }
}

/// The phones on screen
static SHOWN: Mutex<Vec<Target>> = Mutex::new(Vec::new());

/// Looks at every phone again, for the page.
pub fn check() -> Result<Value, String> {
    if running() {
        return Err("An iPhone is being restored.".into());
    }
    let found = targets();
    let list: Vec<Value> = found
        .iter()
        .map(|f| match f {
            Ok(t) => t.payload(),
            Err(why) => json!({ "error": why }),
        })
        .collect();
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = found.into_iter().flatten().collect();
    Ok(json!({ "phones": list, "max": MAX_PHONES }))
}

pub fn shown(id: &str) -> Result<Target, String> {
    let shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    shown.iter().find(|t| t.id() == id).cloned().ok_or_else(|| "Check the iPhone first.".to_string())
}

// ---------------------------------------------------------------- download

pub fn home() -> Result<PathBuf, String> {
    dirs::data_local_dir()
        .map(|d| d.join("SB-Reader"))
        .ok_or_else(|| "The app's folder could not be found.".to_string())
}

fn ios_folder() -> Result<PathBuf, String> {
    Ok(home()?.join("iOS"))
}

/// The newest iOS for the phone, and whether Apple still allows it.
pub fn latest(target: &Target) -> Result<Value, String> {
    let release = firmware::newest(&target.model).map_err(|e| e.to_string())?;
    let signing = firmware::signing(&release, target.board, target.chip).map_err(|e| e.to_string())?;
    let folder = ios_folder()?;
    Ok(json!({
        "version": release.version,
        "file": firmware::file_name(&release),
        "size": release.size,
        "have": firmware::progress_on_disk(&release, &folder),
        "free": firmware::free_space(&folder),
        "signed": match &signing { Signing::Yes => "yes", Signing::No => "no", Signing::Unclear(_) => "unclear" },
    }))
}

static STOP_DOWNLOAD: AtomicBool = AtomicBool::new(false);
static DOWNLOADING: AtomicBool = AtomicBool::new(false);

pub fn stop_download() {
    STOP_DOWNLOAD.store(true, Ordering::SeqCst);
}

pub fn stopping() -> bool {
    STOP_DOWNLOAD.load(Ordering::SeqCst)
}

/// The Download only button
pub fn download(target: &Target, say: Say) -> Result<(), String> {
    STOP_DOWNLOAD.store(false, Ordering::Relaxed);
    fetch(target, say)
}

/// Fetches the newest iOS, or checks the file that is already there. Reports the
/// text to show, and the percentage while downloading.
fn fetch(target: &Target, say: Say) -> Result<(), String> {
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return Err("iOS is already being downloaded.".into());
    }
    let _clear = Clear(&DOWNLOADING);
    say(json!({ "stage": Stage::Untouched, "text": "Asking Apple for the newest iOS" }));
    let release = firmware::newest(&target.model).map_err(|e| e.to_string())?;
    let signing = firmware::signing(&release, target.board, target.chip).map_err(|e| e.to_string())?;
    if signing == Signing::No {
        return Err("Apple does not allow this iOS version right now. Try again later.".into());
    }
    let checking = json!({ "stage": Stage::Untouched, "text": "Checking the iOS file", "can_stop": true });
    say(checking.clone());
    let folder = ios_folder()?;
    let (mut pace, mut shown, mut most, mut tries) = (Pace::default(), None::<Instant>, 0, 0);
    loop {
        let result = firmware::download(&release, &folder, &STOP_DOWNLOAD, &mut |done, total| {
            if done > most {
                (most, tries) = (done, 0);
            }
            if done == total {
                say(checking.clone());
            } else if shown.is_none_or(|t| t.elapsed() >= Duration::from_millis(500)) {
                shown = Some(Instant::now());
                let speed = pace.speed(Instant::now(), done);
                say(json!({
                    "stage": Stage::Untouched,
                    "text": format!("Downloading iOS {}", release.version),
                    "detail": download_detail(done, total, speed),
                    "percent": done * 100 / total,
                    "can_stop": true,
                    "download": true,
                }));
            }
        });
        match result {
            Ok(_) => break,
            // What has arrived is kept, so go on from there when the internet is back
            Err(firmware::Fail::Offline(_)) if tries < RETRIES && !STOP_DOWNLOAD.load(Ordering::Relaxed) => {
                tries += 1;
                (pace, shown) = (Pace::default(), None);
                say(json!({
                    "stage": Stage::Untouched,
                    "text": "The internet connection was lost",
                    "detail": format!("Trying again, {tries} of {RETRIES}. Nothing that was downloaded is lost."),
                    "can_stop": true,
                }));
                for _ in 0..25 {
                    if !STOP_DOWNLOAD.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    if STOP_DOWNLOAD.load(Ordering::Relaxed) {
        return Err(firmware::Fail::Cancelled.to_string());
    }
    Ok(())
}

/// Tries in a row without a single new byte
pub const RETRIES: u32 = 12;

/// Speed over the last ten seconds
#[derive(Default)]
pub struct Pace(std::collections::VecDeque<(Instant, u64)>);

impl Pace {
    /// Bytes per second, once there is enough to tell
    pub fn speed(&mut self, now: Instant, done: u64) -> Option<u64> {
        self.0.push_back((now, done));
        while self.0.len() > 2 && now - self.0[0].0 > Duration::from_secs(10) {
            self.0.pop_front();
        }
        let (since, before) = self.0[0];
        let secs = (now - since).as_secs_f64();
        (secs >= 2.0).then(|| (done.saturating_sub(before) as f64 / secs) as u64)
    }
}

pub fn download_detail(done: u64, total: u64, speed: Option<u64>) -> String {
    let mut text = format!("{:.2} of {:.2} GB", done as f64 / 1e9, total as f64 / 1e9);
    if let Some(speed) = speed.filter(|s| *s > 0) {
        let left = match (total.saturating_sub(done) / speed).div_ceil(60) {
            0 | 1 => "less than a minute left".to_string(),
            m if m < 60 => format!("about {m} minutes left"),
            m => format!("about {} h {} min left", m / 60, m % 60),
        };
        text += &format!(", {:.1} MB/s, {left}", speed as f64 / 1e6);
    }
    text
}

// ---------------------------------------------------------------- starting the worker

/// Everything the worker needs. Sent through a pipe, never written to disk.
#[derive(Serialize, Deserialize)]
struct Job {
    choice: Choice,
    release: Release,
    file: PathBuf,
    model: String,
    ecid: u64,
    chip: u64,
    board: u64,
    udid: Option<String>,
    trust: Option<Vec<u8>>,
}

static RUNNING: AtomicBool = AtomicBool::new(false);

/// A restore is going on, also one started before the app was reopened. No
/// iPhone must be read meanwhile.
pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed) || home().is_ok_and(|h| locked(&h.join("restore.lock")))
}

/// Whether anyone holds the file, alone or shared.
fn locked(path: &Path) -> bool {
    // Two looks at the same moment would take each other for a restore
    static LOOKING: Mutex<()> = Mutex::new(());
    let _one = LOOKING.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::File::open(path).is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

static FLASHING: AtomicBool = AtomicBool::new(false);
static UPDATING: AtomicBool = AtomicBool::new(false);

/// Held while SB-Reader updates itself, because the installer closes the app and
/// its workers. None if an iPhone is being restored. Both sides first say what
/// they do and then look at the other, so they can never both go on.
pub struct AppUpdate(());

impl AppUpdate {
    pub fn begin() -> Option<AppUpdate> {
        if UPDATING.swap(true, Ordering::SeqCst) {
            return None;
        }
        let update = AppUpdate(());
        busy().is_none().then_some(update)
    }
}

impl Drop for AppUpdate {
    fn drop(&mut self) {
        UPDATING.store(false, Ordering::SeqCst);
    }
}

/// Why the app must stay open now, if it must. Covers the download that comes
/// before a restore too: closing the app then would drop the restore unnoticed.
pub fn busy() -> Option<&'static str> {
    if running() {
        Some("A phone is being flashed or copied. Do not unplug it, and keep SB-Reader open until it is done.")
    } else if FLASHING.load(Ordering::SeqCst) {
        Some("A flash is still being prepared, and the phone was not changed yet. Press Stop first if you do not want to go on.")
    } else {
        None
    }
}

/// Held from the press on Start Flash until it is over. Only one at a time, and
/// not while SB-Reader updates itself.
pub struct Preparing(#[allow(dead_code)] Clear);

impl Preparing {
    pub fn begin() -> Result<Preparing, String> {
        if running() || FLASHING.swap(true, Ordering::SeqCst) {
            return Err("A flash or a backup is already running.".into());
        }
        let held = Preparing(Clear(&FLASHING));
        if UPDATING.load(Ordering::SeqCst) {
            return Err("SB-Reader is being updated. Start the flash after that.".into());
        }
        STOP_DOWNLOAD.store(false, Ordering::Relaxed);
        Ok(held)
    }
}

struct Clear(&'static AtomicBool);

impl Drop for Clear {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

/// The Start Flash button: gets the newest iOS, then restores. The phones and the
/// choice are checked before the download and again after it. If anything is wrong
/// with one of them, none is started. Every message says which phone it is about.
pub fn flash(ids: &[String], choice: Choice, confirmed: bool, say: Say) -> Result<(), String> {
    let _busy = Preparing::begin()?;
    let phones = pick(&found_now(), ids, choice, confirmed)?;
    let mut models: Vec<&str> = Vec::new();
    for phone in &phones {
        if !models.contains(&phone.model.as_str()) {
            models.push(&phone.model);
            fetch(phone, &|v| ids.iter().for_each(|id| say(about(id, v.clone()))))?;
        }
    }
    start(ids, choice, confirmed, say)
}

/// Adds which phone a message is about
pub fn about(id: &str, mut v: Value) -> Value {
    v["id"] = id.into();
    v
}

fn found_now() -> Vec<Target> {
    targets().into_iter().flatten().collect()
}

/// The chosen phones, if every one of them is there and may be restored.
fn pick(found: &[Target], ids: &[String], choice: Choice, confirmed: bool) -> Result<Vec<Target>, String> {
    if ids.is_empty() {
        return Err("Pick an iPhone first.".into());
    }
    if ids.len() > MAX_PHONES {
        return Err(format!("SB-Reader can flash {MAX_PHONES} iPhones at a time for now."));
    }
    if ids.len() > 1 && choice == Choice::Update {
        return Err("Keep data works with one iPhone at a time for now.".into());
    }
    let mut phones: Vec<Target> = Vec::new();
    for id in ids {
        let mut same = found.iter().filter(|t| t.id() == *id);
        let (Some(phone), None) = (same.next(), same.next()) else {
            return Err("An iPhone you picked is not connected any more. Look at the iPhones shown and press Start Flash again.".into());
        };
        if phones.iter().any(|p| p.ecid == phone.ecid) {
            return Err("The same iPhone was picked twice.".into());
        }
        let twin = |t: &&Target| t.model == phone.model && t.serial.is_none() && !ids.contains(&t.id());
        if choice == Choice::Erase && phone.serial.is_none() && found.iter().any(|t| twin(&t)) {
            return Err("Two iPhones of this model are in DFU mode and look the same from here. Unplug the one you do not want to erase.".into());
        }
        allowed(phone, id, choice, confirmed).map_err(|why| phone.said(ids.len(), why))?;
        phones.push(phone.clone());
    }
    Ok(phones)
}

/// Starts a worker for every phone and passes on what they report. Returns when
/// all of them have ended.
fn start(ids: &[String], choice: Choice, confirmed: bool, say: Say) -> Result<(), String> {
    if running() || RUNNING.swap(true, Ordering::SeqCst) {
        return Err("A restore is already running.".into());
    }
    let _clear = Clear(&RUNNING);
    // Everything that can go wrong for one phone comes before the first start
    let jobs: Vec<Job> = pick(&found_now(), ids, choice, confirmed)?
        .into_iter()
        .map(|t| {
            let of = t.clone();
            prepare(t, choice).map_err(|why| of.said(ids.len(), why))
        })
        .collect::<Result<_, _>>()?;
    last_chance_to_stop(|| ids.iter().for_each(|id| step(&|v| say(about(id, v)), Stage::Untouched, "Checking the iOS file", None)))?;
    std::thread::scope(|s| {
        for job in &jobs {
            s.spawn(move || {
                let id = format!("{:016X}", job.ecid);
                if let Err(why) = work(job, &|v| say(about(&id, v))) {
                    let stage = Stage::Untouched;
                    say(about(&id, json!({ "end": "failed", "stage": stage, "text": why, "next": stage.next(choice) })));
                }
            });
        }
    });
    Ok(())
}

/// Nothing on a phone has changed yet, and after this Stop cannot help any more.
/// So the button goes away first, and a press that was already on its way still
/// counts: the window needs a moment to hide the button.
pub fn last_chance_to_stop(hide_button: impl Fn()) -> Result<(), String> {
    hide_button();
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until && !STOP_DOWNLOAD.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(20));
    }
    if STOP_DOWNLOAD.load(Ordering::SeqCst) {
        return Err(firmware::Fail::Cancelled.to_string());
    }
    Ok(())
}

fn prepare(target: Target, choice: Choice) -> Result<Job, String> {
    let release = firmware::newest(&target.model).map_err(|e| e.to_string())?;
    let file = ios_folder()?.join(firmware::file_name(&release));
    if !file.is_file() {
        return Err(format!("iOS {} has just come out. Press Start Flash again.", release.version));
    }
    let trust = match &target.udid {
        Some(udid) => Some(apple::trust_record(udid)?),
        None => None,
    };
    Ok(Job {
        choice,
        release,
        file,
        model: target.model,
        ecid: target.ecid,
        chip: target.chip,
        board: target.board,
        udid: target.udid,
        trust,
    })
}

fn work(job: &Job, say: Say) -> Result<(), String> {
    let line = serde_json::to_string(job).map_err(|e| e.to_string())?;
    pass_on(WORKER_ARG, &line, &|stage| stage.next(job.choice), say)
}

/// The same for a phone that is not an iPhone
pub fn run_worker(kind: &str, line: &str, next: &dyn Fn(Stage) -> &'static str, say: Say) -> Result<(), String> {
    if running() || RUNNING.swap(true, Ordering::SeqCst) {
        return Err("A flash is already running.".into());
    }
    let _clear = Clear(&RUNNING);
    pass_on(kind, line, next, say)
}

/// Runs one worker to its end. An error means it was never started.
fn pass_on(kind: &str, line: &str, next: &dyn Fn(Stage) -> &'static str, say: Say) -> Result<(), String> {
    let mut worker = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    worker.arg(kind).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        worker.creation_flags(CREATE_NO_WINDOW);
    }
    let mut worker = worker.spawn().map_err(|e| format!("The restore could not be started. ({e})"))?;
    if let Some(mut pipe) = worker.stdin.take() {
        // Without a job the worker ends by itself, which is noticed below
        let _ = writeln!(pipe, "{line}");
    }
    let (mut ended, mut stage) = (false, Stage::Untouched);
    if let Some(out) = worker.stdout.take() {
        for line in StdReader::new(out).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                ended |= v.get("end").is_some();
                if let Some(s) = v.get("stage").and_then(|s| serde_json::from_value(s.clone()).ok()) {
                    stage = s;
                }
                say(v);
            }
        }
    }
    let _ = worker.wait();
    if !ended {
        say(json!({ "end": "failed", "stage": stage, "text": "The flash stopped unexpectedly.", "next": next(stage) }));
    }
    Ok(())
}

fn allowed(target: &Target, shown_id: &str, choice: Choice, confirmed: bool) -> Result<(), String> {
    if format!("{:016X}", target.ecid) != shown_id {
        return Err("A different iPhone is connected than the one shown. Look at the phone shown and press Start Flash again.".into());
    }
    if let Some(problem) = target.problem(choice) {
        return Err(problem);
    }
    if choice == Choice::Erase && !confirmed {
        return Err("The erase was not confirmed.".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- the worker

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Untouched,
    Recovery,
    Installing,
}

impl Stage {
    /// What to do after a failure. After Keep data, an erase is never the first advice.
    fn next(self, choice: Choice) -> &'static str {
        match (self, choice) {
            (Stage::Untouched, _) => "Nothing on the iPhone was changed.",
            (Stage::Recovery, _) => "iOS was not touched yet. If the iPhone shows a cable and a computer, press Exit recovery to start it normally.",
            (Stage::Installing, Choice::Update) => "The data may still be there. Leave the iPhone plugged in. If it shows a cable and a computer, press Exit recovery first. If it then starts normally, try Keep data again. Erase everything also repairs it, but deletes all data on it, so use that last.",
            (Stage::Installing, Choice::Erase) => "The iPhone needs another restore before it can be used. Leave it plugged in. If it shows a cable and a computer, choose Erase everything and press Start Flash again, which deletes everything on it. If the screen stays black, use the DFU steps below.",
        }
    }
}

pub type Say<'a> = &'a (dyn Fn(Value) + Sync);

fn step(say: Say, stage: Stage, text: &str, percent: Option<u64>) {
    say(json!({ "stage": stage, "text": text, "percent": percent }));
}

/// Runs in the second copy of the app. Reads the job, reports line by line.
pub fn worker() {
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return;
    }
    let Ok(job) = serde_json::from_str::<Job>(&line) else {
        return;
    };
    // The app may be closed meanwhile. The restore goes on without a reader.
    let say = |v: Value| {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{v}").and_then(|_| out.flush());
    };
    let Some(_held) = home().ok().and_then(|h| hold(&h, job.ecid)) else {
        say(json!({ "end": "failed", "stage": Stage::Untouched, "text": "This iPhone is already being restored.", "next": Stage::Untouched.next(job.choice) }));
        return;
    };
    stay_awake();
    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else {
        return;
    };
    let (mut stage, mut turn) = (Stage::Untouched, None);
    let result = runtime.block_on(restore(&job, &Real, &mut stage, &mut turn, &say));
    match result {
        Ok(()) => say(json!({ "end": "done", "stage": stage, "text": format!("iOS {} is installed.", job.release.version) })),
        Err(why) => {
            let (mut next, mut recovered) = (stage.next(job.choice), false);
            if stage == Stage::Recovery && runtime.block_on(leave_recovery(&Real, job.ecid, Duration::from_secs(60))).is_ok() {
                next = "iOS was not touched, and the iPhone is starting normally again.";
                recovered = true;
            }
            say(json!({ "end": "failed", "stage": stage, "text": why, "next": next, "recovered": recovered }));
        }
    }
}

/// Says that a restore is going on, and that this phone is taken. None if another
/// worker already has the phone. Ends with the process, however it ends.
pub fn hold(folder: &Path, ecid: u64) -> Option<[std::fs::File; 2]> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    std::fs::create_dir_all(folder).ok()?;
    let mut name = DefaultHasher::new();
    ecid.hash(&mut name);
    let phone = std::fs::File::create(folder.join(format!("restore-{:016x}.lock", name.finish()))).ok()?;
    phone.try_lock().ok()?;
    let any = std::fs::File::create(folder.join("restore.lock")).ok()?;
    any.lock_shared().ok()?;
    Some([phone, any])
}

/// Held from before a phone goes into recovery mode until its installer runs, or
/// until it was started normally again. To find its phone in these modes a worker
/// has to ask every phone who it is, and that must not happen while another worker
/// is sending files. The long part, installing, needs no turn.
type Turn = std::fs::File;

async fn take_turn(path: PathBuf, say: Say<'_>) -> Result<Turn, String> {
    let failed = |e: std::io::Error| format!("The restore could not be started. ({e})");
    let file = std::fs::File::create(path).map_err(failed)?;
    if file.try_lock().is_ok() {
        return Ok(file);
    }
    step(say, Stage::Untouched, "Waiting for another iPhone to start installing", None);
    tokio::task::spawn_blocking(move || file.lock().map(|_| file))
        .await
        .map_err(|e| e.to_string())?
        .map_err(failed)
}

#[cfg(windows)]
pub fn stay_awake() {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    // SAFETY: takes a number and touches no memory. Ends with the process.
    unsafe { SetThreadExecutionState(0x8000_0000 | 0x1) };
}

#[cfg(not(windows))]
pub fn stay_awake() {}

/// How the worker reaches the phone. Tests put a stand-in here.
trait Reach: Sync {
    fn usb<'a>(
        &'a self,
        ecid: u64,
        wait: Duration,
    ) -> Pin<Box<dyn Future<Output = Result<Box<dyn RecoveryTransport>, IdeviceError>> + Send + 'a>>;
    fn ticket<'a>(
        &'a self,
        ask: &'a TicketFor<'a>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, String>> + Send + 'a>>;
    fn mux(&self) -> UsbmuxdAddr {
        UsbmuxdAddr::default()
    }
    fn turn_file(&self) -> Result<PathBuf, String> {
        Ok(home()?.join("restore-turn.lock"))
    }
    /// Time the phone needs to restart
    fn pause(&self) -> Duration {
        Duration::from_secs(3)
    }
}

struct Real;

impl Reach for Real {
    fn usb<'a>(
        &'a self,
        ecid: u64,
        wait: Duration,
    ) -> Pin<Box<dyn Future<Output = Result<Box<dyn RecoveryTransport>, IdeviceError>> + Send + 'a>> {
        Box::pin(recovery_usb::open(ecid, wait))
    }

    fn ticket<'a>(
        &'a self,
        ask: &'a TicketFor<'a>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, String>> + Send + 'a>> {
        Box::pin(ask_apple(ask))
    }
}

/// Time for a short question to the phone
const SHORT: Duration = Duration::from_secs(30);
/// Time to send it one part of the installer
const SENDING: Duration = Duration::from_secs(5 * 60);

/// Every talk with the phone ends some day, also with a phone that stays silent.
/// Otherwise its worker would keep all other iPhones waiting.
async fn within<T, E>(limit: Duration, work: impl Future<Output = Result<T, E>>, said: impl Fn(E) -> String) -> Result<T, String> {
    match tokio::time::timeout(limit, work).await {
        Ok(done) => done.map_err(said),
        Err(_) => Err("The iPhone stopped answering.".into()),
    }
}

fn same(why: String) -> String {
    why
}

type Archive = ipsw::Ipsw<BufReader<tokio::fs::File>>;

async fn open_archive(path: &Path) -> Result<Archive, String> {
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|e| format!("The iOS file could not be opened. ({e})"))?;
    ipsw::Ipsw::new(BufReader::new(file)).await.map_err(plain)
}

fn plain(e: IdeviceError) -> String {
    match e {
        IdeviceError::Socket(_) | IdeviceError::DeviceNotFound | IdeviceError::NoEstablishedConnection => {
            "The connection to the iPhone was lost.".into()
        }
        other => format!("The restore stopped: {other}."),
    }
}

/// The part of the iOS file made for this phone and this choice. Never falls
/// back to the other choice.
fn identity(manifest: &Dictionary, job: &Job) -> Result<Dictionary, String> {
    let number = |id: &Dictionary, key: &str| {
        let v = id.get(key)?;
        v.as_unsigned_integer()
            .or_else(|| u64::from_str_radix(v.as_string()?.trim_start_matches("0x"), 16).ok())
    };
    let text = |d: &Dictionary, key: &str| d.get(key).and_then(|v| v.as_string()).unwrap_or_default().to_string();
    if text(manifest, "ProductBuildVersion") != job.release.build {
        return Err("The iOS file is not the version it should be.".into());
    }
    manifest
        .get("BuildIdentities")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_dictionary())
        .find(|id| {
            let info = id.get("Info").and_then(|v| v.as_dictionary());
            number(id, "ApChipID") == Some(job.chip)
                && number(id, "ApBoardID") == Some(job.board)
                && info.is_some_and(|i| {
                    text(i, "RestoreBehavior") == job.choice.behavior()
                        && text(i, "Variant").starts_with(job.choice.variant())
                })
        })
        .cloned()
        .ok_or_else(|| match job.choice {
            Choice::Update => "This iOS file has no update for this iPhone that keeps its data. Nothing was changed.".into(),
            Choice::Erase => "The iOS file is not for this iPhone.".into(),
        })
}

struct TicketFor<'a> {
    identity: &'a Dictionary,
    board: u64,
    chip: u64,
    ecid: u64,
    ap_nonce: Option<Vec<u8>>,
    sep_nonce: Option<Vec<u8>>,
}

/// Asks Apple to allow this iOS on this one phone. Without it nothing starts.
async fn ask_apple(ask: &TicketFor<'_>) -> Result<Vec<u8>, String> {
    let rules: Dictionary = ["ApProductionMode", "ApSecurityMode", "ApSupportsImg4"]
        .iter()
        .map(|k| (k.to_string(), plist::Value::Boolean(true)))
        .collect();
    let mut request = TSSRequest::new();
    request.set_ap_img4_ticket(true);
    request.add_common_tags(
        ask.board,
        ask.chip,
        ask.ecid,
        ask.ap_nonce.clone(),
        ask.sep_nonce.clone().or(Some(vec![0; 20])),
    );
    request.add_ap_tags(ask.identity);
    request.add_ap_manifest_tags(ask.identity, &rules).map_err(plain)?;
    let mut problem = String::new();
    for _ in 0..3 {
        match tokio::time::timeout(Duration::from_secs(45), request.send()).await {
            Ok(Ok(reply)) => {
                return reply
                    .as_dictionary()
                    .and_then(|d| extract_img4_ticket(d).ok())
                    .ok_or_else(|| "Apple's answer had no permission in it.".to_string())
            }
            Ok(Err(e)) => match firmware::refused(&e.to_string()) {
                Signing::No => return Err("Apple no longer allows this iOS version on this iPhone.".into()),
                Signing::Unclear(why) => problem = why,
                Signing::Yes => {}
            },
            Err(_) => problem = "no answer in time".into(),
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Err(format!("Apple did not give permission for this restore ({problem}). Check the internet connection and try again."))
}

/// The iOS system inside the file, read in place. It is stored uncompressed, so
/// no second copy is needed.
struct Image {
    file: tokio::fs::File,
    start: u64,
    len: u64,
}

impl Image {
    fn find(path: &Path, identity: &Dictionary) -> Result<Image, String> {
        let name = ipsw::component_path(identity, "OS").map_err(plain)?;
        let open = || std::fs::File::open(path).map_err(|e| format!("The iOS file could not be opened. ({e})"));
        let mut zip = zip::ZipArchive::new(open()?).map_err(|e| format!("The iOS file is damaged. ({e})"))?;
        let entry = zip.by_name(&name).map_err(|e| format!("The iOS file is damaged. ({e})"))?;
        if entry.compression() != zip::CompressionMethod::Stored {
            return Err("The iOS file is packed in a way SB-Reader does not know yet.".into());
        }
        let (start, len) = (entry.data_start(), entry.size());
        drop(entry);
        Ok(Image { file: tokio::fs::File::from_std(open()?), start, len })
    }
}

type Later<'a, T> = Pin<Box<dyn Future<Output = Result<T, IdeviceError>> + Send + 'a>>;

impl FilesystemImage for Image {
    fn size(&mut self) -> Later<'_, u64> {
        let len = self.len;
        Box::pin(async move { Ok(len) })
    }

    fn read_at(&mut self, offset: u64, len: usize) -> Later<'_, Vec<u8>> {
        Box::pin(async move {
            let len = (len as u64).min(self.len.saturating_sub(offset)) as usize;
            self.file.seek(std::io::SeekFrom::Start(self.start + offset)).await?;
            let mut buf = vec![0u8; len];
            self.file.read_exact(&mut buf).await?;
            Ok(buf)
        })
    }
}

/// Connections to the phone while it installs, always to the same one.
struct Ports {
    addr: UsbmuxdAddr,
    device: u32,
}

impl Ports {
    fn open(&self, port: u16) -> Later<'static, Idevice> {
        let (addr, device) = (self.addr.clone(), self.device);
        Box::pin(async move { addr.connect(1).await?.connect_to_device(device, port, LABEL).await })
    }
}

impl DataPortConnector for Ports {
    fn connect(&self, port: u16) -> Later<'static, Idevice> {
        self.open(port)
    }
}

impl FdrConnector for Ports {
    fn connect_device_port(&self, port: u16) -> Later<'static, Idevice> {
        self.open(port)
    }
}

/// The phones Apple's service lists now, by the number it gave them.
async fn listed(addr: &UsbmuxdAddr) -> Vec<u32> {
    let Ok(mut mux) = addr.connect(1).await else {
        return Vec::new();
    };
    let devices = mux.get_devices().await.unwrap_or_default();
    devices.into_iter().filter(|d| d.connection_type == Connection::Usb).map(|d| d.device_id).collect()
}

/// Waits for the installer on the phone with this ECID. Phones in `others` were
/// there before it and may be installing themselves, so they are not spoken to.
async fn find_installer(
    addr: &UsbmuxdAddr,
    ecid: u64,
    others: &[u32],
    wait: Duration,
) -> Option<(RestoredClient, u32)> {
    let end = tokio::time::Instant::now() + wait;
    while tokio::time::Instant::now() < end {
        for device in listed(addr).await.into_iter().filter(|d| !others.contains(d)) {
            let ask = async {
                let link = addr.connect(1).await?.connect_to_device(device, RestoredClient::SERVICE_PORT, LABEL).await?;
                let mut client = RestoredClient::connect(link).await?;
                let found = client.ecid().await?;
                client.device_id = Some(device);
                Ok::<_, IdeviceError>((client, found))
            };
            if let Ok(Ok((client, found))) = tokio::time::timeout(Duration::from_secs(10), ask).await {
                if found == ecid {
                    return Some((client, device));
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    None
}

async fn restore(
    job: &Job,
    reach: &impl Reach,
    stage: &mut Stage,
    turn: &mut Option<Turn>,
    say: Say<'_>,
) -> Result<(), String> {
    step(say, *stage, "Checking the iOS file", None);
    let (release, file) = (job.release.clone(), job.file.clone());
    let good = tokio::task::spawn_blocking(move || firmware::verify(&file, &release))
        .await
        .map_err(|e| e.to_string())?;
    if !good.map_err(|e| e.to_string())? {
        return Err("The iOS file does not match Apple's checksum. Download it again.".into());
    }
    let mut archive = open_archive(&job.file).await?;
    let manifest = archive.build_manifest().await.map_err(plain)?;
    let identity = identity(&manifest, job)?;
    let mut image = Image::find(&job.file, &identity)?;

    *turn = Some(take_turn(reach.turn_file()?, say).await?);
    step(say, *stage, "Asking Apple to allow this restore", None);
    let mut ask = TicketFor {
        identity: &identity,
        board: job.board,
        chip: job.chip,
        ecid: job.ecid,
        ap_nonce: None,
        sep_nonce: None,
    };
    let mut ticket = None;
    if let (Some(udid), Some(trust)) = (&job.udid, &job.trust) {
        let mut phone = apple::open_trusted(udid, trust).await?;
        within(SHORT, phone.must_be(job.ecid, &job.model), same).await?;
        ask.ap_nonce = nonce(&mut phone.lockdown, "ApNonce").await;
        ask.sep_nonce = nonce(&mut phone.lockdown, "SEPNonce").await;
        let first = reach.ticket(&ask).await?;
        if job.choice == Choice::Update {
            keep_data(&mut phone, &identity, job, &first, say, *stage).await?;
        }
        ticket = Some(first);
        // Switching modes and unlocking can take a while, so look once more
        within(SHORT, phone.must_be(job.ecid, &job.model), same).await?;
        step(say, Stage::Recovery, "Switching the iPhone to recovery mode", None);
        *stage = Stage::Recovery;
        within(SHORT, phone.lockdown.enter_recovery(), plain).await?;
    } else {
        *stage = Stage::Recovery;
        step(say, *stage, "Connecting to the iPhone in recovery mode", None);
    }

    let mut phone = connect(reach, job, Duration::from_secs(90)).await?;
    let mut ticket = fresh_ticket(reach, &mut ask, &phone, ticket).await?;
    if !phone.mode().is_recovery() {
        step(say, *stage, "Starting the iPhone from DFU mode", None);
        send(&mut phone, &mut archive, &identity, &ticket, "iBSS").await?;
        drop(phone);
        tokio::time::sleep(reach.pause()).await;
        phone = connect(reach, job, Duration::from_secs(60)).await?;
        ticket = fresh_ticket(reach, &mut ask, &phone, Some(ticket)).await?;
    }
    step(say, *stage, "Sending the installer to the iPhone", None);
    send(&mut phone, &mut archive, &identity, &ticket, "iBEC").await?;
    // The phone restarts here, which looks like an error on the cable
    let _ = phone.send_command_with_request("go", 1).await;
    let _ = phone.finish_transfer().await;
    drop(phone);
    tokio::time::sleep(reach.pause()).await;
    let phone = connect(reach, job, Duration::from_secs(60)).await?;
    ticket = fresh_ticket(reach, &mut ask, &phone, Some(ticket)).await?;
    // This phone is not listed while it is in recovery mode, so these are others
    let addr = reach.mux();
    let others = listed(&addr).await;
    boot_installer(phone, &mut archive, &identity, &ticket, reach).await?;

    step(say, *stage, "Waiting for the iPhone to start the installer", None);
    let (mut restored, device) = find_installer(&addr, job.ecid, &others, Duration::from_secs(180))
        .await
        .ok_or("The iPhone did not start the installer.")?;
    *stage = Stage::Installing;
    *turn = None;
    trust_channel(Arc::new(Ports { addr: addr.clone(), device })).await;

    step(say, *stage, "Preparing the iPhone", None);
    let (progress, mut events) = progress_channel();
    let mut ports = Ports { addr, device };
    let work = run_restore(
        RestoreContext {
            restored: &mut restored,
            build_identity: &identity,
            board_id: job.board,
            chip_id: job.chip,
            ecid: job.ecid,
            tss_ticket: &ticket,
            components: &mut archive,
            filesystem: Some(&mut image),
            data_ports: &mut ports,
            progress: Some(progress),
            cancel: None,
        },
        options(),
    );
    let watch = async {
        let mut last = (String::new(), None);
        loop {
            match tokio::time::timeout(SILENCE, events.recv()).await {
                Ok(Some(event)) => {
                    if let Some(now) = describe(event, &last.0) {
                        if now != last {
                            step(say, Stage::Installing, &now.0, now.1);
                            last = now;
                        }
                    }
                }
                // The restore itself reports how it ended
                Ok(None) => std::future::pending::<()>().await,
                Err(_) => return "The iPhone stopped answering.".to_string(),
            }
        }
    };
    tokio::select! {
        done = work => done.map_err(plain),
        why = watch => Err(why),
    }
}

/// What the library sends, plus what iOS 27 looks for.
fn options() -> Dictionary {
    let mut options = RestoreOptions::new().build();
    if let Some(types) = options.get_mut("SupportedDataTypes").and_then(|v| v.as_dictionary_mut()) {
        types.insert("BootabilityBundleV2".into(), false.into());
    }
    options.insert("SupportedHostProtocols".into(), plist::Value::Array(vec!["MuxSocket".into()]));
    options
}

fn describe(event: RestoreProgressEvent, last: &str) -> Option<(String, Option<u64>)> {
    Some(match event {
        RestoreProgressEvent::Transfer { sent, total: Some(total), .. } if total > 0 => {
            ("Copying iOS to the iPhone".into(), Some((sent * 100 / total).min(100)))
        }
        RestoreProgressEvent::Transfer { .. } => ("Copying iOS to the iPhone".into(), None),
        RestoreProgressEvent::Step(name) => {
            let text = match name.as_str() {
                "SystemImageData" | "RecoveryOSASRImage" => "Copying iOS to the iPhone",
                "BasebandData" => "Updating the modem",
                "NORData" | "FirmwareUpdaterData" => "Updating the iPhone's own chips",
                _ => "Installing iOS",
            };
            (text.into(), None)
        }
        RestoreProgressEvent::Operation { progress, .. } if !last.starts_with("Copying") => {
            let text = if last.is_empty() { "Installing iOS" } else { last };
            (text.into(), Some(progress.min(100)))
        }
        RestoreProgressEvent::Operation { .. } => return None,
    })
}

async fn nonce(lockdown: &mut LockdownClient, key: &str) -> Option<Vec<u8>> {
    let value = tokio::time::timeout(SHORT, lockdown.get_value(Some(key), None)).await.ok()?.ok()?;
    value.as_data().map(<[u8]>::to_vec)
}

/// Older iPhones do not know the question, which means no. Any other trouble is
/// not an answer, and the data is too important for a guess.
fn needs_passcode(answer: Result<plist::Value, IdeviceError>) -> Result<bool, String> {
    match answer {
        Ok(plist::Value::Boolean(yes)) => Ok(yes),
        Err(IdeviceError::UnknownErrorType(why)) if why.contains("MissingValue") => Ok(false),
        _ => Err("The iPhone did not say if it needs its passcode to keep the data, so the update was not started. Unlock it and try again.".into()),
    }
}

/// Before an update, newer iPhones have to agree that their data can still be
/// opened afterwards. If that fails, there is no update.
async fn keep_data(
    phone: &mut apple::Trusted,
    identity: &Dictionary,
    job: &Job,
    ticket: &[u8],
    say: Say<'_>,
    stage: Stage,
) -> Result<(), String> {
    if !needs_passcode(within(SHORT, async { Ok::<_, String>(phone.lockdown.get_value(Some("HasSiDP"), None).await) }, same).await?)? {
        return Ok(());
    }
    step(say, stage, "Enter the passcode on the iPhone if it asks", None);
    let failed = |e: IdeviceError| format!("The iPhone did not agree to keep its data, so the update was not started. ({e})");
    let request = img4::build_preboard_manifest(identity, job.board, job.chip).map_err(failed)?;
    let service = PreboardServiceClient::service_name().to_string();
    let mut preboard = PreboardServiceClient::new(within(SHORT, phone.service(&service), same).await?);
    let answer = tokio::time::timeout(Duration::from_secs(180), preboard.create_stashbag(&request))
        .await
        .map_err(|_| "No passcode was entered on the iPhone, so the update was not started.".to_string())?;
    if let StashbagOutcome::CommitRequired = answer.map_err(failed)? {
        let mut preboard = PreboardServiceClient::new(within(SHORT, phone.service(&service), same).await?);
        within(Duration::from_secs(180), preboard.commit_stashbag(ticket), failed).await?;
    }
    Ok(())
}

async fn connect(reach: &impl Reach, job: &Job, wait: Duration) -> Result<RecoveryDevice, String> {
    let link = reach.usb(job.ecid, wait).await.map_err(|e| match e {
        IdeviceError::DeviceNotFound => {
            "The iPhone did not come back over USB. Check the cable, and use a USB port on the PC itself.".to_string()
        }
        other => plain(other),
    })?;
    let phone = RecoveryDevice::new(link).await.map_err(plain)?;
    let info = phone.info();
    if (info.ecid, info.cpid, info.bdid) != (Some(job.ecid), Some(job.chip), Some(job.board)) {
        return Err("The phone in recovery mode is not the chosen iPhone.".into());
    }
    Ok(phone)
}

/// Apple's permission is only good for the number the phone made up for this
/// start, so ask again when that changed.
async fn fresh_ticket(
    reach: &impl Reach,
    ask: &mut TicketFor<'_>,
    phone: &RecoveryDevice,
    have: Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let info = phone.info();
    let same = (info.ap_nonce.is_none() || info.ap_nonce == ask.ap_nonce)
        && (info.sep_nonce.is_none() || info.sep_nonce == ask.sep_nonce);
    match have {
        Some(ticket) if same => Ok(ticket),
        _ => {
            ask.ap_nonce = info.ap_nonce.clone().or(ask.ap_nonce.take());
            ask.sep_nonce = info.sep_nonce.clone().or(ask.sep_nonce.take());
            reach.ticket(ask).await
        }
    }
}

fn has(identity: &Dictionary, name: &str) -> bool {
    identity.get("Manifest").and_then(|m| m.as_dictionary()).is_some_and(|m| m.contains_key(name))
}

async fn send(
    phone: &mut RecoveryDevice,
    archive: &mut Archive,
    identity: &Dictionary,
    ticket: &[u8],
    name: &str,
) -> Result<(), String> {
    let part = archive.read_component(identity, name).await.map_err(plain)?;
    let signed = img4::stitch_component(&part, ticket, img4::restore_fourcc_override(name), &[]).map_err(plain)?;
    // A phone in DFU mode that refuses the part would be asked about it forever
    within(SENDING, phone.send_buffer(&signed), plain).await
}

/// Sends the small system that installs iOS and starts it. It runs from the
/// phone's memory, so the storage is not changed yet.
async fn boot_installer(
    mut phone: RecoveryDevice,
    archive: &mut Archive,
    identity: &Dictionary,
    ticket: &[u8],
    reach: &impl Reach,
) -> Result<(), String> {
    for _ in 0..30 {
        if phone.getenv("build-version").await.is_ok_and(|v| !v.is_empty()) {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    phone.set_autoboot(false).await.map_err(plain)?;
    if has(identity, "RestoreLogo") && send(&mut phone, archive, identity, ticket, "RestoreLogo").await.is_ok() {
        let _ = phone.send_command("setpicture 4").await;
        let _ = phone.send_command("bgcolor 0 0 0").await;
    }
    for name in ipsw::components_loaded_by_iboot(identity) {
        send(&mut phone, archive, identity, ticket, &name).await?;
        phone.send_command("firmware").await.map_err(plain)?;
    }
    send(&mut phone, archive, identity, ticket, "RestoreRamDisk").await?;
    phone.send_command("ramdisk").await.map_err(plain)?;
    tokio::time::sleep(reach.pause()).await;
    send(&mut phone, archive, identity, ticket, "RestoreDeviceTree").await?;
    phone.send_command("devicetree").await.map_err(plain)?;
    if has(identity, "RestoreSEP") {
        send(&mut phone, archive, identity, ticket, "RestoreSEP").await?;
        phone.send_command("rsepfirmware").await.map_err(plain)?;
    }
    send(&mut phone, archive, identity, ticket, "RestoreKernelCache").await?;
    let _ = phone.finish_transfer().await;
    // `setenvnp` lasts for this start only; very old phones do not know it
    if phone.send_command(&format!("setenvnp boot-args {BOOT_ARGS}")).await.is_err() {
        phone.setenv("boot-args", BOOT_ARGS).await.map_err(plain)?;
    }
    let _ = phone.send_command_with_request("bootx", 1).await;
    Ok(())
}

/// Lets the phone reach Apple through the PC while it installs. Not every phone
/// needs it, so a failure here is not the end.
async fn trust_channel(ports: Arc<Ports>) {
    for _ in 0..4 {
        let open = async {
            let mut channel = FdrClient::new(ports.open(FDR_CTRL_PORT).await?);
            let port = channel.ctrl_handshake().await?;
            Ok::<_, IdeviceError>((channel, port))
        };
        if let Ok(Ok((channel, port))) = tokio::time::timeout(Duration::from_secs(10), open).await {
            tokio::spawn(run_fdr_listener(channel, ports, port));
            return;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

// ---------------------------------------------------------------- leaving recovery

async fn leave_recovery(reach: &impl Reach, ecid: u64, wait: Duration) -> Result<(), String> {
    let link = reach.usb(ecid, wait).await.map_err(plain)?;
    let mut phone = RecoveryDevice::new(link).await.map_err(plain)?;
    if !phone.mode().is_recovery() {
        return Err("The iPhone is in DFU mode. Hold its buttons to restart it.".into());
    }
    phone.set_autoboot(true).await.map_err(plain)?;
    // The phone restarts before it can answer
    let _ = phone.reboot().await;
    Ok(())
}

/// The Exit recovery button. Changes nothing but how the phone starts.
pub fn exit_recovery(id: &str) -> Result<(), String> {
    if running() {
        return Err("A restore is running.".into());
    }
    match recovery_usb::list().iter().find(|p| format!("{:016X}", p.ecid) == id) {
        Some(phone) if phone.dfu => Err(format!("The iPhone is in DFU mode. Restart it with its buttons: {}.", restart_buttons(phone.chip))),
        Some(phone) => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?
            .block_on(leave_recovery(&Real, phone.ecid, Duration::from_secs(10))),
        None => Err("This iPhone is not in recovery mode any more.".into()),
    }
}

/// What is plugged in, without talking to the phone. `key` changes whenever a
/// phone comes, goes or becomes readable, so the page knows when to look again.
pub fn plugged() -> Value {
    use std::hash::{DefaultHasher, Hash, Hasher};
    if running() {
        return json!({ "mode": "busy", "key": "busy", "dfu": [] });
    }
    let (waiting, normal) = (recovery_usb::list(), apple::connected());
    let mode = if waiting.iter().any(|p| p.dfu) {
        "dfu"
    } else if !waiting.is_empty() {
        "recovery"
    } else if !normal.is_empty() {
        "normal"
    } else {
        "none"
    };
    let mut hash = DefaultHasher::new();
    normal.hash(&mut hash);
    for p in &waiting {
        (p.ecid, p.dfu).hash(&mut hash);
    }
    let dfu: Vec<String> = waiting.iter().filter(|p| p.dfu).map(|p| format!("{:016X}", p.ecid)).collect();
    json!({ "mode": mode, "key": format!("{:x}", hash.finish()), "dfu": dfu })
}

#[cfg(test)]
#[path = "restore_tests.rs"]
mod tests;
