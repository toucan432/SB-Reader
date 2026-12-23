mod adb;
mod apple;
mod backup;
mod firmware;
mod models;
mod parser;
mod pdf;
mod recovery_usb;
mod report;
mod restore;
mod samsung;
mod settings;
mod updater;

use crate::adb::{
    adb_list_mdns_services, adb_problem, adb_wireless_connect, adb_wireless_disconnect_all, adb_wireless_pair,
    detect_adb_devices, ensure_adb_server, find_adb_executable, forget_absent_phones,
    poll_live_telemetry, run_adb, scan_device_fast_adb, AdbDevice, AdbSocketClient,
};
use crate::models::{
    extract_owner_from_phone_name, format_row, grade_battery_health, infer_user_label,
    sanitize_filename,
};
use crate::parser::{
    append_csv_master_log, format_diagnostic_report, normalize_current_ma,
    parse_dumpstate_archive_or_file, CsvSaved, Telemetry, TRADE_IN_MODE,
};
use crate::report::{build_customer_report, clean_line, pdf_file_name, SavedScan};
use crate::settings::{
    get_default_scans_dir, load_settings, save_settings, write_whole, Settings, APP_VERSION,
};
use chrono::Local;
use qrcode::render::svg;
use qrcode::QrCode;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

#[derive(Clone)]
struct CachedScan {
    phone_name: String,
    parsed: Telemetry,
    report: String,
    full_log: String,
    scan: Arc<SavedScan>,
}

struct InnerState {
    settings: Settings,
    /// Shown once at startup if the settings file was damaged
    settings_notice: Option<String>,
    last_user_dir: Option<PathBuf>,
    last_report_text: String,
    last_parsed: Option<(String, Telemetry)>,
    /// Scans behind what Overview and Log show now, and the session list in Log
    overview_scan: Option<Arc<SavedScan>>,
    log_scan: Option<Arc<SavedScan>>,
    history_scans: HashMap<String, Arc<SavedScan>>,
    detected_devices: HashMap<String, AdbDevice>,
    device_order: Vec<String>,
    selected_device: String,
    last_auto_scanned_serial: Option<String>,
    detecting: bool,
    scanning: bool,
    tracker_started: bool,
    live_prev_cpu: Option<(u64, u64)>,
    live_cc_anchor: Option<(Instant, i64)>,
    live_ua_serials: HashSet<String>,
    device_cache: HashMap<String, CachedScan>,
    last_raw_devices: Option<String>,
    /// `apple::list_version` of the iPhone list shown now; None = look again
    apple_version: Option<u64>,
    prev_usb_serials: HashSet<String>,
    user_pinned_wifi: bool,
    latest_update: Option<updater::UpdateInfo>,
    /// Phone (or log file) that Overview and the Label box belong to now
    shown: Option<String>,
    /// What the Label box says, and what it said for each phone this session
    label_box: String,
    labels: HashMap<String, String>,
    /// Why the shown phone has no result, when its scan failed or was cancelled
    scan_error: Option<String>,
    /// Counts scans, so one that was cancelled is ignored when it returns
    scan_seq: u64,
}

/// `InnerState::shown` while Overview shows a bug report file instead of a phone
const LOG_FILE: &str = "log file";

fn phone_key(serial: &str, hw_serial: &str) -> String {
    let id = if hw_serial.is_empty() { serial } else { hw_serial };
    id.to_lowercase()
}

impl InnerState {
    fn new(settings: Settings) -> Self {
        Self {
            settings,
            settings_notice: None,
            last_user_dir: None,
            last_report_text: String::new(),
            last_parsed: None,
            overview_scan: None,
            log_scan: None,
            history_scans: HashMap::new(),
            detected_devices: HashMap::new(),
            device_order: Vec::new(),
            selected_device: String::new(),
            last_auto_scanned_serial: None,
            detecting: false,
            scanning: false,
            tracker_started: false,
            live_prev_cpu: None,
            live_cc_anchor: None,
            live_ua_serials: HashSet::new(),
            device_cache: HashMap::new(),
            last_raw_devices: None,
            apple_version: None,
            prev_usb_serials: HashSet::new(),
            user_pinned_wifi: false,
            latest_update: None,
            shown: None,
            label_box: String::new(),
            labels: HashMap::new(),
            scan_error: None,
            scan_seq: 0,
        }
    }

    /// Makes both watchers refresh the device list as soon as nothing is being read
    fn look_again(&mut self) {
        self.last_raw_devices = None;
        self.apple_version = None;
    }

    fn is_showing(&self, dev: &AdbDevice) -> bool {
        // An unapproved phone only has its USB serial, so check both
        self.shown.as_deref().is_some_and(|s| {
            s == phone_key(&dev.serial, &dev.hw_serial) || s == dev.serial.to_lowercase()
        })
    }

    /// Hands Overview and the Label box over to another phone or file, so one
    /// customer's result or label is never left standing for the next.
    /// Returns true when it changed hands.
    fn show(&mut self, key: &str) -> bool {
        match self.shown.replace(key.to_string()) {
            Some(prev) if prev == key => false,
            // Nothing was shown yet: a label typed beforehand is for this phone
            None => {
                self.labels.insert(key.to_string(), self.label_box.clone());
                false
            }
            Some(_) => {
                self.label_box = self.labels.get(key).cloned().unwrap_or_default();
                self.overview_scan = None;
                self.last_parsed = None;
                self.scan_error = None;
                true
            }
        }
    }

    fn show_phone(&mut self, dev: &AdbDevice) -> bool {
        let key = phone_key(&dev.serial, &dev.hw_serial);
        if self.is_showing(dev) && self.shown.as_deref() != Some(key.as_str()) {
            // Same phone, now approved and reporting its own serial
            self.labels.insert(key.clone(), self.label_box.clone());
            self.shown = Some(key);
            return false;
        }
        self.show(&key)
    }

    /// Label for a scan of this phone, also when another phone is on screen
    fn label_for(&self, key: &str) -> String {
        match self.shown.as_deref() {
            Some(s) if s != key => self.labels.get(key).cloned().unwrap_or_default(),
            _ => self.label_box.clone(),
        }
    }
}

pub struct AppState {
    inner: Arc<Mutex<InnerState>>,
    adb_stop: Arc<AtomicBool>,
    qr_stop: Arc<Mutex<Arc<AtomicBool>>>,
    qr_seq: AtomicU64,
}

impl AppState {
    pub fn new() -> Self {
        let (settings, notice) = load_settings();
        let mut inner = InnerState::new(settings);
        inner.settings_notice = notice;
        Self {
            inner: Arc::new(Mutex::new(inner)),
            adb_stop: Arc::new(AtomicBool::new(false)),
            qr_stop: Arc::new(Mutex::new(Arc::new(AtomicBool::new(false)))),
            qr_seq: AtomicU64::new(1),
        }
    }

    fn next_six_digits(&self) -> u32 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(123456);
        let seq = self.qr_seq.fetch_add(1, Ordering::Relaxed);
        let mut x = nanos ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        100_000 + (x % 900_000) as u32
    }
}

fn emit_ui(app: &AppHandle, fn_name: &str, args: Vec<Value>) {
    let _ = app.emit("sb-event", json!([fn_name, args]));
}

/// Saves the settings, and says so if that did not work
fn store_settings(app: &AppHandle, s: &Settings) {
    if let Err(e) = save_settings(s) {
        emit_ui(
            app,
            "setStatus",
            vec![json!(format!("Error: this setting works now but could not be saved for next time ({}).", e))],
        );
    }
}

/// Message above the Overview results. `stale` = the phone they came from is
/// not connected (or not approved) any more.
fn emit_note(app: &AppHandle, text: &str, stale: bool) {
    emit_ui(app, "overviewNote", vec![json!(text), json!(stale)]);
}

fn conn_text(dev: &AdbDevice) -> (String, &'static str) {
    if dev.authorized {
        (format!("{} Connected", dev.name), "ok")
    } else {
        let short = if is_iphone(dev) { apple::hint(&dev.serial).0 } else { "Unlock the phone and tap Allow" };
        (short.to_string(), "warn")
    }
}

fn is_iphone(dev: &AdbDevice) -> bool {
    dev.brand == apple::BRAND
}

/// What the user has to do before this phone can be read
fn ask_text(dev: &AdbDevice) -> &'static str {
    if is_iphone(dev) {
        apple::hint(&dev.serial).1
    } else {
        ASK_ALLOW
    }
}

fn waiting_title(dev: &AdbDevice) -> String {
    if is_iphone(dev) {
        format!("{} is not ready", dev.name)
    } else {
        "Phone waiting for approval".to_string()
    }
}

const ASK_ALLOW: &str = "Unlock the phone and tap Allow on the USB debugging prompt.";

fn earlier_result(why: &str, scan: &SavedScan) -> String {
    format!("{} These results are from its scan on {}.", why, scan.scanned_at.format("%-d %b at %H:%M"))
}

/// Report file for one phone. The serial keeps two phones of the same model
/// and label apart; a log file gets its own name each time.
fn txt_file_name(label: &str, model: &str, parsed: &Telemetry, is_file: bool) -> String {
    let serial: Vec<char> = parsed
        .meid_or_serial
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let id = if is_file || serial.is_empty() {
        Local::now().format("%Y%m%d_%H%M%S").to_string()
    } else {
        // Never the whole serial, however short it is
        serial[serial.len() - (serial.len() / 2).clamp(1, 6)..].iter().collect()
    };
    format!("SB_Reader_{}_{}_{}.txt", sanitize_filename(label), model_slug(model), id)
}

/// File names cannot show "+", which would file an S25+ as an S25
fn model_slug(model: &str) -> String {
    sanitize_filename(&model.replace('+', " Plus"))
}

/// Up to 5.7.1 the name had no serial and no "Plus". Takes over this phone's
/// old file, so the Master Log does not list the phone twice. Another phone's
/// old file is left alone.
fn adopt_old_report(root: &Path, label: &str, phone_name: &str, model: &str, serial: &str, new: &Path) {
    let label = sanitize_filename(label);
    let dir = root.join(format!("User_{}_{}", label, sanitize_filename(phone_name)));
    let old = dir.join(format!("SB_Reader_{}_{}.txt", label, sanitize_filename(model)));
    let row = format_row("Serial", serial);
    if !new.exists() && fs::read_to_string(&old).is_ok_and(|txt| txt.lines().any(|l| l == row)) {
        let _ = fs::rename(&old, new);
        let _ = fs::remove_dir(&dir); // only goes if nothing is left in it
    }
}

fn apply_window_theme(app: &AppHandle, color_mode: &str) {
    if let Some(win) = app.get_webview_window("main") {
        let theme = if color_mode == "light" {
            tauri::Theme::Light
        } else {
            tauri::Theme::Dark
        };
        let _ = win.set_theme(Some(theme));
    }
}

fn find_sop_pdf(app: &AppHandle, projects_dir: &str) -> Option<PathBuf> {
    let mut cands = Vec::new();
    if let Ok(res_dir) = app.path().resource_dir() {
        cands.push(res_dir.join("SB_Reader_Operating_Procedure.pdf"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("SB_Reader_Operating_Procedure.pdf"));
        }
    }
    if let Some(desk) = dirs::desktop_dir() {
        cands.push(desk.join("SB_Reader_Operating_Procedure.pdf"));
    }
    cands.push(PathBuf::from(projects_dir).join("SB_Reader_Operating_Procedure.pdf"));
    cands.into_iter().find(|p| p.is_file())
}

/// One text file with every saved report. Reports are read again only when
/// they changed, so a scan stays quick after years of use.
fn write_master_txt(projects_dir: &Path) -> std::io::Result<()> {
    type Known = HashMap<PathBuf, (SystemTime, u64, String)>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let mut guard = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let known = guard.take().unwrap_or_default();

    let named = |dir: &Path, fits: fn(&str) -> bool| -> std::io::Result<Vec<fs::DirEntry>> {
        let mut list: Vec<_> = fs::read_dir(dir)?
            .flatten()
            .filter(|e| e.file_name().to_str().is_some_and(fits))
            .collect();
        list.sort_by_key(|e| e.file_name());
        Ok(list)
    };
    let mut now = Known::new();
    let mut all = String::new();
    for dir in named(projects_dir, |n| n.starts_with("User_"))? {
        let files = named(&dir.path(), |n| n.starts_with("SB_Reader_") && n.ends_with(".txt"));
        for file in files.unwrap_or_default() {
            let path = file.path();
            // Not from the folder listing: that can lag behind a file just written
            let Ok(meta) = fs::metadata(&path) else { continue };
            let stamp = (meta.modified().unwrap_or(UNIX_EPOCH), meta.len());
            let text = match known.get(&path) {
                Some((time, len, text)) if (*time, *len) == stamp => text.clone(),
                _ => match fs::read_to_string(&path) {
                    Ok(t) => t.trim().to_string(),
                    Err(_) => continue,
                },
            };
            if !text.is_empty() {
                if !all.is_empty() {
                    all.push_str("\n\n");
                }
                all.push_str(&text);
            }
            now.insert(path, (stamp.0, stamp.1, text));
        }
    }
    *guard = Some(now);
    if all.is_empty() {
        return Ok(());
    }
    all.push('\n');
    write_whole(&projects_dir.join("SB_Reader_Master_Log.txt"), &all)
}

fn settings_payload(s: &Settings, fast: bool) -> Value {
    let adb_path = if fast {
        "Checking...".to_string()
    } else {
        find_adb_executable()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "Not found (install Android Platform-Tools)".to_string())
    };
    json!({
        "auto_scan": s.auto_scan,
        "auto_switch_overview": s.auto_switch_overview,
        "temp_unit": s.temp_unit,
        "color_mode": s.color_mode,
        "accent_theme": s.accent_theme,
        "background": s.background,
        "projects_dir": s.projects_dir,
        "update_repo": s.update_repo,
        "auto_check_updates": s.auto_check_updates,
        "font_scale": s.font_scale,
        "font_family": s.font_family,
        "shop_name": s.shop_name,
        "app_version": APP_VERSION,
        "adb_path": adb_path,
    })
}

fn fmt_temp(temp_c: Option<f64>, unit: &str) -> String {
    match temp_c {
        None => "-".to_string(),
        Some(c) if unit == "F" => format!("{:.1} °F", c * 9.0 / 5.0 + 32.0),
        Some(c) => format!("{:.1} °C", c),
    }
}

fn build_overview_payload(phone_name: &str, t: &Telemetry, temp_unit: &str) -> Value {
    let model = t.marketing_name.as_deref().unwrap_or(phone_name);
    let hw = t
        .model_number
        .as_deref()
        .or(t.device_codename.as_deref())
        .unwrap_or("-");
    let fw = t.firmware_version.as_deref().unwrap_or("-");
    let patch = t.security_patch.as_deref().unwrap_or("-");
    let ram = t.ram_total_gb.as_deref().unwrap_or("-");
    let first_use = t.battery_first_use.as_deref().unwrap_or("N/A");
    let b_stat = t.battery_status.as_deref().unwrap_or("-");
    let pwr_src = t.power_source.as_deref().unwrap_or("Battery");

    let (grade, _) = grade_battery_health(t.battery_asoc);
    let (h_col, g_cls, r_txt, r_cls, h_big, soh_txt, chip_soh) = match t.battery_asoc {
        Some(v) if v >= 85 => (
            "var(--green)",
            "ok",
            "Passed",
            "ok",
            format!("{}%", v),
            format!("{}% ({})", v, grade),
            format!("{}%", v),
        ),
        Some(v) if v >= 80 => (
            "var(--amber)",
            "warn",
            "Fair",
            "warn",
            format!("{}%", v),
            format!("{}% ({})", v, grade),
            format!("{}%", v),
        ),
        Some(v) => (
            "var(--red)",
            "bad",
            "Replace",
            "bad",
            format!("{}%", v),
            format!("{}% ({})", v, grade),
            format!("{}%", v),
        ),
        None => (
            "#7f8796",
            "",
            "Unverified",
            "",
            "N/A".to_string(),
            "N/A".to_string(),
            "-".to_string(),
        ),
    };

    let (cap_tbl, bar_cap) = match (
        t.battery_capacity_mah,
        t.battery_design_mah,
        t.battery_charge_counter_mah,
        t.battery_current_level,
    ) {
        (Some(full), Some(des), Some(cc), _) => (
            format!("{} / {} mAh", full, des),
            format!("{} / {} mAh", cc, des),
        ),
        (Some(full), Some(des), None, _) => (
            format!("{} / {} mAh", full, des),
            format!("{} / {} mAh", full, des),
        ),
        (_, _, Some(cc), Some(lvl)) if lvl >= 5 => {
            let est_full = (cc as f64 / (lvl as f64 / 100.0)).round() as i64;
            (
                format!("{} mAh at {}% charge", cc, lvl),
                format!("{} / {} mAh", cc, est_full),
            )
        }
        (_, _, Some(cc), _) => (format!("{} mAh", cc), format!("{} mAh", cc)),
        (Some(full), _, _, _) => (format!("{} mAh", full), format!("{} mAh", full)),
        _ => ("N/A".to_string(), String::new()),
    };

    let (b_pct, b_cls, bat_title) = if let Some(lvl) = t.battery_current_level {
        let cls = if lvl >= 25 {
            "bat-ok"
        } else if lvl >= 15 {
            "bat-warn"
        } else {
            "bat-bad"
        };
        let mut parts = Vec::new();
        if !bar_cap.is_empty() {
            parts.push(bar_cap);
        }
        if let (Some(vv), Some(ma)) = (t.battery_voltage_v, t.battery_current_ma) {
            let pw = ((vv * ma as f64 / 1000.0) * 10.0).round() / 10.0 + 0.0; // + 0.0 turns -0.0 into 0.0
            let sign = if pw > 0.0 { "+" } else { "" };
            parts.push(format!("{}{:.1} W", sign, pw));
        }
        let title = if parts.is_empty() {
            "Battery Level".to_string()
        } else {
            format!("Battery Level: {}", parts.join(" | "))
        };
        (lvl.clamp(0, 100), cls, title)
    } else {
        (
            0, // unknown: an empty bar, not the health figure
            "bat-ok",
            "Battery Level: N/A".to_string(),
        )
    };

    let tier = t.storage_summary.as_deref().unwrap_or("N/A");
    let st_pct = t.storage_used_pct.unwrap_or(0).clamp(0, 100);
    let (st_title, st_sub) = match (t.storage_used_gb, t.storage_free_gb) {
        (Some(u), Some(f)) => (
            format!("Storage: {} | {} GB used / {} GB free ({}%)", tier, u, f, st_pct),
            format!("{} GB free", f),
        ),
        _ => (format!("Storage: {}", tier), String::new()),
    };

    let volt_txt = match (t.battery_voltage_v, t.battery_current_ma) {
        (Some(v), Some(ma)) => format!("{:.3} V / {:+} mA", v, ma),
        (Some(v), None) => format!("{:.3} V", v),
        _ => "-".to_string(),
    };

    let t_str = fmt_temp(t.battery_temp_c, temp_unit);
    let temp_txt = match (t.battery_temp_c, t.battery_tech.as_deref()) {
        (None, _) if t.device_brand == apple::BRAND => "Not shared by this iPhone".to_string(),
        (Some(_), Some(tech)) if !tech.is_empty() => format!("{} / {}", t_str, tech),
        _ => t_str.clone(),
    };

    let iphone = t.device_brand == apple::BRAND;
    let os_txt = match (t.android_version.as_deref(), t.oneui_version.as_deref()) {
        (Some(v), _) if iphone => format!("iOS {}", v),
        (Some(a), Some(o)) => format!("Android {} ({})", a, o),
        (Some(a), None) => format!("Android {}", a),
        _ => "-".to_string(),
    };

    let device_title = if hw != "-" && hw != model {
        format!("{}  |  {}", model, hw)
    } else {
        model.to_string()
    };
    let kv_model = if hw != "-" && hw != model {
        format!("{} ({})", model, hw)
    } else {
        model.to_string()
    };
    let kv_status = if b_stat != "-" && pwr_src != "Battery" {
        format!("{} ({})", b_stat, pwr_src)
    } else {
        b_stat.to_string()
    };

    let mut all = json!({
        // A bug report file must not be mixed with the connected phone's live readings
        "from_file": t.scan_mode == "Local Archive",
        // At its setup screens a phone gives health and cycles, nothing live
        "no_live": t.scan_mode == TRADE_IN_MODE,
        "health_big": h_big,
        "health_color": h_col,
        "grade_text": "Battery Health",
        "grade_cls": g_cls,
        "device_title": device_title,
        "chip_soh": chip_soh,
        "chip_temp": t_str,
        "tech": t.battery_tech.as_deref().unwrap_or(""),
        "chip_volt": t.battery_voltage_v.map(|v| format!("{:.3} V", v)).unwrap_or_else(|| "-".to_string()),
        "chip_status": b_stat,
        "bat_bar_title": bat_title,
        "bat_bar_sub": t.battery_asoc.map(|_| format!("SOH: {}", soh_txt)).unwrap_or_default(),
        "bat_bar_cls": b_cls,
        "bat_pct": b_pct,
        "stat_cycles": t.battery_cycles.map(|c| format!("{}", c)).unwrap_or_else(|| "N/A".to_string()),
        "stat_charge": t.battery_current_level.map(|l| format!("{}%", l)).unwrap_or_else(|| "N/A".to_string()),
        "stat_first_use": first_use,
        "stat_firmware": fw,
        "st_bar_title": st_title,
        "st_bar_sub": st_sub,
        "st_pct": st_pct,
        "kv_soh": soh_txt,
        "kv_cycles": t.battery_cycles.map(|c| format!("{}", c)).unwrap_or_else(|| "N/A".to_string()),
        "kv_cap": cap_tbl,
        "kv_volt": volt_txt,
        "kv_temp": temp_txt,
        "kv_status": kv_status,
        "kv_model": kv_model,
        "kv_os": os_txt,
        // iPhones do not share these over USB; a bare dash would look like a failed read
        "os_label": if iphone { "iOS" } else { "Android OS" },
        "kv_patch": if iphone { "Not shared by iPhones" } else { patch },
        "kv_ram": if iphone { "Not shared by iPhones" } else { ram },
        "kv_screen": t.screen_model.as_deref().unwrap_or(hw),
        "kv_result": r_txt,
        "result_cls": r_cls,
    });
    // For the picture and the chips beside it
    all["device_name"] = json!(model);
    all["color"] = json!(t.color);
    all["find_my"] = json!(t.find_my);
    all["last_backup"] = json!(t.last_backup);
    all["tail"] = json!(t.meid_or_serial.as_deref().map(models::serial_tail));
    all
}

/// `adb_serial` is empty for a bug report file. `key` is the phone's `phone_key`.
fn save_and_push_scan(
    app: &AppHandle,
    inner_arc: &Arc<Mutex<InnerState>>,
    seq: u64,
    phone_name: &str,
    adb_serial: &str,
    key: &str,
    parsed: Telemetry,
) {
    let is_file = adb_serial.is_empty();
    let (projects_dir, temp_unit, n_devs, user_label) = {
        let st = inner_arc.lock().unwrap();
        if st.scan_seq != seq {
            return; // cancelled
        }
        let user_label = if !is_file {
            infer_user_label(phone_name, &st.label_for(key))
        } else if st.shown.is_none() {
            infer_user_label("", &st.label_box)
        } else {
            infer_user_label("", "") // the box belongs to the phone on screen
        };
        (
            PathBuf::from(&st.settings.projects_dir),
            st.settings.temp_unit.clone(),
            st.detected_devices.len().max(1),
            user_label,
        )
    };
    let user_label = user_label.as_str();

    let user_dir = projects_dir.join(format!(
        "User_{}_{}",
        sanitize_filename(user_label),
        model_slug(models::without_number(phone_name))
    ));
    let _ = fs::create_dir_all(&user_dir);

    let scanned_at = Local::now();
    let report = format_diagnostic_report(user_label, phone_name, &parsed);
    let model = parsed
        .marketing_name
        .as_deref()
        .or(parsed.model_number.as_deref())
        .unwrap_or("Device");
    let report_file = user_dir.join(txt_file_name(user_label, model, &parsed, is_file));
    if let (false, Some(serial)) = (is_file, parsed.meid_or_serial.as_deref()) {
        adopt_old_report(&projects_dir, user_label, phone_name, model, serial, &report_file);
    }
    let saved = fs::write(&report_file, &report);
    let status = match &saved {
        Ok(()) => format!("Scan saved | Devices: {} | SB-Reader {}", n_devs, APP_VERSION),
        Err(e) => format!(
            "Error: the scan was read but could not be saved to {} ({}). Check the output folder in Settings.",
            user_dir.to_string_lossy(),
            e
        ),
    };

    let full_log = match &saved {
        Ok(()) => format!("{}\n\n[Saved] {}", report, report_file.to_string_lossy()),
        Err(e) => format!("{}\n\n[Not saved] {}: {}", report, report_file.to_string_lossy(), e),
    };
    let disp_name = parsed
        .marketing_name
        .clone()
        .unwrap_or_else(|| phone_name.to_string());
    let dev_key = parsed
        .meid_or_serial
        .as_deref()
        .or(parsed.model_number.as_deref())
        .unwrap_or(&disp_name)
        .trim()
        .to_lowercase();

    let hist_entry = json!({
        "key": dev_key,
        "model": disp_name,
        "health": parsed.battery_asoc.map(|v| format!("{}%", v)).unwrap_or_else(|| "N/A".to_string()),
        "health_cls": grade_battery_health(parsed.battery_asoc).1,
        "time": Local::now().format("%H:%M:%S").to_string(),
        "text": full_log,
        "plain": report,
    });

    let on_screen = {
        let mut st = inner_arc.lock().unwrap();
        st.scanning = false;
        // The user may have moved on to another phone while this one was read
        let on_screen = is_file
            || st.selected_device.is_empty()
            || st
                .detected_devices
                .get(&st.selected_device)
                .is_some_and(|d| d.serial == adb_serial);
        let scan = Arc::new(SavedScan {
            label: user_label.to_string(),
            phone_name: phone_name.to_string(),
            parsed: parsed.clone(),
            scanned_at,
            dir: user_dir.clone(),
        });
        if on_screen {
            let first = st.shown.is_none();
            st.show(key);
            if is_file && !first {
                st.label_box.clear(); // another file, another customer
            }
            st.scan_error = None;
            st.last_parsed = Some((phone_name.to_string(), parsed.clone()));
            st.overview_scan = Some(Arc::clone(&scan));
        } else {
            // Lets the watchers pick up the phone selected meanwhile
            st.look_again();
        }
        st.log_scan = Some(Arc::clone(&scan));
        st.history_scans.insert(dev_key, Arc::clone(&scan));
        st.last_user_dir = Some(user_dir);
        st.last_report_text = report.clone();
        if !is_file {
            let entry = CachedScan {
                phone_name: phone_name.to_string(),
                parsed: parsed.clone(),
                report,
                full_log: full_log.clone(),
                scan,
            };
            // Not by its address: over Wi-Fi another phone can get the same one
            st.device_cache.insert(key.to_string(), entry);
        }
        on_screen.then(|| st.label_box.clone())
    };

    emit_ui(app, "setBusy", vec![json!(false)]);
    if let Some(label) = on_screen {
        emit_ui(app, "setLabel", vec![json!(label)]);
        emit_note(app, "", false);
        emit_ui(
            app,
            "updateOverview",
            vec![build_overview_payload(phone_name, &parsed, &temp_unit)],
        );
    }
    emit_ui(app, "setLog", vec![json!(full_log), hist_entry]);
    emit_ui(app, "setStatus", vec![json!(status)]);

    // Background Master TXT + CSV update, one scan at a time
    let label_owned = user_label.to_string();
    let app_bg = app.clone();
    std::thread::spawn(move || {
        static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let _ = write_master_txt(&projects_dir);
        let added = append_csv_master_log(
            &projects_dir.join("SB_Reader_Master_Log.csv"),
            &label_owned,
            &parsed,
        );
        let msg = match added {
            Ok(CsvSaved::Added) => return,
            Ok(CsvSaved::Waiting) => "Scan saved. The Master Log CSV is open in another program, so this row goes in with the next scan after you close it.",
            Err(_) if saved.is_err() => return, // already told
            Err(_) => "Error: this scan is not in the Master Log CSV. Check the output folder in Settings.",
        };
        emit_ui(&app_bg, "setStatus", vec![json!(msg)]);
    });
}

fn spawn_scan(app: AppHandle, inner_arc: Arc<Mutex<InnerState>>, phone_choice: String) {
    let (target_dev, seq) = {
        let mut st = inner_arc.lock().unwrap();
        if st.scanning {
            return;
        }
        st.scanning = true;
        st.scan_seq += 1;
        st.scan_error = None;
        let pname = if !phone_choice.trim().is_empty() {
            phone_choice.trim().to_string()
        } else {
            st.selected_device.clone()
        };
        (st.detected_devices.get(&pname).cloned(), st.scan_seq)
    };

    emit_ui(&app, "setBusy", vec![json!(true)]);
    emit_ui(&app, "setStatus", vec![json!("Scanning...")]);

    std::thread::spawn(move || {
        let sock = AdbSocketClient::new();
        let serial = target_dev
            .as_ref()
            .map(|d| d.serial.as_str())
            .unwrap_or("");
        let iphone = target_dev.as_ref().filter(|d| is_iphone(d));
        let result = match iphone {
            Some(d) if !d.authorized => Err(ask_text(d).to_string()),
            Some(d) => apple::scan(&d.serial).map(|t| (d.name.clone(), d.serial.clone(), t)),
            None => scan_device_fast_adb(&sock, serial, target_dev.as_ref()),
        };
        match result {
            Ok((actual_phone, dev_serial, parsed)) => {
                let key = match target_dev.as_ref() {
                    Some(d) => phone_key(&d.serial, &d.hw_serial),
                    None => phone_key(&dev_serial, parsed.meid_or_serial.as_deref().unwrap_or("")),
                };
                save_and_push_scan(&app, &inner_arc, seq, &actual_phone, &dev_serial, &key, parsed);
            }
            Err(msg) => {
                let note = {
                    let mut st = inner_arc.lock().unwrap();
                    if st.scan_seq != seq {
                        return; // cancelled
                    }
                    st.scanning = false;
                    // Refresh, or plugging the phone in again, retries the scan
                    st.last_auto_scanned_serial = None;
                    st.last_report_text.clear();
                    st.log_scan = None;
                    if target_dev.as_ref().is_some_and(|d| !st.is_showing(d)) {
                        None // another phone is on screen by now
                    } else if let Some(scan) = st.overview_scan.as_ref() {
                        Some(earlier_result(&format!("The last scan failed: {}", msg), scan))
                    } else {
                        let why = format!("Scan failed: {}", msg);
                        st.scan_error = Some(why.clone());
                        Some(why)
                    }
                };
                emit_ui(&app, "setBusy", vec![json!(false)]);
                if let Some(text) = note {
                    emit_note(&app, &text, false);
                }
                emit_ui(&app, "setStatus", vec![json!(format!("Error: {}", msg))]);
                let log = format!(
                    "SCAN FAILED\n{}\n{}",
                    format_row("Error", &msg),
                    format_row(
                        "Tip",
                        if iphone.is_some() {
                            "Unlock the iPhone and tap Trust if it asks"
                        } else if adb_problem(&sock).is_some() {
                            "This is about the PC, not the phone"
                        } else {
                            "Unlock phone and allow USB / Wireless Debugging"
                        }
                    )
                );
                emit_ui(&app, "setLog", vec![json!(log), Value::Null]);
            }
        }
    });
}

fn do_refresh_devices(
    app: AppHandle,
    inner_arc: Arc<Mutex<InnerState>>,
    silent: bool,
    raw_override: Option<String>,
) {
    {
        let mut st = inner_arc.lock().unwrap();
        if st.detecting || st.scanning {
            // This device change is being dropped. Forget the last-seen device
            // list so the fallback poller sees a difference and refreshes once
            // the scan finishes; otherwise a phone unplugged mid-scan stays
            // shown as "Connected".
            st.look_again();
            return;
        }
        st.detecting = true;
    }
    if !silent {
        emit_ui(&app, "setStatus", vec![json!("Checking for phones...")]);
    }

    std::thread::spawn(move || {
        let sock = AdbSocketClient::new();
        if let Some(raw) = raw_override.as_deref() {
            forget_absent_phones(raw);
        }
        let mut devs = detect_adb_devices(&sock, raw_override.as_deref());
        let (apple_version, iphones) = apple::devices();
        devs.extend(iphones);

        let (names, selected, cur_dev, should_autoscan, auto_switch, overview_ui) = {
            let mut st = inner_arc.lock().unwrap();
            st.detecting = false;
            st.apple_version = Some(apple_version);
            let prev_serial = st
                .detected_devices
                .get(&st.selected_device)
                .map(|d| d.serial.clone());
            st.detected_devices.clear();
            st.device_order.clear();
            for d in &devs {
                st.device_order.push(d.name.clone());
                st.detected_devices.insert(d.name.clone(), d.clone());
            }
            // Names like "Galaxy S25 #2" move up when another one is unplugged
            if let Some(same) = devs.iter().find(|d| Some(&d.serial) == prev_serial.as_ref()) {
                st.selected_device = same.name.clone();
            }
            let cur_usb_serials: HashSet<String> = devs
                .iter()
                .filter(|d| d.authorized && d.connection == "USB")
                .map(|d| d.serial.clone())
                .collect();
            let newly_plugged_usb = devs
                .iter()
                .find(|d| {
                    d.authorized
                        && d.connection == "USB"
                        && !st.prev_usb_serials.contains(&d.serial)
                })
                .map(|d| d.name.clone());
            let first_usb = devs
                .iter()
                .find(|d| d.authorized && d.connection == "USB")
                .map(|d| d.name.clone());
            st.prev_usb_serials = cur_usb_serials;

            if st.device_order.is_empty() {
                st.last_auto_scanned_serial = None;
                st.selected_device.clear();
                st.user_pinned_wifi = false;
                let ui = match st.overview_scan.as_ref() {
                    _ if st.shown.as_deref() == Some(LOG_FILE) => Vec::new(),
                    // Kept on screen, so a report can still be saved after unplugging
                    Some(scan) => vec![(
                        "overviewNote",
                        vec![json!(earlier_result("Phone disconnected.", scan)), json!(true)],
                    )],
                    None => vec![("clearOverview", vec![json!("No Phone Connected"), json!("")])],
                };
                (Vec::new(), String::new(), None, false, false, ui)
            } else {
                if let Some(usb_name) = newly_plugged_usb {
                    st.selected_device = usb_name;
                    st.user_pinned_wifi = false;
                } else if !st.detected_devices.contains_key(&st.selected_device) {
                    st.selected_device = st.device_order[0].clone();
                    st.user_pinned_wifi = false;
                } else if !st.user_pinned_wifi {
                    let cur_is_wifi = st
                        .detected_devices
                        .get(&st.selected_device)
                        .map(|d| d.connection != "USB")
                        .unwrap_or(false);
                    if cur_is_wifi {
                        if let Some(usb_name) = first_usb {
                            st.selected_device = usb_name;
                        }
                    }
                }
                let sel = st.selected_device.clone();
                let cur = st.detected_devices.get(&sel).cloned();
                if prev_serial.as_deref() != cur.as_ref().map(|d| d.serial.as_str()) {
                    st.live_prev_cpu = None;
                    st.live_cc_anchor = None;
                }
                let active_serials: HashSet<String> =
                    devs.iter().map(|d| d.serial.clone()).collect();
                if let Some(ref last) = st.last_auto_scanned_serial {
                    if !active_serials.contains(last) {
                        st.last_auto_scanned_serial = None;
                    }
                }
                let mut do_auto = false;
                let mut ui = Vec::new();
                if let Some(ref c) = cur {
                    // A log file stays on screen until a different phone comes along
                    let keep_file = st.shown.as_deref() == Some(LOG_FILE)
                        && prev_serial.as_deref() == Some(c.serial.as_str());
                    if !keep_file && st.show_phone(c) {
                        ui.push(("clearLive", vec![]));
                        ui.push(("setLabel", vec![json!(st.label_box)]));
                    }
                    let unread = st.overview_scan.is_none() && (st.scan_error.is_none() || !silent);
                    if st.settings.auto_scan
                        && !st.scanning
                        && c.authorized
                        && (unread || st.last_auto_scanned_serial.as_deref() != Some(c.serial.as_str()))
                    {
                        st.last_auto_scanned_serial = Some(c.serial.clone());
                        do_auto = true;
                    }
                    if !keep_file {
                        ui.push(match (st.overview_scan.as_ref(), c.authorized) {
                            (Some(_), true) => ("overviewNote", vec![json!(""), json!(false)]),
                            (Some(scan), false) => (
                                "overviewNote",
                                vec![json!(earlier_result(ask_text(c), scan)), json!(true)],
                            ),
                            (None, false) => (
                                "clearOverview",
                                vec![json!(waiting_title(c)), json!(ask_text(c))],
                            ),
                            (None, true) => {
                                let note = if do_auto {
                                    ""
                                } else {
                                    st.scan_error.as_deref().unwrap_or("This phone has not been scanned yet.")
                                };
                                ("clearOverview", vec![json!(c.name), json!(note)])
                            }
                        });
                    }
                }
                (
                    st.device_order.clone(),
                    sel,
                    cur,
                    do_auto,
                    st.settings.auto_switch_overview,
                    ui,
                )
            }
        };

        for (name, args) in overview_ui {
            emit_ui(&app, name, args);
        }
        if let Some(cur) = cur_dev {
            // A phone that hasn't accepted the USB debugging prompt is attached but can't be read
            let authorized = cur.authorized;
            let (text, conn_state) = conn_text(&cur);
            emit_ui(
                &app,
                "setDevices",
                vec![json!(names), json!(selected), json!(text), json!(conn_state)],
            );
            if let Some(owner) = extract_owner_from_phone_name(&selected) {
                emit_ui(&app, "setLabelIfEmpty", vec![json!(owner)]);
            }
            if !silent || (is_iphone(&cur) && !authorized) {
                let msg = if authorized {
                    format!(
                        "Ready | Connected via {} | Devices: {} | SB-Reader {}",
                        if is_iphone(&cur) { "USB" } else { "ADB" },
                        names.len(),
                        APP_VERSION
                    )
                } else {
                    format!("Phone found: {}", ask_text(&cur))
                };
                emit_ui(&app, "setStatus", vec![json!(msg)]);
            }
            if should_autoscan {
                if auto_switch {
                    emit_ui(&app, "switchTab", vec![json!("overview")]);
                }
                spawn_scan(app, inner_arc, selected);
            }
        } else {
            emit_ui(
                &app,
                "setDevices",
                vec![json!(Vec::<String>::new()), json!(""), json!("No phone"), json!("")],
            );
            if !silent {
                let msg = match adb_problem(&sock) {
                    Some(why) => format!("Error: {}", why),
                    None => format!("No phone detected | SB-Reader {}", APP_VERSION),
                };
                emit_ui(&app, "setStatus", vec![json!(msg)]);
            }
        }
    });
}

#[tauri::command]
fn on_ready(app: AppHandle, state: State<'_, AppState>) -> Value {
    let mut st = state.inner.lock().unwrap();
    let notice = st.settings_notice.take();
    let welcome = format!(
        "SB-READER {} READY\n{}\n{}\n{}",
        APP_VERSION,
        format_row("Android USB", "Plug in phone with USB Debugging on (auto-scans)"),
        format_row("iPhone USB", "Plug in, unlock and tap Trust (auto-scans)"),
        format_row("Wireless ADB", "Open Wireless ADB tab -> scan QR code")
    );
    let has_pdf = find_sop_pdf(&app, &st.settings.projects_dir).is_some();
    if let Some(msg) = notice {
        // Not in the status line: the first automatic scan would replace it
        app.dialog().message(msg).title("SB-Reader").kind(MessageDialogKind::Warning).show(|_| {});
    }
    json!({
        "welcome": welcome,
        "status": format!("Ready | SB-Reader {}", APP_VERSION),
        "has_pdf": has_pdf,
        "settings": settings_payload(&st.settings, true),
    })
}

#[tauri::command]
fn begin_adb_startup(app: AppHandle, state: State<'_, AppState>) {
    {
        let mut st = state.inner.lock().unwrap();
        if st.tracker_started {
            // The page was reloaded (F5 or a WebView restart): resend what it lost
            let ov = st.last_parsed.as_ref().map(|(pn, p)| {
                build_overview_payload(pn, p, &st.settings.temp_unit)
            });
            let label = st.label_box.clone();
            drop(st);
            emit_ui(&app, "bootStatus", vec![json!("Ready"), json!(true)]);
            emit_ui(&app, "setLabel", vec![json!(label)]);
            if let Some(ov_payload) = ov {
                emit_ui(&app, "updateOverview", vec![ov_payload]);
            }
            do_refresh_devices(
                app.clone(),
                Arc::clone(&state.inner),
                true,
                None,
            );
            return;
        }
        st.tracker_started = true;
    }

    let inner_arc = Arc::clone(&state.inner);
    let stop_flag = Arc::clone(&state.adb_stop);

    std::thread::spawn(move || {
        let s_copy = inner_arc.lock().unwrap().settings.clone();
        emit_ui(&app, "applySettings", vec![settings_payload(&s_copy, false)]);
        let sock = AdbSocketClient::new();
        ensure_adb_server(&sock);
        emit_ui(&app, "bootStatus", vec![json!("Ready"), json!(true)]);

        // Background GitHub update check (runs once at startup if enabled)
        if s_copy.auto_check_updates && !s_copy.update_repo.trim().is_empty() {
            let app_upd = app.clone();
            let inner_upd = Arc::clone(&inner_arc);
            let repo_upd = s_copy.update_repo.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                if let Ok(info) = updater::check_github_release(&repo_upd, env!("CARGO_PKG_VERSION")) {
                    if info.available {
                        if let Ok(mut st) = inner_upd.lock() {
                            st.latest_update = Some(info.clone());
                        }
                        emit_ui(&app_upd, "onUpdateCheck", vec![json!({ "ok": true, "info": info })]);
                    }
                }
            });
        }

        do_refresh_devices(
            app.clone(),
            Arc::clone(&inner_arc),
            false,
            None,
        );

        // Push tracker thread (0% CPU idle, instant plug-in events)
        let app_push = app.clone();
        let inner_push = Arc::clone(&inner_arc);
        let stop_push = Arc::clone(&stop_flag);
        std::thread::spawn(move || {
            let sock_p = AdbSocketClient::new();
            sock_p.track_devices(stop_push, |raw_payload| {
                if let Ok(mut st) = inner_push.lock() {
                    st.last_raw_devices = Some(raw_payload.clone());
                }
                do_refresh_devices(
                    app_push.clone(),
                    Arc::clone(&inner_push),
                    true,
                    Some(raw_payload),
                );
            });
        });

        // iPhones: own thread, so Apple's service can never hold up Android
        let app_ios = app.clone();
        let inner_ios = Arc::clone(&inner_arc);
        let stop_ios = Arc::clone(&stop_flag);
        std::thread::spawn(move || {
            apple::watch(stop_ios, || {
                let changed = {
                    let st = inner_ios.lock().unwrap();
                    !st.scanning && !st.detecting && st.apple_version != Some(apple::list_version())
                };
                if changed {
                    do_refresh_devices(app_ios.clone(), Arc::clone(&inner_ios), true, None);
                }
            });
        });

        // Fallback diff poller (every 4s, skips completely if raw host:devices-l unchanged)
        let app_poll = app.clone();
        let inner_poll = Arc::clone(&inner_arc);
        let stop_poll = Arc::clone(&stop_flag);
        std::thread::spawn(move || {
            let sock_f = AdbSocketClient::new();
            while !stop_poll.load(Ordering::Relaxed) {
                for _ in 0..20 {
                    if stop_poll.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                let busy = {
                    let st = inner_poll.lock().unwrap();
                    st.scanning || st.detecting
                };
                if busy {
                    continue;
                }
                if let Ok(raw_now) = sock_f.host_query("host:devices-l", 1500) {
                    let changed = {
                        let mut st = inner_poll.lock().unwrap();
                        if st.last_raw_devices.as_deref() == Some(raw_now.as_str()) {
                            false
                        } else {
                            st.last_raw_devices = Some(raw_now.clone());
                            true
                        }
                    };
                    if changed {
                        do_refresh_devices(
                            app_poll.clone(),
                            Arc::clone(&inner_poll),
                            true,
                            Some(raw_now),
                        );
                    }
                }
            }
        });
    });
}

#[tauri::command]
fn refresh_devices(app: AppHandle, state: State<'_, AppState>, silent: Option<bool>) {
    do_refresh_devices(
        app,
        Arc::clone(&state.inner),
        silent.unwrap_or(false),
        None,
    );
}

#[tauri::command]
fn select_device(app: AppHandle, state: State<'_, AppState>, name: String) {
    let (names, cur, prev_changed, cached, temp_unit, label) = {
        let mut st = state.inner.lock().unwrap();
        let Some(c) = st.detected_devices.get(&name).cloned() else {
            return;
        };
        let changed = !st.selected_device.is_empty() && st.selected_device != name;
        let has_usb = st
            .detected_devices
            .values()
            .any(|d| d.authorized && d.connection == "USB");
        st.user_pinned_wifi = c.connection != "USB" && has_usb;
        st.selected_device = name.clone();
        if changed {
            st.live_prev_cpu = None;
            st.live_cc_anchor = None;
        }
        // By serial only: names like "Galaxy S25 #2" move from phone to phone
        let cached = st
            .device_cache
            .get(&phone_key(&c.serial, &c.hw_serial))
            .cloned();
        st.show_phone(&c);
        if let Some(hit) = cached.as_ref() {
            st.last_parsed = Some((hit.phone_name.clone(), hit.parsed.clone()));
            st.last_report_text = hit.report.clone();
            st.overview_scan = Some(Arc::clone(&hit.scan));
            st.log_scan = Some(Arc::clone(&hit.scan));
        }
        (
            st.device_order.clone(),
            c,
            changed,
            cached,
            st.settings.temp_unit.clone(),
            st.label_box.clone(),
        )
    };

    if prev_changed {
        emit_ui(&app, "clearLive", vec![]);
    }
    emit_ui(&app, "setLabel", vec![json!(label)]);
    let (text, conn_state) = conn_text(&cur);
    emit_ui(
        &app,
        "setDevices",
        vec![json!(names), json!(name), json!(text), json!(conn_state)],
    );
    if let Some(owner) = extract_owner_from_phone_name(&name) {
        emit_ui(&app, "setLabelIfEmpty", vec![json!(owner)]);
    }

    if let Some(hit) = cached {
        if cur.authorized {
            emit_note(&app, "", false);
        } else {
            emit_note(&app, &earlier_result(ask_text(&cur), &hit.scan), true);
        }
        emit_ui(
            &app,
            "updateOverview",
            vec![build_overview_payload(&hit.phone_name, &hit.parsed, &temp_unit)],
        );
        emit_ui(&app, "setLog", vec![json!(hit.full_log), Value::Null]);
        emit_ui(&app, "setStatus", vec![json!(format!("Switched to {}", name))]);
    } else if cur.authorized {
        emit_ui(&app, "clearOverview", vec![json!(name), json!("")]);
        {
            let mut st = state.inner.lock().unwrap();
            if st.scanning {
                // Another phone is being read: the watchers start this one after it
                st.look_again();
                return;
            }
            st.last_auto_scanned_serial = Some(cur.serial.clone());
        }
        spawn_scan(app, Arc::clone(&state.inner), name);
    } else {
        emit_ui(
            &app,
            "clearOverview",
            vec![json!(waiting_title(&cur)), json!(ask_text(&cur))],
        );
    }
}

/// The Label box changed. Kept here too, so automatic scans can use it.
#[tauri::command]
fn set_label(state: State<'_, AppState>, label: String) {
    let mut st = state.inner.lock().unwrap();
    if let Some(key) = st.shown.clone() {
        st.labels.insert(key, label.clone());
    }
    st.label_box = label;
}

#[tauri::command]
fn start_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    phone_choice: Option<String>,
) {
    spawn_scan(app, Arc::clone(&state.inner), phone_choice.unwrap_or_default());
}

#[tauri::command]
fn cancel_scan(app: AppHandle, state: State<'_, AppState>) {
    let no_result = {
        let mut st = state.inner.lock().unwrap();
        if !st.scanning {
            return;
        }
        // The reading thread may stay blocked for a while; its result is dropped
        st.scanning = false;
        st.scan_seq += 1;
        st.scan_error = Some("Scan cancelled.".to_string());
        st.overview_scan.is_none()
    };
    emit_ui(&app, "setBusy", vec![json!(false)]);
    if no_result {
        emit_note(&app, "Scan cancelled.", false);
    }
    emit_ui(&app, "setStatus", vec![json!("Scan cancelled")]);
}

#[tauri::command]
async fn poll_live_once(state: State<'_, AppState>) -> Result<Value, String> {
    let (serial, prev_cpu, is_ua_known, max_mah_hint, iphone, samsung) = {
        let st = state.inner.lock().unwrap();
        if st.scanning {
            return Ok(json!({ "ok": false, "busy": true }));
        }
        let Some(dev) = st.detected_devices.get(&st.selected_device) else {
            return Ok(json!({ "ok": false, "no_device": true }));
        };
        if dev.serial.is_empty() {
            return Ok(json!({ "ok": false, "no_device": true }));
        }
        let from_file = st.shown.as_deref() == Some(LOG_FILE);
        let mm = st.last_parsed.as_ref().filter(|_| !from_file).and_then(|(_, p)| {
            p.battery_design_mah.or(p.battery_capacity_mah)
        });
        (
            dev.serial.clone(),
            st.live_prev_cpu,
            // Pixel sysfs current is always microamps; others are learned per phone
            st.live_ua_serials.contains(&dev.serial) || dev.brand == "pixel",
            mm,
            is_iphone(dev),
            dev.brand == "samsung",
        )
    };

    if iphone {
        let udid = serial.clone();
        let sample = tauri::async_runtime::spawn_blocking(move || apple::poll_live(&udid))
            .await
            .map_err(|e| e.to_string())?;
        let st = state.inner.lock().unwrap();
        if st.detected_devices.get(&st.selected_device).map(|d| &d.serial) != Some(&serial) {
            return Ok(json!({ "ok": false, "busy": true })); // swapped meanwhile
        }
        return Ok(match sample {
            Some(mut s) => {
                s.max_mah = max_mah_hint;
                json!({ "ok": true, "sample": s })
            }
            None => json!({ "ok": false }),
        });
    }

    let ser_clone = serial.clone();
    let (opt_sample, new_cpu) = tauri::async_runtime::spawn_blocking(move || {
        let sock = AdbSocketClient::new();
        poll_live_telemetry(&sock, &ser_clone, prev_cpu)
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(mut sample) = opt_sample else {
        return Ok(json!({ "ok": false }));
    };

    let mut st = state.inner.lock().unwrap();
    if st.detected_devices.get(&st.selected_device).map(|d| &d.serial) != Some(&serial) {
        // The phone was swapped while this reading was on its way
        return Ok(json!({ "ok": false, "busy": true }));
    }
    st.live_prev_cpu = new_cpu;

    if let Some(rc) = sample.raw_current {
        // Samsung gives mA here, and its fast charging can go past 8500
        if !samsung && (sample.raw_is_ua || rc.abs() > 8500) {
            st.live_ua_serials.insert(serial.clone());
        }
        if !sample.raw_is_ua && (is_ua_known || st.live_ua_serials.contains(&serial)) {
            let ma = normalize_current_ma(rc, &sample.status, true);
            sample.current_ma = Some(ma);
            if let Some(vv) = sample.voltage_v {
                sample.power_w = Some(((vv * ma as f64 / 1000.0) * 100.0).round() / 100.0);
            }
        }
    }

    if let Some(cc) = sample.charge_counter_mah {
        let now = Instant::now();
        if sample.current_ma.is_none() {
            if let Some((t_prev, cc_prev)) = st.live_cc_anchor {
                let dt = now.duration_since(t_prev).as_secs_f64();
                let d_cc = cc - cc_prev;
                if dt >= 4.0 && d_cc.abs() >= 1 {
                    let est_ma = normalize_current_ma(
                        ((d_cc as f64 / dt) * 3600.0).round() as i64,
                        &sample.status,
                        false,
                    );
                    sample.current_ma = Some(est_ma);
                    if let Some(vv) = sample.voltage_v {
                        sample.power_w = Some(((vv * est_ma as f64 / 1000.0) * 100.0).round() / 100.0);
                    }
                    if dt >= 20.0 {
                        st.live_cc_anchor = Some((now, cc));
                    }
                }
            } else {
                st.live_cc_anchor = Some((now, cc));
            }
        } else {
            st.live_cc_anchor = Some((now, cc));
        }
    }

    let max_mah = max_mah_hint.or_else(|| {
        match (sample.charge_counter_mah, sample.level) {
            (Some(cc), Some(lvl)) if lvl >= 5 => Some((cc as f64 / (lvl as f64 / 100.0)).round() as i64),
            _ => None,
        }
    });
    sample.max_mah = max_mah;

    Ok(json!({ "ok": true, "sample": sample }))
}

#[tauri::command]
fn update_setting(app: AppHandle, state: State<'_, AppState>, key: String, value: Value) {
    let (settings_snap, redraw_overview) = {
        let mut st = state.inner.lock().unwrap();
        match key.as_str() {
            "auto_scan" => {
                if let Some(b) = value.as_bool() {
                    st.settings.auto_scan = b;
                }
            }
            "auto_switch_overview" => {
                if let Some(b) = value.as_bool() {
                    st.settings.auto_switch_overview = b;
                }
            }
            "temp_unit" => {
                if let Some(s) = value.as_str() {
                    st.settings.temp_unit = if s == "F" { "F".to_string() } else { "C".to_string() };
                }
            }
            "color_mode" => {
                if let Some(s) = value.as_str() {
                    st.settings.color_mode = if s == "light" { "light".to_string() } else { "dark".to_string() };
                }
            }
            "accent_theme" => {
                if let Some(s) = value.as_str() {
                    st.settings.accent_theme = s.to_string();
                }
            }
            "background" => {
                if let Some(s) = value.as_str() {
                    if settings::BACKGROUNDS.contains(&s) {
                        st.settings.background = s.to_string();
                    }
                }
            }
            "update_repo" => {
                if let Some(s) = value.as_str() {
                    st.settings.update_repo = s.trim().to_string();
                }
            }
            "auto_check_updates" => {
                if let Some(b) = value.as_bool() {
                    st.settings.auto_check_updates = b;
                }
            }
            "font_scale" => {
                if let Some(n) = value.as_u64() {
                    st.settings.font_scale = settings::clamp_font_scale(n.min(1000) as u32);
                }
            }
            "font_family" => {
                if let Some(s) = value.as_str() {
                    if settings::FONT_FAMILIES.contains(&s) {
                        st.settings.font_family = s.to_string();
                    }
                }
            }
            "shop_name" => {
                if let Some(s) = value.as_str() {
                    st.settings.shop_name =
                        clean_line(s, settings::MAX_SHOP_NAME_CHARS).unwrap_or_default();
                }
            }
            "projects_dir" => {
                if let Some(s) = value.as_str() {
                    if !s.trim().is_empty() {
                        st.settings.projects_dir = s.trim().to_string();
                    }
                }
            }
            _ => return,
        }
        store_settings(&app, &st.settings);
        let ov = if key == "temp_unit" {
            st.last_parsed.as_ref().map(|(pn, p)| {
                build_overview_payload(pn, p, &st.settings.temp_unit)
            })
        } else {
            None
        };
        (st.settings.clone(), ov)
    };

    if key == "color_mode" {
        apply_window_theme(&app, &settings_snap.color_mode);
    }
    if key == "font_scale" {
        apply_ui_scale(&app, settings_snap.font_scale);
    }
    emit_ui(&app, "applySettings", vec![settings_payload(&settings_snap, false)]);
    if let Some(ov_payload) = redraw_overview {
        emit_ui(&app, "updateOverview", vec![ov_payload]);
    }
}

#[tauri::command]
fn pick_projects_dir(app: AppHandle, state: State<'_, AppState>) {
    let inner_arc = Arc::clone(&state.inner);
    let app_cb = app.clone();
    app.dialog().file().pick_folder(move |folder| {
        if let Some(fp) = folder {
            if let Ok(path) = fp.into_path() {
                let s_copy = {
                    let mut st = inner_arc.lock().unwrap();
                    st.settings.projects_dir = path.to_string_lossy().to_string();
                    store_settings(&app_cb, &st.settings);
                    st.settings.clone()
                };
                emit_ui(&app_cb, "applySettings", vec![settings_payload(&s_copy, false)]);
            }
        }
    });
}

#[tauri::command]
fn reset_projects_dir(app: AppHandle, state: State<'_, AppState>) {
    let s_copy = {
        let mut st = state.inner.lock().unwrap();
        st.settings.projects_dir = get_default_scans_dir().to_string_lossy().to_string();
        store_settings(&app, &st.settings);
        st.settings.clone()
    };
    emit_ui(&app, "applySettings", vec![settings_payload(&s_copy, false)]);
}

#[tauri::command]
fn restart_adb_server(app: AppHandle, state: State<'_, AppState>) {
    emit_ui(&app, "setStatus", vec![json!("Restarting ADB server...")]);
    let inner_arc = Arc::clone(&state.inner);
    std::thread::spawn(move || {
        let _ = run_adb(&["kill-server"], "");
        std::thread::sleep(Duration::from_millis(300));
        let _ = run_adb(&["start-server"], "");
        let msg = match adb_problem(&AdbSocketClient::new()) {
            Some(why) => format!("Error: {}", why),
            None => format!("ADB server restarted | SB-Reader {}", APP_VERSION),
        };
        emit_ui(&app, "setStatus", vec![json!(msg)]);
        do_refresh_devices(app, inner_arc, false, None);
    });
}

#[tauri::command]
fn copy_report(state: State<'_, AppState>) -> Value {
    let text = state.inner.lock().unwrap().last_report_text.clone();
    if text.is_empty() {
        return json!({ "ok": false });
    }
    let ok = arboard::Clipboard::new()
        .and_then(|mut cb| cb.set_text(text))
        .is_ok();
    json!({ "ok": ok })
}

#[tauri::command]
fn select_history_report(state: State<'_, AppState>, plain_text: String, key: String) {
    let mut st = state.inner.lock().unwrap();
    if !plain_text.is_empty() {
        st.last_report_text = plain_text;
    }
    st.log_scan = st.history_scans.get(&key).cloned();
}

/// Content of the PDF for the scan shown in Overview or Log. The page lays it
/// out in its print view, then calls `save_pdf_report`.
#[tauri::command]
fn pdf_report_data(state: State<'_, AppState>, from_log: bool, label: Option<String>) -> Value {
    let st = state.inner.lock().unwrap();
    let scan = if from_log { &st.log_scan } else { &st.overview_scan };
    match scan {
        Some(s) => json!(build_customer_report(s, label.as_deref(), &st.settings.shop_name)),
        None => Value::Null,
    }
}

/// Asks where to save (Windows confirms before replacing a file), then prints
/// the page's report view to that file and opens it.
#[tauri::command]
async fn save_pdf_report(
    app: AppHandle,
    state: State<'_, AppState>,
    from_log: bool,
    label: Option<String>,
) -> Result<Value, String> {
    let scan = {
        let st = state.inner.lock().unwrap();
        if from_log { st.log_scan.clone() } else { st.overview_scan.clone() }
    };
    let (Some(scan), Some(win)) = (scan, app.get_webview_window("main")) else {
        return Ok(json!({ "ok": false }));
    };
    let res = tauri::async_runtime::spawn_blocking(move || {
        let _ = fs::create_dir_all(&scan.dir);
        let picked = app
            .dialog()
            .file()
            .set_parent(&win)
            .set_title("Save PDF report")
            .set_directory(&scan.dir)
            .set_file_name(pdf_file_name(&scan, label.as_deref()))
            .add_filter("PDF document", &["pdf"])
            .blocking_save_file();
        let Some(target) = picked.and_then(|p| p.into_path().ok()) else {
            return json!({ "ok": false }); // cancelled
        };
        match pdf::print_to_pdf(&win, &target, pdf::regional_paper()) {
            Ok(()) => {
                let _ = open::that(&target);
                json!({ "ok": true })
            }
            Err(e) => {
                app.dialog()
                    .message(format!("The PDF was not saved.\n\n{}", e))
                    .title("SB-Reader")
                    .kind(MessageDialogKind::Error)
                    .parent(&win)
                    .blocking_show();
                json!({ "ok": false })
            }
        }
    })
    .await;
    res.map_err(|e| e.to_string())
}

#[tauri::command]
fn open_projects(state: State<'_, AppState>) {
    let target = {
        let st = state.inner.lock().unwrap();
        let root = PathBuf::from(&st.settings.projects_dir);
        let _ = fs::create_dir_all(&root);
        match st.last_user_dir.as_ref() {
            Some(d) if d.exists() => d.clone(),
            _ => root,
        }
    };
    let _ = open::that(target);
}

#[tauri::command]
fn open_csv(app: AppHandle, state: State<'_, AppState>) {
    let csv_path = {
        let st = state.inner.lock().unwrap();
        PathBuf::from(&st.settings.projects_dir).join("SB_Reader_Master_Log.csv")
    };
    if csv_path.exists() {
        let _ = open::that(csv_path);
    } else {
        emit_ui(&app, "setStatus", vec![json!("No CSV scans saved yet.")]);
    }
}

#[tauri::command]
fn open_pdf(app: AppHandle, state: State<'_, AppState>) {
    let proj = state.inner.lock().unwrap().settings.projects_dir.clone();
    if let Some(pdf) = find_sop_pdf(&app, &proj) {
        let _ = open::that(pdf);
    }
}

#[tauri::command]
fn browse_local(app: AppHandle, state: State<'_, AppState>) {
    let inner_arc = Arc::clone(&state.inner);
    let app_cb = app.clone();
    app.dialog()
        .file()
        .add_filter("Diagnostic Archives", &["zip", "txt", "log"])
        .pick_file(move |picked| {
            let Some(fp) = picked else {
                return;
            };
            let Ok(target) = fp.into_path() else {
                return;
            };
            let seq = {
                let mut st = inner_arc.lock().unwrap();
                if st.scanning {
                    return;
                }
                st.scanning = true;
                st.scan_seq += 1;
                st.scan_seq
            };
            emit_ui(&app_cb, "setBusy", vec![json!(true)]);
            emit_ui(
                &app_cb,
                "setStatus",
                vec![json!(format!(
                    "Reading {}...",
                    target
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("archive")
                ))],
            );
            std::thread::spawn(move || {
                match parse_dumpstate_archive_or_file(Path::new(&target), None) {
                    Ok(parsed) => {
                        // Only the file knows its phone, not the one plugged in
                        let phone = parsed.marketing_name.clone().unwrap_or_else(|| "Unknown phone".into());
                        save_and_push_scan(&app_cb, &inner_arc, seq, &phone, "", LOG_FILE, parsed);
                    }
                    Err(err) => {
                        {
                            let mut st = inner_arc.lock().unwrap();
                            if st.scan_seq != seq {
                                return; // cancelled
                            }
                            st.scanning = false;
                        }
                        emit_ui(&app_cb, "setBusy", vec![json!(false)]);
                        emit_ui(&app_cb, "setStatus", vec![json!(format!("Error: {}", err))]);
                    }
                }
            });
        });
}

#[tauri::command]
fn restart_qr(app: AppHandle, state: State<'_, AppState>) -> Value {
    let svc = format!("studio-sb{}", state.next_six_digits());
    let pwd = format!("{}", state.next_six_digits());
    let qr_text = format!("WIFI:T:ADB;S:{};P:{};;", svc, pwd);
    let svg_markup = QrCode::new(qr_text.as_bytes())
        .map(|code| {
            code.render::<svg::Color>()
                .min_dimensions(200, 200)
                .dark_color(svg::Color("#000000"))
                .light_color(svg::Color("#ffffff"))
                .build()
        })
        .unwrap_or_default();

    emit_ui(&app, "setQr", vec![json!(svg_markup)]);
    emit_ui(
        &app,
        "setWifiStatus",
        vec![json!("Waiting for QR scan..."), json!(""), json!("")],
    );

    let new_stop = Arc::new(AtomicBool::new(false));
    {
        let mut guard = state.qr_stop.lock().unwrap();
        guard.store(true, Ordering::Relaxed);
        *guard = Arc::clone(&new_stop);
    }

    let inner_arc = Arc::clone(&state.inner);
    let app_w = app.clone();
    std::thread::spawn(move || {
        let sock = AdbSocketClient::new();
        ensure_adb_server(&sock);
        while !new_stop.load(Ordering::Relaxed) {
            let services = adb_list_mdns_services();
            if let Some(hit) = services
                .iter()
                .find(|s| s.svc_type.contains("_adb-tls-pairing") && s.name.contains(&svc))
            {
                emit_ui(
                    &app_w,
                    "setWifiStatus",
                    vec![json!(format!("Pairing {}...", hit.address)), json!(""), json!("")],
                );
                let pres = adb_wireless_pair(&hit.address, &pwd);
                if pres.success {
                    emit_ui(
                        &app_w,
                        "setWifiStatus",
                        vec![json!("Paired - connecting..."), json!("ok"), json!("")],
                    );
                    let mut connected = false;
                    for _ in 0..8 {
                        if new_stop.load(Ordering::Relaxed) {
                            return;
                        }
                        std::thread::sleep(Duration::from_secs(1));
                        let svcs = adb_list_mdns_services();
                        if let Some(c_hit) = svcs
                            .iter()
                            .find(|s| s.svc_type.contains("_adb-tls-connect") && s.host == hit.host)
                        {
                            let cres = adb_wireless_connect(&c_hit.address);
                            if cres.success {
                                connected = true;
                                emit_ui(
                                    &app_w,
                                    "setWifiStatus",
                                    vec![
                                        json!(format!("Connected ({})", cres.message)),
                                        json!("ok"),
                                        json!(""),
                                    ],
                                );
                                do_refresh_devices(
                                    app_w.clone(),
                                    Arc::clone(&inner_arc),
                                    false,
                                    None,
                                );
                                break;
                            }
                        }
                    }
                    if !connected {
                        emit_ui(
                            &app_w,
                            "setWifiStatus",
                            vec![
                                json!(format!("Paired ({}) - enter Connect port.", hit.host)),
                                json!("ok"),
                                json!(format!("{}:", hit.host)),
                            ],
                        );
                        do_refresh_devices(app_w, inner_arc, false, None);
                    }
                    return;
                } else {
                    emit_ui(
                        &app_w,
                        "setWifiStatus",
                        vec![json!(format!("Pair failed: {}", pres.message)), json!("err"), json!("")],
                    );
                }
            }
            for _ in 0..6 {
                if new_stop.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    });

    json!({ "svg": svg_markup, "status": "Waiting for QR scan..." })
}

#[tauri::command]
fn stop_qr(state: State<'_, AppState>) {
    if let Ok(guard) = state.qr_stop.lock() {
        guard.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
fn wireless_pair(app: AppHandle, addr: String, code: String) {
    emit_ui(&app, "setWifiStatus", vec![json!("Pairing..."), json!(""), json!("")]);
    std::thread::spawn(move || {
        let res = adb_wireless_pair(&addr, &code);
        let prefill = if res.success && !res.host_ip.is_empty() {
            format!("{}:", res.host_ip)
        } else {
            String::new()
        };
        emit_ui(
            &app,
            "setWifiStatus",
            vec![
                json!(res.message),
                json!(if res.success { "ok" } else { "err" }),
                json!(prefill),
            ],
        );
    });
}

#[tauri::command]
fn wireless_connect(app: AppHandle, state: State<'_, AppState>, addr: String) {
    emit_ui(&app, "setWifiStatus", vec![json!("Connecting..."), json!(""), json!("")]);
    let inner_arc = Arc::clone(&state.inner);
    std::thread::spawn(move || {
        let res = adb_wireless_connect(&addr);
        emit_ui(
            &app,
            "setWifiStatus",
            vec![
                json!(res.message),
                json!(if res.success { "ok" } else { "err" }),
                json!(""),
            ],
        );
        if res.success {
            do_refresh_devices(app, inner_arc, false, None);
        }
    });
}

#[tauri::command]
fn wireless_disconnect(app: AppHandle, state: State<'_, AppState>) {
    let inner_arc = Arc::clone(&state.inner);
    std::thread::spawn(move || {
        let res = adb_wireless_disconnect_all();
        emit_ui(
            &app,
            "setWifiStatus",
            vec![
                json!(res.message),
                json!(if res.success { "ok" } else { "err" }),
                json!(""),
            ],
        );
        do_refresh_devices(app, inner_arc, false, None);
    });
}

#[tauri::command]
fn check_for_updates(app: AppHandle, state: State<'_, AppState>, repo_override: Option<String>) {
    let repo = {
        let mut st = state.inner.lock().unwrap();
        if let Some(r) = repo_override {
            let trimmed = r.trim().to_string();
            if trimmed != st.settings.update_repo {
                st.settings.update_repo = trimmed;
                store_settings(&app, &st.settings);
            }
        }
        st.settings.update_repo.clone()
    };
    let inner_arc = Arc::clone(&state.inner);
    std::thread::spawn(move || {
        match updater::check_github_release(&repo, env!("CARGO_PKG_VERSION")) {
            Ok(info) => {
                if let Ok(mut st) = inner_arc.lock() {
                    st.latest_update = if info.available { Some(info.clone()) } else { None };
                }
                emit_ui(&app, "onUpdateCheck", vec![json!({ "ok": true, "info": info })]);
            }
            Err(err) => {
                emit_ui(&app, "onUpdateCheck", vec![json!({ "ok": false, "error": err })]);
            }
        }
    });
}

#[tauri::command]
fn install_update(app: AppHandle, state: State<'_, AppState>) {
    let Some(updating) = restore::AppUpdate::begin() else {
        emit_ui(&app, "onUpdateInstall", vec![json!({ "ok": false, "error": "A phone is being flashed, or an update is already running. Try again after that." })]);
        return;
    };
    let info_opt = state.inner.lock().unwrap().latest_update.clone();
    let Some(info) = info_opt else {
        emit_ui(&app, "onUpdateInstall", vec![json!({ "ok": false, "error": "Check for updates first." })]);
        return;
    };
    // Without a checksum the file cannot be checked, so the user gets the page instead
    if info.download_url.is_empty() || info.sha256.is_empty() {
        if !info.release_url.is_empty() {
            let _ = open::that(&info.release_url);
            emit_ui(&app, "onUpdateInstall", vec![json!({ "ok": true, "opened_browser": true })]);
        } else {
            emit_ui(&app, "onUpdateInstall", vec![json!({ "ok": false, "error": "No installer asset found in this release." })]);
        }
        return;
    }
    let adb_stop = Arc::clone(&state.adb_stop);
    let qr_stop = Arc::clone(&state.qr_stop);
    std::thread::spawn(move || {
        let _updating = updating;
        match updater::download_and_launch_installer(&info.download_url, &info.asset_name, &info.sha256) {
            Ok(_) => {
                emit_ui(&app, "onUpdateInstall", vec![json!({ "ok": true, "launching": true })]);
                std::thread::sleep(Duration::from_millis(600));
                adb_stop.store(true, Ordering::Relaxed);
                if let Ok(guard) = qr_stop.lock() {
                    guard.store(true, Ordering::Relaxed);
                };
                if cfg!(target_os = "windows") {
                    app.exit(0);
                }
            }
            Err(err) => {
                emit_ui(&app, "onUpdateInstall", vec![json!({ "ok": false, "error": err })]);
            }
        }
    });
}

#[tauri::command]
fn open_release_page(state: State<'_, AppState>) {
    let url = state
        .inner
        .lock()
        .unwrap()
        .latest_update
        .as_ref()
        .map(|u| u.release_url.clone())
        .unwrap_or_default();
    if !url.is_empty() {
        let _ = open::that(url);
    }
}

/// Scale the whole interface (text, controls, spacing) like browser zoom.
/// Charts stay sharp because the page sees a matching devicePixelRatio.
fn apply_ui_scale(app: &AppHandle, percent: u32) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_zoom(percent as f64 / 100.0);
    }
}

// ---------------------------------------------------------------- iPhone restore

/// Runs slow work away from the window and turns the outcome into JSON.
async fn off_thread(work: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Value {
    match tauri::async_runtime::spawn_blocking(work).await {
        Ok(Ok(v)) => json!({ "ok": true, "data": v }),
        Ok(Err(e)) => json!({ "ok": false, "error": e }),
        Err(_) => json!({ "ok": false, "error": "Something went wrong. Try again." }),
    }
}

#[tauri::command]
async fn restore_check() -> Value {
    off_thread(restore::check).await
}

#[tauri::command]
async fn restore_latest(id: String) -> Value {
    off_thread(move || restore::latest(&restore::shown(&id)?)).await
}

#[tauri::command]
async fn restore_download(app: AppHandle, id: String) -> Value {
    off_thread(move || {
        restore::download(&restore::shown(&id)?, &|v| emit_ui(&app, "restoreStep", vec![restore::about(&id, v)]))?;
        Ok(Value::Null)
    })
    .await
}

#[tauri::command]
fn restore_stop_download() {
    restore::stop_download();
}

#[tauri::command]
async fn restore_start(app: AppHandle, ids: Vec<String>, choice: restore::Choice, confirmed: bool) -> Value {
    off_thread(move || {
        restore::flash(&ids, choice, confirmed, &|v| emit_ui(&app, "restoreStep", vec![v]))?;
        Ok(Value::Null)
    })
    .await
}

#[tauri::command]
async fn restore_exit(id: String) -> Value {
    off_thread(move || restore::exit_recovery(&id).map(|_| Value::Null)).await
}

/// Not while an iPhone is flashed: the flash goes through this service
#[tauri::command]
async fn restart_apple_service() -> Value {
    off_thread(|| match restore::AppUpdate::begin() {
        Some(_no_flash) => apple::restart_service().map(Value::from),
        None => Err("An iPhone is being flashed. Wait until it is done.".into()),
    })
    .await
}

#[tauri::command]
async fn backup_check() -> Value {
    off_thread(backup::check).await
}

#[tauri::command]
async fn backup_delete(id: String) -> Value {
    off_thread(move || backup::delete(&id).map(|_| Value::Null)).await
}

#[tauri::command]
async fn backup_folder() -> Value {
    off_thread(|| backup::open_folder().map(|_| Value::Null)).await
}

#[tauri::command]
fn backup_stop() {
    backup::stop();
}

#[tauri::command]
async fn backup_start(app: AppHandle, id: String) -> Value {
    off_thread(move || backup::back_up(&id, &|v| emit_ui(&app, "backupStep", vec![v])).map(|_| Value::Null)).await
}

/// From a backup, or from another iPhone that is connected
#[tauri::command]
async fn backup_put(app: AppHandle, id: String, source: String, live: bool, password: Option<String>, confirmed: bool) -> Value {
    off_thread(move || {
        let say = |v| emit_ui(&app, "backupStep", vec![v]);
        if live {
            backup::transfer(&source, &id, password, confirmed, &say)?;
        } else {
            backup::put_back(&id, &source, password, confirmed, &say)?;
        }
        Ok(Value::Null)
    })
    .await
}

#[tauri::command]
async fn samsung_check() -> Value {
    off_thread(samsung::check).await
}

#[tauri::command]
async fn samsung_latest(id: String) -> Value {
    off_thread(move || samsung::latest(&id)).await
}

/// Installs the newest version and keeps the data. Without an id it finishes the
/// flash that was cut off.
#[tauri::command]
async fn samsung_flash(app: AppHandle, id: String, confirmed: bool) -> Value {
    off_thread(move || {
        let say = |v| emit_ui(&app, "restoreStep", vec![restore::about("samsung", v)]);
        if id.is_empty() { samsung::finish(confirmed, &say)? } else { samsung::flash(&id, &say)? }
        Ok(Value::Null)
    })
    .await
}

#[tauri::command]
async fn restore_mode() -> Value {
    off_thread(|| Ok(restore::plugged())).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // The second copy of the app, without a window, that restores an iPhone
    if std::env::args().nth(1).as_deref() == Some(restore::WORKER_ARG) {
        restore::worker();
        return;
    }
    if std::env::args().nth(1).as_deref() == Some(backup::WORKER_ARG) {
        backup::worker();
        return;
    }
    if std::env::args().nth(1).as_deref() == Some(samsung::WORKER_ARG) {
        samsung::worker();
        return;
    }
    let app_state = AppState::new();
    let (initial_mode, initial_scale) = {
        let st = app_state.inner.lock().unwrap();
        (st.settings.color_mode.clone(), st.settings.font_scale)
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .setup(move |app| {
            apply_window_theme(app.handle(), &initial_mode);
            apply_ui_scale(app.handle(), initial_scale);
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_title(&format!("SB-Reader {}", APP_VERSION));
                // Small laptop screen at 150%: the window would reach below the taskbar
                if let Ok(Some(m)) = win.current_monitor() {
                    if m.size().to_logical::<f64>(m.scale_factor()).height < 700.0 {
                        let _ = win.maximize();
                    }
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if let Some(text) = restore::busy() {
                    api.prevent_close();
                    emit_ui(window.app_handle(), "restoreNotice", vec![json!(text)]);
                }
            }
            if matches!(event, tauri::WindowEvent::Destroyed) {
                let state = window.state::<AppState>();
                state.adb_stop.store(true, Ordering::Relaxed);
                if let Ok(guard) = state.qr_stop.lock() {
                    guard.store(true, Ordering::Relaxed);
                };
            }
        })
        .invoke_handler(tauri::generate_handler![
            on_ready,
            begin_adb_startup,
            refresh_devices,
            select_device,
            start_scan,
            cancel_scan,
            set_label,
            poll_live_once,
            update_setting,
            pick_projects_dir,
            reset_projects_dir,
            restart_adb_server,
            copy_report,
            open_projects,
            open_csv,
            open_pdf,
            browse_local,
            select_history_report,
            pdf_report_data,
            save_pdf_report,
            restart_qr,
            stop_qr,
            wireless_pair,
            wireless_connect,
            wireless_disconnect,
            check_for_updates,
            install_update,
            open_release_page,
            restore_check,
            restore_latest,
            restore_download,
            restore_stop_download,
            restore_start,
            restore_exit,
            restore_mode,
            backup_check,
            backup_delete,
            backup_folder,
            backup_stop,
            backup_start,
            backup_put,
            samsung_check,
            samsung_latest,
            samsung_flash,
            restart_apple_service,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SB-Reader");
}

#[cfg(test)]
mod overview_tests {
    use super::*;

    fn phone(serial: &str, hw: &str) -> AdbDevice {
        AdbDevice {
            name: "Galaxy S25".into(),
            hardware_model: String::new(),
            codename: String::new(),
            manufacturer: String::new(),
            serial: serial.into(),
            hw_serial: hw.into(),
            connection: "USB".into(),
            brand: "samsung".into(),
            authorized: !hw.is_empty(),
        }
    }

    #[test]
    fn results_and_label_never_pass_to_the_next_phone() {
        let mut st = InnerState::new(Settings::default()); // not the real settings file
        st.label_box = "Anna".into(); // typed before any phone was plugged in
        let (a, b) = (phone("AAA1", "AAA1"), phone("BBB2", "BBB2"));
        assert!(!st.show_phone(&a));
        assert_eq!(st.label_for("aaa1"), "Anna");
        st.last_parsed = Some(("Galaxy S25".into(), Telemetry::default()));

        assert!(st.show_phone(&b));
        assert!(st.last_parsed.is_none());
        assert_eq!(st.label_box, "");
        assert_eq!(st.label_for("aaa1"), "Anna"); // still right for a late scan of A

        assert!(st.show_phone(&a));
        assert_eq!(st.label_box, "Anna");
        // The same phone over Wi-Fi, or waiting for approval, is still phone A
        assert!(!st.show_phone(&phone("adb-AAA1-x._adb-tls-connect._tcp", "AAA1")));
        assert!(!st.show_phone(&phone("AAA1", "")));
        assert_eq!(st.label_box, "Anna");
    }

    #[test]
    fn same_model_phones_get_their_own_report_file() {
        let t = |s: &str| Telemetry { meid_or_serial: Some(s.into()), ..Default::default() };
        let a = txt_file_name("Default", "Galaxy S25", &t("R5CX12111111"), false);
        assert_eq!(a, "SB_Reader_Default_Galaxy_S25_111111.txt");
        assert_ne!(a, txt_file_name("Default", "Galaxy S25", &t("R5CX12222222"), false));
        // Same ending, but an S25+ is not an S25
        assert_eq!(
            txt_file_name("Default", "Galaxy S25+", &t("R5CX12111111"), false),
            "SB_Reader_Default_Galaxy_S25_Plus_111111.txt"
        );
        assert!(!txt_file_name("Default", "X", &t("AB12"), false).contains("AB12"));
        assert!(!txt_file_name("Default", "X", &t("R5CX12111111"), true).contains("111111.txt"));
        assert!(txt_file_name("Default", "X", &Telemetry::default(), false).ends_with(".txt"));
    }

    #[test]
    fn old_report_is_taken_over_only_by_its_own_phone() {
        let root = std::env::temp_dir().join(format!("sbr_adopt_{}", std::process::id()));
        let old_dir = root.join("User_Default_Samsung_Galaxy_S25");
        let new_dir = root.join("User_Default_Samsung_Galaxy_S25_Plus");
        fs::create_dir_all(&old_dir).unwrap();
        fs::create_dir_all(&new_dir).unwrap();
        let old = old_dir.join("SB_Reader_Default_Galaxy_S25.txt");
        fs::write(&old, format!("SB-READER\n{}\n", format_row("Serial", "R5CX12111111"))).unwrap();

        let new = new_dir.join("new.txt");
        let adopt = |serial| {
            adopt_old_report(&root, "Default", "Samsung Galaxy S25+", "Galaxy S25+", serial, &new)
        };
        adopt("R5CX12222222");
        assert!(old.exists() && !new.exists());
        adopt("R5CX12111111");
        assert!(!old_dir.exists() && new.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn master_log_follows_every_report() {
        let root = std::env::temp_dir().join(format!("sbr_master_{}", std::process::id()));
        let (a, b) = (root.join("User_A_X"), root.join("User_B_Y"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let master = || {
            write_master_txt(&root).unwrap();
            fs::read_to_string(root.join("SB_Reader_Master_Log.txt")).unwrap()
        };
        fs::write(b.join("SB_Reader_2.txt"), "two\n").unwrap();
        fs::write(a.join("SB_Reader_1.txt"), "one\n").unwrap();
        fs::write(a.join("notes.txt"), "mine").unwrap();
        assert_eq!(master(), "one\n\ntwo\n");
        fs::write(a.join("SB_Reader_1.txt"), "changed").unwrap();
        assert_eq!(master(), "changed\n\ntwo\n");
        fs::remove_file(b.join("SB_Reader_2.txt")).unwrap();
        assert_eq!(master(), "changed\n");
        fs::remove_dir_all(&root).unwrap();
    }

    /// A message sent to an element that is not on the page is never seen
    #[test]
    fn page_has_the_elements_that_show_messages() {
        let page = include_str!("../../frontend/index.html");
        for id in ["statusText", "progWrap", "ovNote"] {
            assert!(page.contains(&format!("id=\"{}\"", id)), "no element with id {}", id);
        }
    }

    #[test]
    fn empty_scan_shows_placeholders() {
        let t = Telemetry::default();
        let v = build_overview_payload("Phone", &t, "C");
        let s = v.to_string();
        assert!(!s.contains("NaN") && !s.contains("inf"));
        assert_eq!(v["kv_soh"], "N/A");
        assert_eq!(v["stat_cycles"], "N/A");
        assert_eq!(v["chip_temp"], "-");
    }

    #[test]
    fn iphone_gets_its_own_wording_and_android_keeps_its_own() {
        let mut t = Telemetry { android_version: Some("16".into()), ..Default::default() };
        let v = build_overview_payload("Phone", &t, "C");
        assert_eq!((&v["os_label"], &v["kv_os"]), (&json!("Android OS"), &json!("Android 16")));
        assert_eq!((&v["kv_patch"], &v["kv_ram"], &v["kv_temp"]), (&json!("-"), &json!("-"), &json!("-")));
        t.device_brand = apple::BRAND.into();
        let v = build_overview_payload("Phone", &t, "C");
        assert_eq!((&v["os_label"], &v["kv_os"]), (&json!("iOS"), &json!("iOS 16")));
        assert_eq!(v["kv_temp"], "Not shared by this iPhone");
    }

    #[test]
    fn idle_power_never_shows_minus_zero() {
        let t = Telemetry {
            battery_current_level: Some(100),
            battery_voltage_v: Some(4.29),
            battery_current_ma: Some(-5),
            ..Default::default()
        };
        let v = build_overview_payload("Phone", &t, "C");
        let title = v["bat_bar_title"].as_str().unwrap();
        assert!(title.ends_with("0.0 W") && !title.contains("-0.0"), "{}", title);
    }

    #[test]
    fn fahrenheit_conversion() {
        assert_eq!(fmt_temp(Some(25.0), "F"), "77.0 \u{b0}F");
        assert_eq!(fmt_temp(Some(-5.0), "C"), "-5.0 \u{b0}C");
        assert_eq!(fmt_temp(None, "F"), "-");
    }
}
