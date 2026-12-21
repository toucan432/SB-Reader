//! Restores an iPhone to the newest iOS.
//!
//! The work is done by a second copy of the app without a window (`worker`), so
//! a crash cannot take the app down, and closing the app cannot cut a restore
//! short. Order of events, and what each stage means for the phone:
//! 1. `Untouched`: every check, the file, and Apple's permission for this phone.
//! 2. `Recovery`: the phone is in recovery mode. Its data is still there and the
//!    phone is started normally again if anything goes wrong.
//! 3. `Installing`: iOS is being written. From here it has to finish.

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
use idevice::usbmuxd::UsbmuxdAddr;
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
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt, BufReader};

pub const WORKER_ARG: &str = "--restore-worker";
const LABEL: &str = "SB-Reader";
const MIN_BATTERY: i64 = 30;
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

/// Chip, board and model of the iPhones that can be restored: iPhone 8 to
/// iPhone 14 and 14 Plus. Apple's signing server gave no clear answer for newer
/// chips, and the restore library has no record of working with older ones.
const MODELS: &[(u64, u64, &str)] = &[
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

// ---------------------------------------------------------------- what is plugged in

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Normal,
    Recovery,
    Dfu,
}

/// The one iPhone a restore would act on.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub mode: Mode,
    pub model: String,
    pub ecid: u64,
    pub chip: u64,
    pub board: u64,
    pub serial: Option<String>,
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

    pub fn payload(&self) -> Value {
        json!({
            "mode": self.mode,
            "name": apple::marketing_name(&self.model),
            "id": format!("{:016X}", self.ecid),
            "serial_end": self.serial_end(),
            "ios": self.ios,
            "battery": self.battery,
            "find_my": self.find_my,
            "update_block": self.problem(Choice::Update),
            "erase_block": self.problem(Choice::Erase),
        })
    }

    /// Why this phone cannot be restored now, if there is a reason.
    pub fn problem(&self, choice: Choice) -> Option<String> {
        if model_of(self.chip, self.board) != Some(self.model.as_str()) {
            return Some("SB-Reader can restore the iPhone 8 to the iPhone 14 and 14 Plus for now.".into());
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
                    return Some(format!("The battery is at {b}%. Charge it to at least {MIN_BATTERY}% first."))
                }
                _ => {}
            }
        }
        if choice == Choice::Erase && self.find_my == Some(true) {
            return Some(
                "Find My is on, so the iPhone would be locked to its owner's Apple Account after the erase. Turn it off on the phone first: Settings, the name at the top, Find My.".into(),
            );
        }
        None
    }
}

/// Exactly one iPhone has to be connected, so the wrong one can never be picked.
pub fn target() -> Result<Target, String> {
    let waiting = recovery_usb::list();
    let normal = apple::connected();
    match (normal.len(), waiting.len()) {
        (0, 0) => Err("Plug in one iPhone with a cable.".into()),
        (1, 0) => {
            let (udid, ready) = &normal[0];
            if !ready {
                return Err(apple::hint(udid).1.to_string());
            }
            apple::facts(udid).map(from_facts)
        }
        (0, 1) => {
            let w = waiting[0].clone();
            Ok(Target {
                mode: if w.dfu { Mode::Dfu } else { Mode::Recovery },
                model: model_of(w.chip, w.board).unwrap_or_default().to_string(),
                ecid: w.ecid,
                chip: w.chip,
                board: w.board,
                serial: w.serial,
                udid: None,
                ios: None,
                battery: None,
                find_my: None,
            })
        }
        _ => Err("More than one Apple device is connected. Leave only the iPhone you want to restore plugged in.".into()),
    }
}

fn from_facts(f: Facts) -> Target {
    Target {
        mode: Mode::Normal,
        model: f.model,
        ecid: f.ecid,
        chip: f.chip,
        board: f.board,
        serial: (!f.serial.is_empty()).then_some(f.serial),
        udid: Some(f.udid),
        ios: f.ios,
        battery: f.battery,
        find_my: f.find_my,
    }
}

/// The last phone checked, so the download is for the phone on screen
static CHOSEN: Mutex<Option<Target>> = Mutex::new(None);

pub fn choose(target: Option<Target>) {
    *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = target;
}

pub fn chosen() -> Result<Target, String> {
    CHOSEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| "Check the iPhone first.".to_string())
}

// ---------------------------------------------------------------- download

fn home() -> Result<PathBuf, String> {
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
        "build": release.build,
        "size": release.size,
        "have": firmware::progress_on_disk(&release, &folder),
        "free": firmware::free_space(&folder),
        "signed": match &signing { Signing::Yes => "yes", Signing::No => "no", Signing::Unclear(_) => "unclear" },
    }))
}

static STOP_DOWNLOAD: AtomicBool = AtomicBool::new(false);
static DOWNLOADING: AtomicBool = AtomicBool::new(false);

pub fn stop_download() {
    STOP_DOWNLOAD.store(true, Ordering::Relaxed);
}

/// Fetches the newest iOS, or checks the file that is already there. Reports the
/// text to show, and the percentage while downloading.
pub fn download(target: &Target, say: &mut dyn FnMut(Value)) -> Result<(), String> {
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return Err("iOS is already being downloaded.".into());
    }
    let _clear = Clear(&DOWNLOADING);
    STOP_DOWNLOAD.store(false, Ordering::Relaxed);
    say(json!({ "stage": Stage::Untouched, "text": "Asking Apple for the newest iOS" }));
    let release = firmware::newest(&target.model).map_err(|e| e.to_string())?;
    let signing = firmware::signing(&release, target.board, target.chip).map_err(|e| e.to_string())?;
    if signing == Signing::No {
        return Err("Apple does not allow this iOS version right now. Try again later.".into());
    }
    let checking = json!({ "stage": Stage::Untouched, "text": "Checking the iOS file", "can_stop": true });
    say(checking.clone());
    let mut last = 0;
    firmware::download(&release, &ios_folder()?, &STOP_DOWNLOAD, &mut |done, total| {
        if done == total {
            say(checking.clone());
        } else if last == 0 || done.saturating_sub(last) >= total / 400 {
            // A few updates per percent are plenty
            last = done;
            say(json!({
                "stage": Stage::Untouched,
                "text": format!("Downloading iOS {}, {:.1} of {:.1} GB", release.version, done as f64 / 1e9, total as f64 / 1e9),
                "percent": done * 100 / total,
                "can_stop": true,
            }));
        }
    })
    .map_err(|e| e.to_string())?;
    if STOP_DOWNLOAD.load(Ordering::Relaxed) {
        return Err(firmware::Fail::Cancelled.to_string());
    }
    Ok(())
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

/// A restore is going on, also one started before the app was reopened. The
/// phone must not be read meanwhile.
pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed) || home().is_ok_and(|h| locked(&h.join("restore.lock")))
}

fn locked(path: &Path) -> bool {
    std::fs::File::open(path)
        .is_ok_and(|f| matches!(f.try_lock_shared(), Err(std::fs::TryLockError::WouldBlock)))
}

struct Clear(&'static AtomicBool);

impl Drop for Clear {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

/// The Start Flash button: gets the newest iOS, then restores. The phone and the
/// choice are checked before the download and again after it.
pub fn flash(shown_id: &str, choice: Choice, confirmed: bool, say: &mut dyn FnMut(Value)) -> Result<(), String> {
    if running() {
        return Err("A restore is already running.".into());
    }
    let phone = target()?;
    allowed(&phone, shown_id, choice, confirmed)?;
    download(&phone, say)?;
    start(shown_id, choice, confirmed, say)
}

/// Starts the restore and passes on what the worker reports. Returns when the
/// worker has ended.
fn start(shown_id: &str, choice: Choice, confirmed: bool, say: &mut dyn FnMut(Value)) -> Result<(), String> {
    if running() || RUNNING.swap(true, Ordering::SeqCst) {
        return Err("A restore is already running.".into());
    }
    let _clear = Clear(&RUNNING);
    let target = target()?;
    allowed(&target, shown_id, choice, confirmed)?;
    let release = firmware::newest(&target.model).map_err(|e| e.to_string())?;
    let file = ios_folder()?.join(firmware::file_name(&release));
    if !file.is_file() {
        return Err(format!("iOS {} has just come out. Press Start Flash again.", release.version));
    }
    let trust = match &target.udid {
        Some(udid) => Some(apple::trust_record(udid)?),
        None => None,
    };
    let job = Job {
        choice,
        release,
        file,
        model: target.model,
        ecid: target.ecid,
        chip: target.chip,
        board: target.board,
        udid: target.udid,
        trust,
    };
    let mut worker = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    worker.arg(WORKER_ARG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        worker.creation_flags(CREATE_NO_WINDOW);
    }
    let mut worker = worker.spawn().map_err(|e| format!("The restore could not be started. ({e})"))?;
    if let Some(mut pipe) = worker.stdin.take() {
        let line = serde_json::to_string(&job).map_err(|e| e.to_string())?;
        writeln!(pipe, "{line}").map_err(|e| e.to_string())?;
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
        say(json!({ "end": "failed", "stage": stage, "text": "The restore stopped unexpectedly.", "next": stage.next() }));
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
enum Stage {
    Untouched,
    Recovery,
    Installing,
}

impl Stage {
    /// What to do after a failure
    fn next(self) -> &'static str {
        match self {
            Stage::Untouched => "Nothing on the iPhone was changed.",
            Stage::Recovery => "iOS was not touched yet. If the iPhone shows a cable and a computer, press Exit recovery to start it normally.",
            Stage::Installing => "The iPhone needs another restore before it can be used. Leave it plugged in. If it shows a cable and a computer, choose Erase everything and press Start Flash again. If the screen stays black, use the DFU steps below.",
        }
    }
}

type Say<'a> = &'a (dyn Fn(Value) + Sync);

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
    let guard = home().ok().and_then(|h| {
        std::fs::create_dir_all(&h).ok()?;
        std::fs::File::create(h.join("restore.lock")).ok()
    });
    if !guard.as_ref().is_some_and(|f| f.try_lock().is_ok()) {
        say(json!({ "end": "failed", "stage": Stage::Untouched, "text": "Another restore is running.", "next": Stage::Untouched.next() }));
        return;
    }
    stay_awake();
    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else {
        return;
    };
    let mut stage = Stage::Untouched;
    let result = runtime.block_on(restore(&job, &Real, &mut stage, &say));
    match result {
        Ok(()) => say(json!({ "end": "done", "stage": stage, "text": format!("iOS {} is installed.", job.release.version) })),
        Err(why) => {
            let mut next = stage.next();
            if stage == Stage::Recovery && runtime.block_on(leave_recovery(&Real, job.ecid)).is_ok() {
                next = "iOS was not touched, and the iPhone is starting normally again.";
            }
            say(json!({ "end": "failed", "stage": stage, "text": why, "next": next }));
        }
    }
}

#[cfg(windows)]
fn stay_awake() {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    // SAFETY: takes a number and touches no memory. Ends with the process.
    unsafe { SetThreadExecutionState(0x8000_0000 | 0x1) };
}

#[cfg(not(windows))]
fn stay_awake() {}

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

async fn restore(job: &Job, reach: &impl Reach, stage: &mut Stage, say: Say<'_>) -> Result<(), String> {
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
        phone.must_be(job.ecid, &job.model).await?;
        ask.ap_nonce = nonce(&mut phone.lockdown, "ApNonce").await;
        ask.sep_nonce = nonce(&mut phone.lockdown, "SEPNonce").await;
        let first = reach.ticket(&ask).await?;
        if job.choice == Choice::Update {
            keep_data(&mut phone, &identity, job, &first, say, *stage).await?;
        }
        ticket = Some(first);
        // Switching modes and unlocking can take a while, so look once more
        phone.must_be(job.ecid, &job.model).await?;
        step(say, Stage::Recovery, "Switching the iPhone to recovery mode", None);
        *stage = Stage::Recovery;
        phone.lockdown.enter_recovery().await.map_err(plain)?;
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
    boot_installer(phone, &mut archive, &identity, &ticket, reach).await?;

    step(say, *stage, "Waiting for the iPhone to start the installer", None);
    let addr = reach.mux();
    let mut restored = RestoredClient::connect_by_ecid(&addr, job.ecid, LABEL, Duration::from_secs(180))
        .await
        .map_err(|_| "The iPhone did not start the installer.".to_string())?;
    let device = restored.device_id.ok_or("The iPhone did not start the installer.")?;
    trust_channel(Arc::new(Ports { addr: addr.clone(), device })).await;

    *stage = Stage::Installing;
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
    let value = lockdown.get_value(Some(key), None).await.ok()?;
    value.as_data().map(<[u8]>::to_vec)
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
    let needed = phone.lockdown.get_value(Some("HasSiDP"), None).await.ok().and_then(|v| v.as_boolean());
    if needed != Some(true) {
        return Ok(());
    }
    step(say, stage, "Enter the passcode on the iPhone if it asks", None);
    let failed = |e: IdeviceError| format!("The iPhone did not agree to keep its data, so the update was not started. ({e})");
    let request = img4::build_preboard_manifest(identity, job.board, job.chip).map_err(failed)?;
    let service = PreboardServiceClient::service_name().to_string();
    let mut preboard = PreboardServiceClient::new(phone.service(&service).await?);
    let answer = tokio::time::timeout(Duration::from_secs(180), preboard.create_stashbag(&request))
        .await
        .map_err(|_| "No passcode was entered on the iPhone, so the update was not started.".to_string())?;
    if let StashbagOutcome::CommitRequired = answer.map_err(failed)? {
        let mut preboard = PreboardServiceClient::new(phone.service(&service).await?);
        preboard.commit_stashbag(ticket).await.map_err(failed)?;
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
    phone.send_buffer(&signed).await.map_err(plain)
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
        if let Ok(link) = ports.open(FDR_CTRL_PORT).await {
            let mut channel = FdrClient::new(link);
            if let Ok(port) = channel.ctrl_handshake().await {
                tokio::spawn(run_fdr_listener(channel, ports, port));
                return;
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

// ---------------------------------------------------------------- leaving recovery

async fn leave_recovery(reach: &impl Reach, ecid: u64) -> Result<(), String> {
    let link = reach.usb(ecid, Duration::from_secs(10)).await.map_err(plain)?;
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
pub fn exit_recovery() -> Result<(), String> {
    if running() {
        return Err("A restore is running.".into());
    }
    let waiting = recovery_usb::list();
    match waiting.as_slice() {
        [phone] if phone.dfu => Err("The iPhone is in DFU mode. Restart it with its buttons: press volume up, press volume down, then hold the side button until the Apple logo shows.".into()),
        [phone] => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?
            .block_on(leave_recovery(&Real, phone.ecid)),
        [] => Err("No iPhone in recovery mode is connected.".into()),
        _ => Err("More than one iPhone is in recovery mode. Leave only one plugged in.".into()),
    }
}

/// What is plugged in, without talking to the phone. `key` changes whenever a
/// phone comes, goes or becomes readable, so the page knows when to look again.
pub fn plugged() -> Value {
    use std::hash::{DefaultHasher, Hash, Hasher};
    if running() {
        return json!({ "mode": "busy", "key": "busy" });
    }
    let (waiting, normal) = (recovery_usb::list(), apple::connected());
    let mode = match waiting.first() {
        Some(p) if p.dfu => "dfu",
        Some(_) => "recovery",
        None if !normal.is_empty() => "normal",
        None => "none",
    };
    let mut hash = DefaultHasher::new();
    normal.hash(&mut hash);
    for p in &waiting {
        (p.ecid, p.dfu).hash(&mut hash);
    }
    json!({ "mode": mode, "key": format!("{:x}", hash.finish()) })
}

#[cfg(test)]
#[path = "restore_tests.rs"]
mod tests;
