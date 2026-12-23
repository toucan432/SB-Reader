//! iPhone backups on this PC, and moving everything from one iPhone to another.
//! Uses the backup service of iOS itself, the one iTunes uses, so the files can be
//! opened by iTunes and Apple Devices too. A second copy of the app does the work.

use crate::apple::{self, Trusted};
use crate::firmware;
use crate::restore::{self, Say, Stage};
use idevice::afc::{opcode::AfcFopenMode, AfcClient};
use idevice::installation_proxy::InstallationProxyClient;
use idevice::mobilebackup2::{BackupDelegate, BackupProgress, DirEntryInfo, FsBackupDelegate, MobileBackup2Client, RestoreOptions};
use idevice::{IdeviceError, IdeviceService};
use plist::{Dictionary, Value as Plist};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::future::Future;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const WORKER_ARG: &str = "--backup-worker";
/// Our own note in a backup's folder. Only written when the backup is complete.
const NOTE: &str = "sb-reader.json";
const STOP: &str = "backup-stop";
const STOPPED: &str = "The backup was stopped.";
/// An iPhone can be busy for minutes without a word, but not this long
const SILENCE: Duration = Duration::from_secs(20 * 60);
const KEPT: &str = "Nothing on the iPhone was changed.";
const HALFWAY: &str = "The backup on this PC is still complete. If the iPhone does not start properly, erase it on the Flash page and put the backup on it again.";

#[derive(Clone, Serialize, Deserialize)]
struct Note {
    name: String,
    model: String,
    ios: String,
    date: String,
    size: u64,
    /// Protected with the backup password that is set on the iPhone
    locked: bool,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Task {
    Backup,
    Restore,
}

/// Sent to the worker through a pipe, never written to disk
#[derive(Serialize, Deserialize)]
struct Job {
    task: Task,
    udid: String,
    model: String,
    ecid: u64,
    trust: Vec<u8>,
    /// The folder of the backup, named after the iPhone it came from
    source: String,
    password: Option<String>,
}

fn folder() -> Result<PathBuf, String> {
    // Not in Documents, which is often copied to a cloud
    dirs::home_dir().map(|d| d.join("SB-Reader Backups")).ok_or_else(|| "The user's folder could not be found.".into())
}

/// Folder names come from the page, so they must be plain names
fn is_id(id: &str) -> bool {
    (20..=60).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The note of a complete backup
fn note(dir: &Path) -> Option<Note> {
    let status = Plist::from_file(dir.join("Status.plist")).ok()?;
    let done = status.as_dictionary()?.get("SnapshotState")?.as_string()? == "finished";
    let whole = done && dir.join("Manifest.db").is_file() && dir.join("Manifest.plist").is_file();
    whole.then(|| serde_json::from_slice(&std::fs::read(dir.join(NOTE)).ok()?).ok())?
}

pub fn check() -> Result<Value, String> {
    let root = folder()?;
    let mut saved: Vec<(String, Note)> = std::fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|d| Some((d.file_name().to_str()?.to_string(), note(&d.path())?)))
        .filter(|(id, _)| is_id(id))
        .collect();
    saved.sort_by(|a, b| b.1.date.cmp(&a.1.date));
    let saved: Vec<Value> = saved
        .into_iter()
        .map(|(id, n)| json!({ "id": id, "name": n.name, "model": apple::marketing_name(&n.model), "ios": n.ios, "date": n.date, "size": n.size, "locked": n.locked }))
        .collect();
    let phones: Vec<Value> = if restore::running() {
        Vec::new()
    } else {
        apple::connected()
            .into_iter()
            .map(|(udid, ready)| match ready.then(|| apple::facts(&udid)) {
                Some(Ok(f)) => json!({
                    "id": udid, "name": apple::marketing_name(&f.model), "label": f.label, "ios": f.ios, "battery": f.battery, "find_my": f.find_my,
                    "tail": f.serial.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<String>(),
                }),
                Some(Err(e)) => json!({ "error": e }),
                None => json!({ "error": "Unlock this iPhone and tap Trust." }),
            })
            .collect()
    };
    Ok(json!({ "phones": phones, "backups": saved, "folder": root, "free": firmware::free_space(&root) }))
}

/// When this iPhone was last backed up here
pub fn last(udid: &str) -> Option<String> {
    is_id(udid).then(|| note(&folder().ok()?.join(udid))).flatten().map(|n| n.date)
}

pub fn open_folder() -> Result<(), String> {
    let dir = folder()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open::that(dir).map_err(|e| e.to_string())
}

pub fn delete(id: &str) -> Result<(), String> {
    let _busy = restore::Preparing::begin()?;
    if !is_id(id) {
        return Err("This backup was not found.".into());
    }
    remove(&folder()?.join(id)).map_err(|e| format!("The backup could not be deleted completely. ({e})"))
}

/// Our note goes first: a backup that lost only some of its files must not be offered
fn remove(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(dir.join(NOTE)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => std::fs::remove_dir_all(dir),
    }
}

/// Stops a backup. Putting a backup on a phone cannot be stopped safely.
pub fn stop() {
    if let Ok(home) = restore::home() {
        let _ = std::fs::write(home.join(STOP), "");
    }
}

fn clear_stop() -> Result<(), String> {
    match std::fs::remove_file(restore::home()?.join(STOP)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------- the buttons

pub fn back_up(id: &str, say: Say) -> Result<(), String> {
    let _busy = restore::Preparing::begin()?;
    save(id, say)
}

/// `source` is the backup, `confirmed` says that the data on the phone may go
pub fn put_back(id: &str, source: &str, password: Option<String>, confirmed: bool, say: Say) -> Result<(), String> {
    let _busy = restore::Preparing::begin()?;
    load(id, source, password, confirmed, say)
}

/// Everything from one iPhone to the other, through a backup that is kept
pub fn transfer(from: &str, to: &str, password: Option<String>, confirmed: bool, say: Say) -> Result<(), String> {
    let _busy = restore::Preparing::begin()?;
    if from == to {
        return Err("Pick two different iPhones.".into());
    }
    // What would stop the second half is said before the first one
    let (old, new) = (apple::facts(from)?, apple::facts(to)?);
    may_go_on(old.ios.as_deref().unwrap_or(""), new.ios.as_deref(), new.find_my, confirmed)?;
    let ended = Mutex::new(String::new());
    save(from, &|mut v| {
        if v["end"] == "done" {
            // The card goes on with the second half
            v = json!({ "stage": Stage::Untouched, "text": "The backup is complete", "second": true });
            *ended.lock().unwrap_or_else(|e| e.into_inner()) = "done".into();
        }
        say(v)
    })?;
    if ended.into_inner().unwrap_or_else(|e| e.into_inner()) != "done" {
        return Ok(());
    }
    // A press on Stop that was already on its way still counts
    std::thread::sleep(Duration::from_millis(1500));
    if restore::home()?.join(STOP).exists() {
        say(json!({ "end": "failed", "stage": Stage::Untouched, "text": "Stopped. The backup is kept on this PC.", "next": "Nothing on the iPhones was changed." }));
        return Ok(());
    }
    apple::find_again(to);
    load(to, from, password, confirmed, say)
}

fn save(id: &str, say: Say) -> Result<(), String> {
    clear_stop()?;
    let f = apple::facts(id)?;
    let job = Job { task: Task::Backup, udid: f.udid, model: f.model, ecid: f.ecid, trust: apple::trust_record(id)?, source: id.into(), password: None };
    run(&job, say)
}

fn load(id: &str, source: &str, password: Option<String>, confirmed: bool, say: Say) -> Result<(), String> {
    let saved = is_id(source).then(|| note(&folder().ok()?.join(source))).flatten().ok_or("This backup is not complete or was deleted.")?;
    let f = apple::facts(id)?;
    may_go_on(&saved.ios, f.ios.as_deref(), f.find_my, confirmed)?;
    let password = password.filter(|p| !p.is_empty());
    if saved.locked && password.is_none() {
        return Err("This backup has a password. It is the one that was set for backups on the old iPhone.".into());
    }
    let password = password.filter(|_| saved.locked);
    let job = Job { task: Task::Restore, udid: f.udid, model: f.model, ecid: f.ecid, trust: apple::trust_record(id)?, source: source.into(), password };
    run(&job, say)
}

fn may_go_on(saved_ios: &str, ios: Option<&str>, find_my: Option<bool>, confirmed: bool) -> Result<(), String> {
    if !confirmed {
        return Err("Replacing what is on the iPhone was not confirmed.".into());
    }
    if find_my == Some(true) {
        return Err("Find My is on. Turn it off on the iPhone that receives the data: Settings, your name, Find My.".into());
    }
    let number = |v: &str| v.split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>();
    match ios {
        Some(ios) if number(ios) < number(saved_ios) => Err(format!(
            "The data comes from iOS {saved_ios} and this iPhone has iOS {ios}. Install the newest iOS on it first, on the Flash page."
        )),
        Some(_) => Ok(()),
        None => Err("The iOS version of this iPhone cannot be read.".into()),
    }
}

fn run(job: &Job, say: Say) -> Result<(), String> {
    let line = serde_json::to_string(job).map_err(|e| e.to_string())?;
    restore::run_worker(WORKER_ARG, &line, &|stage| if stage == Stage::Untouched { KEPT } else { HALFWAY }, say)
}

// ---------------------------------------------------------------- the worker

fn tell(v: Value) {
    // The app may be closed meanwhile. The work goes on without a reader.
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}").and_then(|_| out.flush());
}

pub fn worker() {
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return;
    }
    let Ok(job) = serde_json::from_str::<Job>(&line) else { return };
    let Some(_held) = restore::home().ok().and_then(|h| restore::hold(&h, job.ecid)) else {
        tell(json!({ "end": "failed", "stage": Stage::Untouched, "text": "This iPhone is busy.", "next": KEPT }));
        return;
    };
    restore::stay_awake();
    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else { return };
    let mut stage = Stage::Untouched;
    let result = runtime.block_on(async {
        match job.task {
            Task::Backup => take(&job).await,
            Task::Restore => give(&job, &mut stage).await,
        }
    });
    match result {
        Ok(text) => tell(json!({ "end": "done", "stage": stage, "text": text })),
        Err(why) => tell(json!({ "end": "failed", "stage": stage, "text": why, "next": if stage == Stage::Untouched { KEPT } else { HALFWAY } })),
    }
}

fn plain(e: IdeviceError) -> String {
    match e {
        IdeviceError::Socket(_) => "The connection to the iPhone was lost. Check the cable and keep the iPhone unlocked.".into(),
        other => other.to_string(),
    }
}

/// What the iPhone says at the end. Without a clear yes it did not work.
fn answer(end: Option<Dictionary>) -> Result<(), String> {
    let Some(end) = end else {
        return Err("The iPhone ended the connection before it was done.".into());
    };
    let code = end.get("ErrorCode").and_then(|c| c.as_signed_integer()).unwrap_or(-1);
    let said = end.get("ErrorDescription").and_then(|d| d.as_string()).unwrap_or("no reason given");
    Err(match code {
        0 => return Ok(()),
        105 => "There is not enough free space.".into(),
        205 => "The iPhone has an older iOS than the backup. Install the newest iOS on it first.".into(),
        207 => "The backup password is not right.".into(),
        208 => "The iPhone is locked. Unlock it, keep it unlocked and try again.".into(),
        211 => "Find My is on. Turn it off on this iPhone first.".into(),
        _ => format!("The iPhone stopped it: {said} ({code})"),
    })
}

async fn open(job: &Job) -> Result<(Trusted, MobileBackup2Client), String> {
    let mut phone = apple::open_trusted(&job.udid, &job.trust).await?;
    phone.must_be(job.ecid, &job.model).await?;
    let mut link = phone.service("com.apple.mobilebackup2").await?;
    link.set_udid(job.udid.clone());
    let client = tokio::time::timeout(Duration::from_secs(60), MobileBackup2Client::from_stream(link))
        .await
        .map_err(|_| "The iPhone did not answer. Unlock it and try again.".to_string())?
        .map_err(plain)?;
    Ok((phone, client))
}

async fn text(phone: &mut Trusted, key: &str) -> String {
    let value = phone.lockdown.get_value(Some(key), None).await;
    value.ok().and_then(|v| v.as_string().map(String::from)).unwrap_or_default()
}

async fn take(job: &Job) -> Result<String, String> {
    let dir = folder()?.join(&job.source);
    let old = dir.with_file_name(format!("{}-old", job.source));
    let done = make(job, &dir, &old).await;
    if old.exists() {
        // After a success this deletes the old one, otherwise the old one is back
        let _ = bring_back(&dir, &old);
    }
    done
}

async fn make(job: &Job, dir: &Path, old: &Path) -> Result<String, String> {
    tell(json!({ "stage": Stage::Untouched, "text": "Starting the backup", "detail": "Unlock the iPhone. If it asks for its passcode, enter it there.", "can_stop": true }));
    let (mut phone, mut client) = open(job).await?;
    let root = folder()?;
    let unsaved = |e: std::io::Error| format!("The backup could not be saved on this PC. ({e})");
    set_aside(dir, old).map_err(unsaved)?;
    std::fs::create_dir_all(dir).map_err(unsaved)?;
    let info = about(&mut phone, job).await;
    let disk = Disk::new("Backing up", Stage::Untouched, true);
    let end = tokio::select! {
        end = client.backup_from_path(&root, Some(&job.source), None, &disk) => end,
        why = disk.watch() => return Err(why),
    };
    if disk.stopped() {
        return Err(STOPPED.into());
    }
    answer(end.map_err(plain)?)?;
    tell(json!({ "stage": Stage::Untouched, "text": "Checking the backup" }));
    let said = |key: &str| info.get(key).and_then(|v| v.as_string()).unwrap_or_default().to_string();
    let (name, ios) = (said("Device Name"), said("Product Version"));
    Plist::Dictionary(info).to_file_xml(dir.join("Info.plist")).map_err(|e| e.to_string())?;
    if ios.is_empty() {
        return Err("The iPhone did not say its iOS version, so this backup could not be put on a phone safely. Try again.".into());
    }
    let made = Note {
        name,
        model: job.model.clone(),
        ios,
        date: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        size: size_of(dir),
        locked: is_locked(dir)?,
    };
    std::fs::write(dir.join(NOTE), serde_json::to_vec(&made).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    note(dir).ok_or("The backup is not complete. Try again.")?;
    Ok("The backup is complete.".into())
}

/// Puts a complete backup aside while a new one is made, so stopping or failing
/// halfway never costs the old one.
fn set_aside(dir: &Path, old: &Path) -> std::io::Result<()> {
    if old.exists() {
        // From a time the PC went off halfway
        bring_back(dir, old)?;
    }
    if note(dir).is_some() {
        std::fs::rename(dir, old)?;
    }
    Ok(())
}

fn bring_back(dir: &Path, old: &Path) -> std::io::Result<()> {
    if note(dir).is_some() || note(old).is_none() {
        return remove(old); // the new one was finished after all
    }
    if dir.exists() {
        remove(dir)?;
    }
    std::fs::rename(old, dir)
}

/// Said by the backup itself
fn is_locked(dir: &Path) -> Result<bool, String> {
    let manifest = Plist::from_file(dir.join("Manifest.plist")).map_err(|e| e.to_string())?;
    let said = manifest.as_dictionary().and_then(|d| d.get("IsEncrypted")).and_then(|v| v.as_boolean());
    said.ok_or_else(|| "The backup is not complete. Try again.".into())
}

fn size_of(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| match f.metadata() {
            Ok(m) if m.is_dir() => size_of(&f.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// The Info.plist that belongs to a backup: which iPhone it is, and its apps, so
/// the other iPhone can get them from the App Store again.
async fn about(phone: &mut Trusted, job: &Job) -> Dictionary {
    let mut info = Dictionary::new();
    for (name, key) in [
        ("Device Name", "DeviceName"),
        ("Display Name", "DeviceName"),
        ("Product Type", "ProductType"),
        ("Product Version", "ProductVersion"),
        ("Build Version", "BuildVersion"),
        ("Serial Number", "SerialNumber"),
        ("IMEI", "InternationalMobileEquipmentIdentity"),
        ("Phone Number", "PhoneNumber"),
    ] {
        let value = text(phone, key).await;
        if !value.is_empty() {
            info.insert(name.into(), value.into());
        }
    }
    info.insert("Unique Identifier".into(), job.udid.to_uppercase().into());
    info.insert("Target Identifier".into(), job.udid.clone().into());
    info.insert("Target Type".into(), "Device".into());
    info.insert("GUID".into(), format!("{:032X}", u128::from(job.ecid)).into());
    info.insert("iTunes Version".into(), "12.13".into());
    info.insert("Last Backup Date".into(), Plist::Date(std::time::SystemTime::now().into()));
    let (mut names, mut apps) = (Vec::new(), Dictionary::new());
    for app in installed(phone).await.unwrap_or_default() {
        let Some(mut app) = app.into_dictionary() else { continue };
        let Some(id) = app.get("CFBundleIdentifier").and_then(|i| i.as_string()).map(String::from) else { continue };
        names.push(Plist::from(id.clone()));
        if let (Some(sinf), Some(meta)) = (app.remove("ApplicationSINF"), app.remove("iTunesMetadata")) {
            let one: Dictionary = [("ApplicationSINF".to_string(), sinf), ("iTunesMetadata".to_string(), meta)].into_iter().collect();
            apps.insert(id, one.into());
        }
    }
    info.insert("Installed Applications".into(), names.into());
    info.insert("Applications".into(), apps.into());
    info
}

async fn installed(phone: &mut Trusted) -> Result<Vec<Plist>, String> {
    let mut proxy = InstallationProxyClient::new(phone.service("com.apple.mobile.installation_proxy").await?);
    let wanted = ["CFBundleIdentifier", "ApplicationSINF", "iTunesMetadata"].map(Plist::from).to_vec();
    let ask: Dictionary = [("ApplicationType".to_string(), Plist::from("User")), ("ReturnAttributes".to_string(), wanted.into())].into_iter().collect();
    tokio::time::timeout(Duration::from_secs(60), proxy.browse(Some(ask.into())))
        .await
        .map_err(|_| "no answer".to_string())?
        .map_err(plain)
}

async fn give(job: &Job, stage: &mut Stage) -> Result<String, String> {
    tell(json!({ "stage": Stage::Untouched, "text": "Preparing the iPhone", "detail": "Unlock the iPhone. If it asks for its passcode, enter it there." }));
    let (mut phone, mut client) = open(job).await?;
    let root = folder()?;
    let apps = send_app_list(&mut phone, &root.join(&job.source)).await.is_ok();
    *stage = Stage::Installing;
    let mut how = RestoreOptions::new().with_system_files(true).with_preserve_settings(false).with_remove_items_not_restored(true);
    if let Some(p) = &job.password {
        how = how.with_password(p);
    }
    let disk = Disk::new("Copying to the iPhone", Stage::Installing, false);
    let end = tokio::select! {
        end = client.restore_from_path(&root, Some(&job.source), Some(how), &disk) => end.map_err(plain)?,
        why = disk.watch() => return Err(why),
    };
    // Refused before a single file went over
    if disk.sent.load(Ordering::Relaxed) == 0 && answer(end.clone()).is_err() {
        *stage = Stage::Untouched;
    }
    answer(end)?;
    Ok(if apps {
        "The data is on the iPhone.".into()
    } else {
        "The data is on the iPhone. Its apps have to be installed from the App Store by hand.".into()
    })
}

/// Tells the iPhone which apps to get from the App Store after it has restarted
async fn send_app_list(phone: &mut Trusted, dir: &Path) -> Result<(), String> {
    let info = Plist::from_file(dir.join("Info.plist")).map_err(|e| e.to_string())?;
    let apps = info.as_dictionary().and_then(|d| d.get("Applications")).cloned().ok_or("no apps")?;
    let mut bytes = Vec::new();
    apps.to_writer_xml(&mut bytes).map_err(|e| e.to_string())?;
    let mut afc = AfcClient::new(phone.service("com.apple.afc").await?);
    let send = async {
        // Already there is fine too
        let _ = afc.mk_dir("/iTunesRestore").await;
        let mut file = afc.open("/iTunesRestore/RestoreApplications.plist", AfcFopenMode::WrOnly).await?;
        file.write_entire(&bytes).await?;
        file.close().await
    };
    tokio::time::timeout(Duration::from_secs(60), send).await.map_err(|_| "no answer".to_string())?.map_err(plain)
}

type Later<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
type Done<T> = Result<T, IdeviceError>;

/// The files on this PC, plus the progress and the Stop button
struct Disk {
    text: &'static str,
    stage: Stage,
    stop: Option<PathBuf>,
    looked: Mutex<Option<Instant>>,
    shown: Mutex<Option<Instant>>,
    sent: AtomicU64,
    heard: Mutex<Instant>,
}

impl Disk {
    fn new(text: &'static str, stage: Stage, can_stop: bool) -> Disk {
        let stop = can_stop.then(|| restore::home().ok()).flatten().map(|h| h.join(STOP));
        Disk { text, stage, stop, looked: Mutex::new(None), shown: Mutex::new(None), sent: AtomicU64::new(0), heard: Mutex::new(Instant::now()) }
    }

    fn hear(&self) {
        *self.heard.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    /// Ends when Stop was pressed or the iPhone has been silent for too long
    async fn watch(&self) -> String {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if self.stopped() {
                return STOPPED.into();
            }
            if self.heard.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > SILENCE {
                return "The iPhone has stopped answering. Unlock it, check the cable and try again.".into();
            }
        }
    }

    fn stopped(&self) -> bool {
        self.stop.as_ref().is_some_and(|f| f.exists())
    }
}

/// True at most twice a second
fn due(last: &Mutex<Option<Instant>>) -> bool {
    let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
    let yes = last.is_none_or(|t| t.elapsed() >= Duration::from_millis(500));
    if yes {
        *last = Some(Instant::now());
    }
    yes
}

impl BackupDelegate for Disk {
    fn get_free_disk_space(&self, path: &Path) -> u64 {
        FsBackupDelegate.get_free_disk_space(path)
    }
    fn open_file_read<'a>(&'a self, path: &'a Path) -> Later<'a, Done<Box<dyn Read + Send>>> {
        self.hear();
        Box::pin(async move { FsBackupDelegate.open_file_read(path).await })
    }
    fn create_file_write<'a>(&'a self, path: &'a Path) -> Later<'a, Done<Box<dyn Write + Send>>> {
        self.hear();
        Box::pin(async move {
            if due(&self.looked) && self.stopped() {
                return Err(IdeviceError::InternalError("stopped".into()));
            }
            FsBackupDelegate.create_file_write(path).await
        })
    }
    fn create_dir_all<'a>(&'a self, path: &'a Path) -> Later<'a, Done<()>> {
        Box::pin(async move { FsBackupDelegate.create_dir_all(path).await })
    }
    fn remove<'a>(&'a self, path: &'a Path) -> Later<'a, Done<()>> {
        Box::pin(async move { FsBackupDelegate.remove(path).await })
    }
    fn rename<'a>(&'a self, from: &'a Path, to: &'a Path) -> Later<'a, Done<()>> {
        Box::pin(async move { FsBackupDelegate.rename(from, to).await })
    }
    fn copy<'a>(&'a self, src: &'a Path, dst: &'a Path) -> Later<'a, Done<()>> {
        Box::pin(async move { FsBackupDelegate.copy(src, dst).await })
    }
    fn exists<'a>(&'a self, path: &'a Path) -> Later<'a, bool> {
        Box::pin(async move { FsBackupDelegate.exists(path).await })
    }
    fn is_dir<'a>(&'a self, path: &'a Path) -> Later<'a, bool> {
        Box::pin(async move { FsBackupDelegate.is_dir(path).await })
    }
    fn list_dir<'a>(&'a self, path: &'a Path) -> Later<'a, Done<Vec<DirEntryInfo>>> {
        Box::pin(async move { FsBackupDelegate.list_dir(path).await })
    }

    fn on_progress(&self, p: BackupProgress) {
        self.hear();
        self.sent.fetch_max(p.session_bytes_done, Ordering::Relaxed);
        if due(&self.shown) {
            let percent = (p.overall_progress > 0.0).then(|| p.overall_progress.min(100.0) as u64);
            tell(json!({
                "stage": self.stage,
                "text": self.text,
                "detail": format!("{:.2} GB copied. Keep the iPhone plugged in.", p.session_bytes_done as f64 / 1e9),
                "percent": percent,
                "can_stop": self.stop.is_some(),
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "00008030-000000000000TEST";

    #[test]
    fn data_never_goes_to_the_wrong_phone_or_an_older_ios() {
        assert!(may_go_on("16.7.16", Some("16.7.16"), Some(false), true).is_ok());
        assert!(may_go_on("16.7.9", Some("16.7.16"), None, true).is_ok(), "numbers, not text");
        assert!(may_go_on("26.2", Some("18.7"), Some(false), true).is_err());
        assert!(may_go_on("16.7", Some("18.7"), Some(true), true).is_err(), "Find My");
        assert!(may_go_on("16.7", Some("18.7"), Some(false), false).is_err(), "not confirmed");
        assert!(may_go_on("16.7", None, Some(false), true).is_err());
    }

    #[test]
    fn only_a_clear_yes_counts() {
        let end = |code: i64| Some([("ErrorCode".to_string(), Plist::from(code))].into_iter().collect::<Dictionary>());
        assert!(answer(end(0)).is_ok());
        assert!(answer(end(207)).unwrap_err().contains("password"));
        assert!(answer(end(9)).unwrap_err().contains("(9)"));
        assert!(answer(Some(Dictionary::new())).is_err());
        assert!(answer(None).is_err());
    }

    #[test]
    fn folder_names_cannot_leave_the_backup_folder() {
        assert!(is_id(ID));
        assert!(is_id(&"a1".repeat(20)));
        for bad in ["", "..", "../../../../../../Windows", "C:\\Users\\someone\\files", "00008030/000000000000TEST"] {
            assert!(!is_id(bad), "{bad}");
        }
    }

    #[test]
    fn a_backup_that_was_cut_off_is_not_offered() {
        let dir = std::env::temp_dir().join(format!("sbr-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state = |s: &str| {
            let d: Dictionary = [("SnapshotState".to_string(), Plist::from(s))].into_iter().collect();
            Plist::from(d).to_file_xml(dir.join("Status.plist")).unwrap();
        };
        state("finished");
        std::fs::write(dir.join("Manifest.db"), "x").unwrap();
        std::fs::write(dir.join("Manifest.plist"), "x").unwrap();
        assert!(note(&dir).is_none(), "our note is missing");
        let n = Note { name: "TEST".into(), model: "iPhone10,1".into(), ios: "16.7".into(), date: "x".into(), size: 1, locked: false };
        std::fs::write(dir.join(NOTE), serde_json::to_vec(&n).unwrap()).unwrap();
        assert!(note(&dir).is_some());
        assert!(size_of(&dir) > 2);
        for (said, locked) in [(true, true), (false, false)] {
            let d: Dictionary = [("IsEncrypted".to_string(), Plist::from(said))].into_iter().collect();
            Plist::from(d).to_file_xml(dir.join("Manifest.plist")).unwrap();
            assert_eq!(is_locked(&dir), Ok(locked));
        }
        state("uploading");
        assert!(note(&dir).is_none(), "a newer one was cut off");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_failed_backup_never_costs_the_old_one() {
        let root = std::env::temp_dir().join(format!("sbr-backup-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (dir, old) = (root.join("ID"), root.join("ID-old"));
        let fill = |name: &str| {
            std::fs::create_dir_all(&dir).unwrap();
            let d: Dictionary = [("SnapshotState".to_string(), Plist::from("finished"))].into_iter().collect();
            Plist::from(d).to_file_xml(dir.join("Status.plist")).unwrap();
            std::fs::write(dir.join("Manifest.db"), "x").unwrap();
            std::fs::write(dir.join("Manifest.plist"), "x").unwrap();
            let n = Note { name: name.into(), model: "iPhone10,1".into(), ios: "16.7".into(), date: "x".into(), size: 1, locked: false };
            std::fs::write(dir.join(NOTE), serde_json::to_vec(&n).unwrap()).unwrap();
        };
        let name = || note(&dir).map(|n| n.name);
        fill("first");
        // Fails halfway
        set_aside(&dir, &old).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Manifest.db"), "half").unwrap();
        bring_back(&dir, &old).unwrap();
        assert_eq!((name().as_deref(), old.exists()), (Some("first"), false));
        // The PC goes off halfway, then the next one starts
        set_aside(&dir, &old).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        set_aside(&dir, &old).unwrap();
        assert!(note(&old).is_some() && !dir.exists());
        // Works
        fill("second");
        bring_back(&dir, &old).unwrap();
        assert_eq!((name().as_deref(), old.exists()), (Some("second"), false));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_half_deleted_backup_is_not_offered() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("sbr-backup-del-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("7a")).unwrap();
        for f in ["7a/file", NOTE] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("7a/file")).unwrap();
        assert!(remove(&dir).is_err());
        assert!(!dir.join(NOTE).exists());
        drop(held);
        remove(&dir).unwrap();
        assert!(!dir.exists());
    }

    #[test]
    fn stop_works_while_the_iphone_is_silent() {
        let stop = std::env::temp_dir().join(format!("sbr-stop-{}", std::process::id()));
        std::fs::write(&stop, "").unwrap();
        let disk = Disk { stop: Some(stop.clone()), ..Disk::new("TEST", Stage::Untouched, false) };
        let run = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let end = run.block_on(async { tokio::time::timeout(Duration::from_secs(5), disk.watch()).await });
        std::fs::remove_file(stop).unwrap();
        assert_eq!(end.unwrap(), STOPPED);
    }
}
