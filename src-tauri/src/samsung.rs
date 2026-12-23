//! Samsung phones: gets the newest firmware from Samsung and installs it with the
//! data kept. A second copy of the app writes to the phone, like for iPhones.
//!
//! Only BL, AP, CP and HOME_CSC are used. The plain CSC file erases the phone and
//! is never unpacked.

use crate::adb::{self, AdbSocketClient};
use crate::firmware;
use crate::restore::{self, Pace, Say, Stage};
use nusb::MaybeFuture;
use samloader_fus::{futures::io::AsyncReadExt, DataSource, FusClient, ParallelDataSource};
use samloader_odin::futures::{executor::block_on, io::AllowStdIo};
use samloader_odin::usb::UsbBackendOption;
use samloader_odin::{FlashEvent, FlashProgress, FlashRequest, OdinConnection, OdinSession, RebootMode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const WORKER_ARG: &str = "--samsung-worker";
const MIN_BATTERY: i64 = 30;
/// The files to install, and how their names start
const PARTS: [&str; 4] = ["BL_", "AP_", "CP_", "HOME_CSC_"];
const UNFINISHED: &str = "samsung-unfinished.json";
const NOT_CHANGED: &str = "Nothing on the phone was changed.";
const HALFWAY: &str = "The data is most likely still there. Leave the phone plugged in and press Finish flash. If that does not work, hold Volume down and the Side button for 10 seconds, then try again.";

#[derive(Debug, Clone, Serialize)]
pub struct Phone {
    id: String,
    name: String,
    model: String,
    region: String,
    version: String,
    android: String,
    battery: Option<i64>,
    color: Option<&'static str>,
    tail: String,
}

impl Phone {
    fn problem(&self) -> Option<String> {
        if !is_model(&self.model) || !is_region(&self.region) || tail(&self.version).is_none() {
            return Some("This phone does not say its exact model, region and version, so the right firmware cannot be picked.".into());
        }
        match self.battery {
            Some(b) if b < MIN_BATTERY => Some(format!("Charge the phone to {MIN_BATTERY}% first.")),
            None => Some("The battery level cannot be read.".into()),
            _ => None,
        }
    }
}

fn is_model(s: &str) -> bool {
    s.strip_prefix("SM-").is_some_and(|r| (4..=8).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
}

fn is_region(s: &str) -> bool {
    s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// The end of a version, like QIZK2: bootloader number, Android, year, month, build.
/// Each is one sign, counting 0 to 9 and then A to Z.
fn tail(version: &str) -> Option<&str> {
    let ok = version.len() >= 10 && version.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    ok.then(|| &version[version.len() - 5..])
}

/// A phone refuses an older bootloader, and older Android over newer data does not start.
fn not_older(new: &str, old: &str) -> bool {
    matches!((tail(new), tail(old)), (Some(n), Some(o)) if n[..1] >= o[..1] && n[1..] >= o[1..])
}

/// The Samsung phones on a cable that are switched on and allow USB debugging
fn phones() -> Vec<Phone> {
    let sock = AdbSocketClient::new();
    let Ok(list) = sock.host_query("host:devices-l", 3000) else { return Vec::new() };
    list.lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let (id, state) = (words.next()?, words.next()?);
            // Over Wi-Fi the name is an address or a service
            (state == "device" && !id.contains(':') && !id.contains("._")).then_some(id)
        })
        .filter_map(|id| read_phone(&sock, id))
        .collect()
}

fn read_phone(sock: &AdbSocketClient, id: &str) -> Option<Phone> {
    // Every answer has its own label, so an empty one or a stray message never lands in another's place.
    // grep reads to the end: when it stops early, dumpsys writes an error among the answers.
    const ASK: &str = "for p in ro.product.manufacturer ro.product.model ro.csc.sales_code ro.build.PDA ro.build.version.release ril.product_code; do echo \"$p=$(getprop $p)\"; done; dumpsys battery 2>/dev/null | grep '^ *level:'; echo \"device_name=$(settings get global device_name 2>/dev/null)\"";
    phone_from(id, &sock.shell(id, ASK, 6000).ok()?)
}

fn phone_from(id: &str, answer: &str) -> Option<Phone> {
    let at = |key: &str| {
        let found = answer.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix(['=', ':']));
        found.unwrap_or("").trim().to_string()
    };
    if !at("ro.product.manufacturer").eq_ignore_ascii_case("samsung") {
        return None;
    }
    let (model, given) = (at("ro.product.model"), at("device_name"));
    Some(Phone {
        id: id.into(),
        name: if given.is_empty() || given == "null" { model.clone() } else { given },
        color: crate::models::samsung_color(&model, &at("ril.product_code")),
        tail: crate::models::serial_tail(id),
        model,
        region: at("ro.csc.sales_code"),
        version: at("ro.build.PDA"),
        android: at("ro.build.version.release"),
        battery: at("level").parse().ok(),
    })
}

fn find(id: &str) -> Result<Phone, String> {
    let phone = phones()
        .into_iter()
        .find(|p| p.id == id)
        .ok_or("This phone is not connected any more. Plug it in, unlock it and allow USB debugging.")?;
    match phone.problem() {
        Some(why) => Err(why),
        None => Ok(phone),
    }
}

/// What the page shows: the phones, and a flash that still has to be finished
pub fn check() -> Result<Value, String> {
    let phones = phones();
    // It runs normally again, so there is nothing left to finish
    if !restore::running() && saved().is_some_and(|j| phones.iter().any(|p| p.id == j.id)) {
        let _ = std::fs::remove_file(folder()?.join(UNFINISHED));
    }
    let list: Vec<Value> = phones
        .into_iter()
        .map(|p| {
            let mut v = json!(p);
            v["block"] = json!(p.problem());
            v["title"] = json!(crate::models::resolve_marketing_name(Some(&p.model), None, None));
            v
        })
        .collect();
    let unfinished = if restore::running() || !in_download_mode() { None } else { saved().map(|j| json!({ "name": j.name, "model": j.model })) };
    Ok(json!({ "phones": list, "unfinished": unfinished }))
}

fn in_download_mode() -> bool {
    runtime().is_ok_and(|r| r.block_on(samloader_odin::usb::detect_device(UsbBackendOption::Vcom, false)).unwrap_or(false))
}

/// In download mode they all look the same, so only one may be there
fn only_one() -> Result<(), String> {
    let found = nusb::list_devices().wait().map(|l| l.filter(|d| d.vendor_id() == 0x04E8 && d.product_id() == 0x685D).count());
    match found {
        Ok(n) if n > 1 => Err("More than one Samsung phone is in download mode. Leave only the right one plugged in.".into()),
        _ => Ok(()),
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- the firmware

fn folder() -> Result<PathBuf, String> {
    Ok(restore::home()?.join("samsung"))
}

fn offline(e: impl std::fmt::Display) -> String {
    format!("Samsung's server did not answer as expected. Check the internet connection and try again. ({e})")
}

/// The newest version for this phone, whole and as the phone shows it
async fn newest(phone: &Phone) -> Result<(String, String), String> {
    let client = FusClient::new().map_err(offline)?;
    let full = client.fetch_history(&phone.model, &phone.region).await.map_err(offline)?.latest;
    let short = full.split('/').next().unwrap_or("").to_string();
    if tail(&short).is_none() {
        return Err("Samsung lists no firmware for this model and region.".into());
    }
    if !not_older(&short, &phone.version) {
        return Err("The phone has a newer version than Samsung offers for it, so it cannot be flashed.".into());
    }
    Ok((full, short))
}

/// Where the unpacked files of a version are
fn place(phone: &Phone, short: &str) -> Result<PathBuf, String> {
    Ok(folder()?.join(format!("{}_{}_{short}", phone.model, phone.region)))
}

pub fn latest(id: &str) -> Result<Value, String> {
    let phone = find(id)?;
    let (_, short) = runtime()?.block_on(newest(&phone))?;
    let ready = parts(&place(&phone, &short)?, &phone.model).is_ok();
    Ok(json!({ "version": short, "same": short == phone.version, "ready": ready }))
}

/// Downloads and unpacks the firmware if it is not there yet, then checks it.
/// Nothing is sent to the phone.
fn get(phone: &Phone, say: Say) -> Result<(PathBuf, String), String> {
    let run = runtime()?;
    say(json!({ "stage": Stage::Untouched, "text": "Asking Samsung for the newest version" }));
    let (full, short) = run.block_on(newest(phone))?;
    let to = place(phone, &short)?;
    if parts(&to, &phone.model).is_err() {
        let zip = to.with_extension("zip");
        if !zip.is_file() {
            run.block_on(fetch(phone, &full, &zip, say))?;
        }
        unpack(&zip, &to, say)?;
        let _ = std::fs::remove_file(&zip);
    }
    if let Err(why) = verify(&parts(&to, &phone.model)?, say) {
        // A damaged file must not be found again next time
        if !restore::stopping() {
            let _ = std::fs::remove_dir_all(&to);
        }
        return Err(why);
    }
    Ok((to, short))
}

async fn fetch(phone: &Phone, full: &str, zip: &Path, say: Say<'_>) -> Result<(), String> {
    let client = FusClient::new().map_err(offline)?;
    let info = client.fetch_binary_info(&phone.model, &phone.region, full).await.map_err(offline)?;
    if !info.filename().starts_with(&format!("{}_", phone.model)) {
        return Err("Samsung offered a file for another model, so it was not used.".into());
    }
    let source = ParallelDataSource::new(client.init_download(info).await.map_err(offline)?, 4);
    let total = source.size();
    let dir = folder()?;
    std::fs::create_dir_all(&dir).map_err(|e| disk(&e))?;
    let part = zip.with_extension("part");
    let mut done = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if done > total {
        std::fs::remove_file(&part).map_err(|e| disk(&e))?;
        done = 0;
    }
    // The download, and the unpacked files next to it
    let need = (total - done) + total + total / 4;
    if let Some(free) = firmware::free_space(&dir).filter(|f| *f < need) {
        return Err(format!("Not enough space on this PC: {:.0} GB is needed, {:.0} GB is free.", need as f64 / 1e9, free as f64 / 1e9));
    }
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&part).map_err(|e| disk(&e))?;
    let (mut pace, mut shown, mut tries) = (Pace::default(), None::<Instant>, 0);
    let mut buf = vec![0u8; 1 << 20];
    while done < total {
        if restore::stopping() {
            return Err(firmware::Fail::Cancelled.to_string());
        }
        if let Ok(mut from) = source.fetch_range(done..).await {
            // Ends on an error or after a minute of silence, and goes on from there
            while let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(60), from.read(&mut buf)).await {
                if n == 0 || restore::stopping() {
                    break;
                }
                file.write_all(&buf[..n]).map_err(|e| disk(&e))?;
                done += n as u64;
                tries = 0;
                if shown.is_none_or(|t| t.elapsed() >= Duration::from_millis(500)) {
                    shown = Some(Instant::now());
                    let speed = pace.speed(Instant::now(), done);
                    say(json!({
                        "stage": Stage::Untouched,
                        "text": "Downloading the newest version from Samsung",
                        "detail": restore::download_detail(done, total, speed),
                        "percent": done * 100 / total.max(1),
                        "can_stop": true,
                        "download": true,
                    }));
                }
            }
        }
        if done < total && !restore::stopping() {
            tries += 1;
            if tries > restore::RETRIES {
                return Err("The download was cut off. Check the internet connection and start again. What was downloaded is kept.".into());
            }
            (pace, shown) = (Pace::default(), None);
            say(json!({
                "stage": Stage::Untouched,
                "text": "The internet connection was lost",
                "detail": format!("Trying again, {tries} of {}. Nothing that was downloaded is lost.", restore::RETRIES),
                "can_stop": true,
            }));
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
    file.sync_all().map_err(|e| disk(&e))?;
    drop(file);
    std::fs::rename(&part, zip).map_err(|e| disk(&e))
}

fn disk(e: &std::io::Error) -> String {
    format!("The firmware could not be saved on this PC. ({e})")
}

/// The part a file belongs to. Nothing for the CSC file that erases the phone.
fn part_of(name: &str) -> Option<usize> {
    let plain = !name.contains(['/', '\\', ':']) && name.ends_with(".tar.md5");
    PARTS.iter().position(|p| plain && name.starts_with(p))
}

fn unpack(zip: &Path, to: &Path, say: Say) -> Result<(), String> {
    // Deleted, or the same damaged file would be found again next time
    let bad = |e: &dyn std::fmt::Display| {
        let _ = std::fs::remove_file(zip);
        format!("The downloaded file is damaged. Start again to download it once more. ({e})")
    };
    let mut archive = zip::ZipArchive::new(BufReader::new(File::open(zip).map_err(|e| disk(&e))?)).map_err(|e| bad(&e))?;
    let names: Vec<String> = archive.file_names().filter(|n| part_of(n).is_some()).map(String::from).collect();
    let mut total = 0;
    for n in &names {
        total += archive.by_name(n).map_err(|e| bad(&e))?.size();
    }
    // Finished files only, so a stop halfway is never taken for a whole set
    let half = to.with_extension("half");
    let _ = std::fs::remove_dir_all(&half);
    std::fs::create_dir_all(&half).map_err(|e| disk(&e))?;
    let (mut done, mut shown) = (0u64, None::<Instant>);
    let mut buf = vec![0u8; 1 << 20];
    for n in &names {
        let mut from = archive.by_name(n).map_err(|e| bad(&e))?;
        let mut file = File::create(half.join(n)).map_err(|e| disk(&e))?;
        loop {
            if restore::stopping() {
                drop(file);
                let _ = std::fs::remove_dir_all(&half);
                return Err(firmware::Fail::Cancelled.to_string());
            }
            let got = std::io::Read::read(&mut from, &mut buf).map_err(|e| match e.kind() {
                std::io::ErrorKind::InvalidData | std::io::ErrorKind::InvalidInput | std::io::ErrorKind::UnexpectedEof => bad(&e),
                _ => disk(&e),
            })?;
            if got == 0 {
                break;
            }
            file.write_all(&buf[..got]).map_err(|e| disk(&e))?;
            done += got as u64;
            if shown.is_none_or(|t| t.elapsed() >= Duration::from_millis(500)) {
                shown = Some(Instant::now());
                say(json!({ "stage": Stage::Untouched, "text": "Unpacking the files", "percent": done * 100 / total.max(1), "can_stop": true }));
            }
        }
        file.sync_all().map_err(|e| disk(&e))?;
    }
    let _ = std::fs::remove_dir_all(to);
    std::fs::rename(&half, to).map_err(|e| disk(&e))
}

/// BL, AP, CP and HOME_CSC, in this order. An error if one is missing, there twice
/// or for another model.
fn parts(dir: &Path, model: &str) -> Result<Vec<PathBuf>, String> {
    let short = model.trim_start_matches("SM-");
    let mut found: Vec<Vec<String>> = vec![Vec::new(); PARTS.len()];
    for f in std::fs::read_dir(dir).map_err(|e| disk(&e))?.flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        if let Some(n) = part_of(&name) {
            found[n].push(name);
        }
    }
    let fits = |n: usize, name: &str| n > 1 || name[PARTS[n].len()..].starts_with(short);
    found
        .iter()
        .enumerate()
        .map(|(n, names)| match &names[..] {
            [one] if fits(n, one) => Ok(dir.join(one)),
            _ => Err("The firmware is not complete or not for this model.".into()),
        })
        .collect()
}

/// Compares every file with the checksum Samsung put into it
fn verify(files: &[PathBuf], say: Say) -> Result<(), String> {
    say(json!({ "stage": Stage::Untouched, "text": "Checking the files", "can_stop": true }));
    std::thread::scope(|s| {
        let jobs: Vec<_> = files.iter().map(|f| s.spawn(|| check_file(f))).collect();
        jobs.into_iter().try_for_each(|j| j.join().unwrap_or_else(|_| Err("The files could not be checked.".into())))
    })
}

fn check_file(path: &Path) -> Result<(), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let file = File::open(path).map_err(|e| disk(&e))?;
    block_on(samloader_odin::verify_md5_footer(AllowStdIo::new(BufReader::with_capacity(4 << 20, file)), &name))
        .map_err(|_| "A downloaded file is damaged. Start again to download it once more.".to_string())
}

// ---------------------------------------------------------------- starting the worker

#[derive(Clone, Serialize, Deserialize)]
struct Job {
    id: String,
    name: String,
    model: String,
    version: String,
    dir: PathBuf,
    /// The phone is in download mode already, after a flash that did not finish
    again: bool,
}

/// The flash that did not finish, if there is one
fn saved() -> Option<Job> {
    serde_json::from_slice(&std::fs::read(folder().ok()?.join(UNFINISHED)).ok()?).ok()
}

/// The Flash button. The data stays.
pub fn flash(id: &str, say: Say) -> Result<(), String> {
    let _busy = restore::Preparing::begin()?;
    let phone = find(id)?;
    let (dir, version) = get(&phone, say)?;
    // The download took a while, so look again
    let now = find(id)?;
    if now.model != phone.model || now.region != phone.region || !not_older(&version, &now.version) {
        return Err("The phone has changed since the start. Press Flash again.".into());
    }
    if in_download_mode() {
        return Err("Another Samsung phone is in download mode. Unplug it first.".into());
    }
    let job = Job { id: phone.id, name: phone.name, model: phone.model, version, dir, again: false };
    begin(&job, say)
}

/// The Finish flash button, for a phone that is still in download mode
/// The phone cannot be asked which one it is, so the user has to say it is the right one.
pub fn finish(confirmed: bool, say: Say) -> Result<(), String> {
    if !confirmed {
        return Err("Finishing the flash was not confirmed.".into());
    }
    let _busy = restore::Preparing::begin()?;
    let job = Job { again: true, ..saved().ok_or("There is no flash to finish.")? };
    if !in_download_mode() {
        return Err("No phone in download mode is connected.".into());
    }
    only_one()?;
    verify(&parts(&job.dir, &job.model)?, say)?;
    begin(&job, say)
}

fn begin(job: &Job, say: Say) -> Result<(), String> {
    restore::last_chance_to_stop(|| say(json!({ "stage": Stage::Untouched, "text": "Checking the files" })))?;
    let line = serde_json::to_string(job).map_err(|e| e.to_string())?;
    restore::run_worker(WORKER_ARG, &line, &|stage| if stage == Stage::Untouched { NOT_CHANGED } else { HALFWAY }, say)
}

// ---------------------------------------------------------------- the worker

fn tell(v: Value) {
    // The app may be closed meanwhile. The flash goes on without a reader.
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}").and_then(|_| out.flush());
}

pub fn worker() {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return;
    }
    let Ok(job) = serde_json::from_str::<Job>(&line) else { return };
    // One Samsung phone at a time: in download mode they all look the same
    let mut key = DefaultHasher::new();
    "samsung".hash(&mut key);
    let Some(_held) = restore::home().ok().and_then(|h| restore::hold(&h, key.finish())) else {
        tell(json!({ "end": "failed", "stage": Stage::Untouched, "text": "Another Samsung phone is being flashed.", "next": NOT_CHANGED }));
        return;
    };
    restore::stay_awake();
    let Ok(run) = runtime() else { return };
    let mut stage = Stage::Untouched;
    match run.block_on(install(&job, &mut stage)) {
        Ok(()) => tell(json!({ "end": "done", "stage": stage, "text": format!("{} is installed.", job.version) })),
        Err(why) => {
            let next = match stage {
                Stage::Untouched => NOT_CHANGED,
                Stage::Recovery => "Nothing on the phone was changed. If it shows a blue or black Downloading screen, hold Volume down and the Side button for 10 seconds to start it normally.",
                Stage::Installing => HALFWAY,
            };
            tell(json!({ "end": "failed", "stage": stage, "text": why, "next": next }));
        }
    }
}

/// Looks through the names in a tar for a .pit file. The flasher would write it on its
/// own, and a new partition table can cost the data. Only the CSC that erases has one.
fn has_partition_table(mut tar: impl std::io::Read + std::io::Seek) -> std::io::Result<bool> {
    let mut head = [0u8; 512];
    loop {
        match tar.read_exact(&mut head) {
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(false),
            other => other?,
        }
        if head[0] == 0 {
            return Ok(false);
        }
        let name = head[..100].split(|b| *b == 0).next().unwrap_or(&[]).to_ascii_lowercase();
        if name.ends_with(b".pit") {
            return Ok(true);
        }
        let size = &head[124..136];
        let size = if size[0] & 0x80 != 0 {
            size[4..].iter().fold(0u64, |n, b| n << 8 | u64::from(*b)) // over 8 GB
        } else {
            size.iter().filter(|b| (b'0'..=b'7').contains(b)).fold(0u64, |n, b| n << 3 | u64::from(b - b'0'))
        };
        let skip = i64::try_from(size.div_ceil(512) * 512).map_err(std::io::Error::other)?;
        tar.seek(std::io::SeekFrom::Current(skip))?;
    }
}

async fn install(job: &Job, stage: &mut Stage) -> Result<(), String> {
    let (mut packages, mut repartitions) = (Vec::new(), false);
    for path in parts(&job.dir, &job.model)? {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        repartitions |= has_partition_table(File::open(&path).map_err(|e| disk(&e))?).map_err(|e| disk(&e))?;
        let file = File::open(&path).map_err(|e| disk(&e))?;
        packages.push((name, AllowStdIo::new(BufReader::with_capacity(4 << 20, file))));
    }
    let ready = FlashRequest::new()
        .packages(packages)
        .reboot_mode(RebootMode::Normal)
        .prepare()
        .await
        .map_err(|e| format!("The firmware cannot be used. ({e})"))?;
    if ready.flashes_userdata() || ready.erases_userdata() || repartitions {
        return Err("This firmware would erase the phone, so it was not used.".into());
    }
    if !job.again {
        *stage = Stage::Recovery;
        tell(json!({ "stage": *stage, "text": "Restarting the phone in download mode" }));
        let (ok, out) = adb::run_adb(&["reboot", "download"], &job.id);
        if !ok {
            return Err(format!("The phone did not restart. ({out})"));
        }
    }
    *stage = Stage::Recovery;
    let session = connect().await?;
    // From here on it has to be finished
    let note = folder()?.join(UNFINISHED);
    std::fs::write(&note, serde_json::to_vec(job).map_err(|e| e.to_string())?).map_err(|e| disk(&e))?;
    *stage = Stage::Installing;
    samloader_odin::set_progress(Meter::default());
    ready.execute(session).await.map_err(|e| format!("The phone or the cable stopped the flash. ({e})"))?;
    let _ = std::fs::remove_file(&note);
    Ok(())
}

/// Some phones refuse the first greeting and take the next one. Nothing is asked
/// before it: an S21 FE that gets a question it does not know refuses for a while.
async fn connect() -> Result<OdinSession, String> {
    tell(json!({ "stage": Stage::Recovery, "text": "Waiting for the phone in download mode" }));
    let until = Instant::now() + Duration::from_secs(90);
    let mut why = "The phone did not show up in download mode. Samsung's USB driver may be missing on this PC.".to_string();
    let mut greeted = 0;
    while Instant::now() < until && greeted < 6 {
        only_one()?;
        if let Ok(phone) = OdinConnection::connect(UsbBackendOption::Vcom, false).await {
            greeted += 1;
            match phone.begin_session().await {
                Ok(s) => return Ok(s),
                Err(e) => why = format!("The phone does not answer in download mode. ({})", e.to_string().replace('\n', " ")),
            }
        }
        tokio::time::sleep(Duration::from_millis(800)).await;
    }
    Err(why)
}

/// Turns what the flasher reports into one percentage for all files
#[derive(Default)]
struct Meter {
    total: AtomicU64,
    /// Unpacked size of the finished files, then this file: unpacked, to send, sent
    at: Mutex<[u64; 4]>,
    shown: Mutex<Option<Instant>>,
}

impl Meter {
    fn percent(&self) -> u64 {
        let [before, size, send, sent] = *self.at.lock().unwrap_or_else(|e| e.into_inner());
        let now = before as f64 + size as f64 * (sent.min(send) as f64 / send.max(1) as f64);
        (now * 100.0 / self.total.load(Ordering::Relaxed).max(1) as f64).min(100.0) as u64
    }
}

impl FlashProgress for Meter {
    fn inc(&self, bytes: u64) {
        self.at.lock().unwrap_or_else(|e| e.into_inner())[3] += bytes;
        let mut shown = self.shown.lock().unwrap_or_else(|e| e.into_inner());
        if shown.is_none_or(|t| t.elapsed() >= Duration::from_millis(500)) {
            *shown = Some(Instant::now());
            tell(json!({ "stage": Stage::Installing, "text": "Installing. Do not unplug the phone.", "percent": self.percent() }));
        }
    }

    fn on_event(&self, event: FlashEvent<'_>) {
        match event {
            FlashEvent::FlashStart { total_bytes, .. } => self.total.store(total_bytes, Ordering::Relaxed),
            FlashEvent::PartitionStart { uncompressed_size, transfer_size, .. } => {
                let mut at = self.at.lock().unwrap_or_else(|e| e.into_inner());
                *at = [at[0] + at[1], uncompressed_size, transfer_size, 0];
            }
            FlashEvent::Reboot { .. } => tell(json!({ "stage": Stage::Installing, "text": "Restarting the phone" })),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partition_table_is_found() {
        let tar = |names: &[&str]| {
            let mut all = Vec::new();
            for n in names {
                let mut head = [0u8; 512];
                head[..n.len()].copy_from_slice(n.as_bytes());
                head[124..135].copy_from_slice(b"00000001001"); // 513, so two blocks
                all.extend(head);
                all.extend([1u8; 1024]);
            }
            all.extend([0u8; 1024]);
            std::io::Cursor::new(all)
        };
        assert!(!has_partition_table(tar(&["cache.img.lz4", "prism.img.lz4"])).unwrap());
        assert!(has_partition_table(tar(&["cache.img.lz4", "R9Q_CAN.PIT", "x"])).unwrap());
        assert!(!has_partition_table(tar(&[])).unwrap());
    }

    #[test]
    fn versions_never_go_back() {
        let have = "G990WVLSQIZK2";
        assert!(not_older(have, have));
        assert!(not_older("G990WVLSQIZL1", have));
        assert!(not_older("G990WVLSRJAA1", have), "new Android, new year");
        assert!(!not_older("G990WVLSQIZK1", have));
        assert!(!not_older("G990WVLSPIZL1", have), "older bootloader");
        assert!(!not_older("G990WVLSRHZL1", have), "older Android");
        assert!(!not_older("", have));
        assert!(!not_older(have, "unknown"));
    }

    #[test]
    fn reads_only_samsung_phones_and_knows_what_is_missing() {
        let start = "ro.product.manufacturer=samsung\nro.product.model=SM-G990W\nro.csc.sales_code=BMC\nro.build.PDA=G990WVLSQIZK2\nro.build.version.release=16\nril.product_code=\n";
        let p = phone_from("X1", &format!("{start}  level: 88\ndevice_name=Galaxy S21 FE 5G\n")).unwrap();
        assert_eq!((p.model.as_str(), p.region.as_str(), p.battery), ("SM-G990W", "BMC", Some(88)));
        assert_eq!(p.name, "Galaxy S21 FE 5G");
        assert_eq!(p.problem(), None);
        assert!(Phone { battery: Some(12), ..p.clone() }.problem().is_some());
        assert!(Phone { battery: None, ..p.clone() }.problem().is_some());
        assert!(Phone { region: String::new(), ..p.clone() }.problem().is_some());
        assert!(Phone { model: "SM-G990W/../x".into(), ..p }.problem().is_some());
        // A message from the phone in between, or no battery level, never ends up as the name
        let p = phone_from("X1", &format!("{start}  level: 88\nFailed to write while dumping service battery: Broken pipe\r\ndevice_name=Bench = 3\r\n")).unwrap();
        assert_eq!((p.name.as_str(), p.battery), ("Bench = 3", Some(88)));
        let p = phone_from("X1", &format!("{start}device_name=null\n")).unwrap();
        assert_eq!((p.name.as_str(), p.battery), ("SM-G990W", None));
        assert!(phone_from("X2", "ro.product.manufacturer=Google\nro.product.model=Pixel 7\n").is_none());
        assert!(phone_from("X3", "").is_none());
    }

    #[test]
    fn never_takes_the_file_that_erases() {
        assert_eq!(part_of("HOME_CSC_OYV_G990WOYVQIZK2_low_ship.tar.md5"), Some(3));
        assert_eq!(part_of("AP_G990WVLSQIZK2_low_ship.tar.md5"), Some(1));
        for bad in ["CSC_OYV_G990WOYVQIZK2_low_ship.tar.md5", "USERDATA_G990W.tar.md5", "AP_G990W.zip", "../AP_G990W.tar.md5", "AP_x\\y.tar.md5"] {
            assert_eq!(part_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn needs_all_four_files_of_the_right_model() {
        let dir = std::env::temp_dir().join(format!("sbr-samsung-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["BL_G990WVLSQ", "AP_G990WVLSQ", "CP_G990WVLSQ", "CSC_OYV_G990WOYVQ"] {
            std::fs::write(dir.join(format!("{n}.tar.md5")), "x").unwrap();
        }
        assert!(parts(&dir, "SM-G990W").is_err(), "HOME_CSC is missing");
        std::fs::write(dir.join("HOME_CSC_OYV_G990WOYVQ.tar.md5"), "x").unwrap();
        let four = parts(&dir, "SM-G990W").unwrap();
        assert_eq!(four.len(), 4);
        assert!(four[3].ends_with("HOME_CSC_OYV_G990WOYVQ.tar.md5"));
        assert!(parts(&dir, "SM-S901W").is_err(), "another model");
        assert!(check_file(&four[0]).is_err(), "no checksum in it");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn progress_counts_all_files_together() {
        let m = Meter::default();
        m.on_event(FlashEvent::FlashStart { total_bytes: 1000, partitions: 2 });
        m.on_event(FlashEvent::PartitionStart { name: "BOOT", uncompressed_size: 200, transfer_size: 50 });
        m.inc(25);
        assert_eq!(m.percent(), 10);
        m.on_event(FlashEvent::PartitionStart { name: "SUPER", uncompressed_size: 800, transfer_size: 400 });
        assert_eq!(m.percent(), 20);
        m.inc(400);
        assert_eq!(m.percent(), 100);
    }
}
