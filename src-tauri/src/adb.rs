use crate::models::{lookup_pixel_codename, resolve_marketing_name};
use crate::parser::{
    parse_fast_adb_dump, parse_live_telemetry_dump, parse_trade_in_status, LiveSample, Telemetry,
};
use regex::Regex;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::env;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone, Serialize)]
pub struct AdbDevice {
    pub name: String,
    pub hardware_model: String,
    pub codename: String,
    pub manufacturer: String,
    pub serial: String,
    pub hw_serial: String,
    pub connection: String,
    pub brand: String,
    pub authorized: bool,
}

#[derive(Debug, Clone)]
pub struct MdnsService {
    pub name: String,
    pub svc_type: String,
    pub address: String,
    pub host: String,
}

#[derive(Debug, Clone)]
pub struct WirelessResult {
    pub success: bool,
    pub message: String,
    pub host_ip: String,
}

pub struct AdbSocketClient {
    addr: SocketAddr,
}

impl AdbSocketClient {
    pub fn new() -> Self {
        Self {
            addr: SocketAddr::from(([127, 0, 0, 1], 5037)),
        }
    }

    fn connect(&self, timeout_ms: u64) -> Result<TcpStream, String> {
        let dur = Duration::from_millis(timeout_ms);
        let stream = TcpStream::connect_timeout(&self.addr, dur).map_err(|e| e.to_string())?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(dur));
        let _ = stream.set_write_timeout(Some(dur));
        Ok(stream)
    }

    pub fn is_running(&self) -> bool {
        self.connect(200).is_ok()
    }

    fn recv_exact(stream: &mut TcpStream, n: usize) -> Result<Vec<u8>, String> {
        let mut buf = vec![0u8; n];
        stream.read_exact(&mut buf).map_err(|e| e.to_string())?;
        Ok(buf)
    }

    fn send_req(stream: &mut TcpStream, cmd: &str) -> Result<(), String> {
        let raw = cmd.as_bytes();
        let hdr = format!("{:04x}", raw.len());
        stream.write_all(hdr.as_bytes()).map_err(|e| e.to_string())?;
        stream.write_all(raw).map_err(|e| e.to_string())?;
        let status = Self::recv_exact(stream, 4)?;
        if status == b"OKAY" {
            return Ok(());
        }
        if status == b"FAIL" {
            let len_hex = String::from_utf8_lossy(&Self::recv_exact(stream, 4)?).to_string();
            let err_len = usize::from_str_radix(&len_hex, 16).unwrap_or(0);
            let msg = if err_len > 0 {
                String::from_utf8_lossy(&Self::recv_exact(stream, err_len)?).to_string()
            } else {
                "ADB FAIL".to_string()
            };
            return Err(msg);
        }
        Err(format!("Unexpected ADB status: {:?}", status))
    }

    pub fn host_query(&self, cmd: &str, timeout_ms: u64) -> Result<String, String> {
        let mut stream = self.connect(timeout_ms)?;
        Self::send_req(&mut stream, cmd)?;
        let len_hex = String::from_utf8_lossy(&Self::recv_exact(&mut stream, 4)?).to_string();
        let len = usize::from_str_radix(&len_hex, 16).map_err(|e| e.to_string())?;
        if len == 0 {
            return Ok(String::new());
        }
        let body = Self::recv_exact(&mut stream, len)?;
        Ok(String::from_utf8_lossy(&body).to_string())
    }

    pub fn shell(&self, serial: &str, shell_cmd: &str, timeout_ms: u64) -> Result<String, String> {
        let mut stream = self.connect(timeout_ms)?;
        let transport = if serial.is_empty() {
            "host:transport-any".to_string()
        } else {
            format!("host:transport:{}", serial)
        };
        Self::send_req(&mut stream, &transport)?;
        Self::send_req(&mut stream, &format!("shell:{}", shell_cmd))?;
        let mut out = Vec::new();
        let mut chunk = [0u8; 16384];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => break,
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(String::from_utf8_lossy(&out).to_string())
    }

    pub fn track_devices<F>(&self, stop: Arc<AtomicBool>, mut on_update: F)
    where
        F: FnMut(String),
    {
        while !stop.load(Ordering::Relaxed) {
            if let Ok(mut stream) = self.connect(2000) {
                if Self::send_req(&mut stream, "host:track-devices-l").is_ok() {
                    let mut hdr = [0u8; 4];
                    while !stop.load(Ordering::Relaxed) {
                        match stream.read_exact(&mut hdr) {
                            Ok(()) => {
                                let len_hex = String::from_utf8_lossy(&hdr);
                                let len = usize::from_str_radix(len_hex.trim(), 16).unwrap_or(0);
                                let payload = if len > 0 {
                                    match Self::recv_exact(&mut stream, len) {
                                        Ok(b) => String::from_utf8_lossy(&b).to_string(),
                                        Err(_) => break,
                                    }
                                } else {
                                    String::new()
                                };
                                on_update(payload);
                            }
                            Err(e)
                                if e.kind() == std::io::ErrorKind::TimedOut
                                    || e.kind() == std::io::ErrorKind::WouldBlock =>
                            {
                                continue;
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
            for _ in 0..15 {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

static ADB_EXE_CACHE: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
static PROP_CACHE: OnceLock<Mutex<HashMap<String, (String, String, String)>>> = OnceLock::new();

fn prop_cache() -> &'static Mutex<HashMap<String, (String, String, String)>> {
    PROP_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

const ADB_MISSING: &str = "Part of SB-Reader (adb.exe) is missing. Antivirus software may have removed it. Restore it there, or install SB-Reader again.";
const ADB_BROKEN: &str = "Part of SB-Reader (adb.exe) does not start. Check that antivirus software does not block it, or install SB-Reader again.";

/// Why no Android phone can be found at all, if the cause is on this PC
pub fn adb_problem(sock: &AdbSocketClient) -> Option<&'static str> {
    if sock.is_running() {
        None
    } else if find_adb_executable().is_none() {
        Some(ADB_MISSING)
    } else {
        Some(ADB_BROKEN)
    }
}

/// Drops what is remembered about phones that are gone. Wi-Fi addresses pass
/// from one phone to the next, and the old phone's name must not go with them.
pub fn forget_absent_phones(raw_devices: &str) {
    let here: HashSet<&str> = raw_devices.lines().filter_map(|l| l.split_whitespace().next()).collect();
    if let Ok(mut map) = prop_cache().lock() {
        map.retain(|k, _| here.contains(k.as_str()));
    }
}

pub fn find_adb_executable() -> Option<PathBuf> {
    let lock = ADB_EXE_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some(ref p) = *guard {
            if p.is_file() {
                return Some(p.clone());
            }
        }
    }
    let found = (|| -> Option<PathBuf> {
            let exe_name = if cfg!(target_os = "windows") { "adb.exe" } else { "adb" };

            // Check bundled platform-tools next to executable first
            if let Ok(cur) = env::current_exe() {
                if let Some(dir) = cur.parent() {
                    for rel in [
                        dir.join("platform-tools").join(exe_name),
                        dir.join("resources").join("platform-tools").join(exe_name),
                        dir.join(exe_name),
                    ] {
                        if rel.is_file() {
                            return Some(rel);
                        }
                    }
                }
            }

            // Check PATH
            if let Ok(path_var) = env::var("PATH") {
                let sep = if cfg!(target_os = "windows") { ';' } else { ':' };
                for p in path_var.split(sep) {
                    let cand = PathBuf::from(p).join(exe_name);
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }

            // Platform standard paths
            if cfg!(target_os = "windows") {
                let mut cands = vec![
                    PathBuf::from("C:/platform-tools/adb.exe"),
                    PathBuf::from("C:/Android/platform-tools/adb.exe"),
                ];
                if let Ok(la) = env::var("LOCALAPPDATA") {
                    cands.push(PathBuf::from(la).join("Android").join("Sdk").join("platform-tools").join("adb.exe"));
                }
                if let Some(desk) = dirs::desktop_dir() {
                    cands.push(desk.join("platform-tools").join("adb.exe"));
                }
                for c in cands {
                    if c.is_file() {
                        return Some(c);
                    }
                }
            } else {
                for p in ["/usr/bin/adb", "/usr/local/bin/adb"] {
                    let c = PathBuf::from(p);
                    if c.is_file() {
                        return Some(c);
                    }
                }
            }

            None
    })();
    if let Some(ref p) = found {
        if let Ok(mut guard) = lock.lock() {
            *guard = Some(p.clone());
        }
    }
    found
}

pub fn run_adb(args: &[&str], serial: &str) -> (bool, String) {
    run_adb_for(args, serial, Duration::from_secs(40))
}

/// adb.exe itself waits forever for a phone that went out of reach
fn run_adb_for(args: &[&str], serial: &str, limit: Duration) -> (bool, String) {
    let Some(adb) = find_adb_executable() else {
        return (false, ADB_MISSING.to_string());
    };
    let mut cmd = Command::new(adb);
    if !serial.is_empty() {
        cmd.arg("-s").arg(serial);
    }
    cmd.args(args);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let done = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().and_then(|mut child| {
        let (tx, rx) = std::sync::mpsc::channel();
        let read = |mut from: Box<dyn Read + Send>| {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut all = Vec::new();
                let _ = from.read_to_end(&mut all);
                let _ = tx.send(());
                all
            })
        };
        let out = read(Box::new(child.stdout.take().expect("piped")));
        let err = read(Box::new(child.stderr.take().expect("piped")));
        let end = Instant::now() + limit;
        for _ in 0..2 {
            if rx.recv_timeout(end.saturating_duration_since(Instant::now())).is_err() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "the phone did not answer"));
            }
        }
        Ok(std::process::Output { status: child.wait()?, stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
    });
    match done {
        Ok(out) => {
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            let err = String::from_utf8_lossy(&out.stderr);
            if !err.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&err);
            }
            (out.status.success(), text.trim().to_string())
        }
        Err(e) => (false, format!("ADB error: {}", e)),
    }
}

pub fn ensure_adb_server(sock: &AdbSocketClient) -> bool {
    if sock.is_running() {
        return true;
    }
    if find_adb_executable().is_none() {
        return false;
    }
    let (ok, _) = run_adb(&["start-server"], "");
    ok || sock.is_running()
}

pub fn detect_adb_devices(sock: &AdbSocketClient, raw_devices_text: Option<&str>) -> Vec<AdbDevice> {
    static RE_MODEL: OnceLock<Regex> = OnceLock::new();
    static RE_DEV: OnceLock<Regex> = OnceLock::new();
    let re_model = RE_MODEL.get_or_init(|| Regex::new(r"model:(\S+)").unwrap());
    let re_dev = RE_DEV.get_or_init(|| Regex::new(r"device:(\S+)").unwrap());

    let raw = match raw_devices_text {
        Some(t) => t.to_string(),
        None => match sock.host_query("host:devices-l", 2000) {
            Ok(s) => s,
            Err(_) => {
                let (ok, out) = run_adb(&["devices", "-l"], "");
                if !ok {
                    return Vec::new();
                }
                out.lines().skip(1).collect::<Vec<_>>().join("\n")
            }
        },
    };

    let mut devices: Vec<AdbDevice> = Vec::new();
    for line in raw.lines() {
        let s = line.trim();
        if s.is_empty() || s.contains("offline") {
            continue;
        }
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let serial = parts[0].to_string();
        let state = parts[1];

        if state == "unauthorized" {
            let conn = if serial.contains(':') || serial.contains("_adb-tls-") {
                "Wi-Fi"
            } else {
                "USB"
            };
            devices.push(AdbDevice {
                name: "ADB Device [Tap Allow USB Debugging]".to_string(),
                hardware_model: String::new(),
                codename: String::new(),
                manufacturer: "Android".to_string(),
                serial: serial.clone(),
                hw_serial: String::new(),
                connection: conn.to_string(),
                brand: "android".to_string(),
                authorized: false,
            });
            continue;
        }
        if state != "device" {
            continue;
        }

        let mut model_name = re_model
            .captures(s)
            .map(|c| c[1].replace('_', " "))
            .unwrap_or_default();
        let codename = re_dev
            .captures(s)
            .map(|c| c[1].to_string())
            .unwrap_or_default();

        let (mfg, mkt, hw_ser_prop) = {
            let cached = prop_cache().lock().ok().and_then(|m| m.get(&serial).cloned());
            if let Some(triple) = cached {
                triple
            } else {
                let prop_cmd = "getprop ro.product.manufacturer; echo '---'; getprop ro.config.marketing_name; echo '---'; getprop ro.serialno";
                let out = sock
                    .shell(&serial, prop_cmd, 2000)
                    .unwrap_or_else(|_| run_adb_for(&["shell", prop_cmd], &serial, Duration::from_secs(4)).1);
                let mut chunks = out.split("---");
                let m1 = chunks.next().unwrap_or("").trim().to_string();
                let m2 = chunks.next().unwrap_or("").trim().to_string();
                let m3 = chunks.next().unwrap_or("").trim().to_string();
                if !m1.is_empty() || !m2.is_empty() || !m3.is_empty() {
                    if let Ok(mut map) = prop_cache().lock() {
                        map.insert(serial.clone(), (m1.clone(), m2.clone(), m3.clone()));
                    }
                }
                (m1, m2, m3)
            }
        };

        if model_name.is_empty() {
            if let Some(px) = lookup_pixel_codename(&codename) {
                model_name = px.to_string();
            }
        }

        let is_pixel = mfg.to_lowercase().contains("google")
            || model_name.to_lowercase().contains("pixel")
            || lookup_pixel_codename(&codename).is_some();
        let is_samsung = mfg.to_lowercase().contains("samsung")
            || model_name.to_uppercase().starts_with("SM-")
            || model_name.to_uppercase().starts_with("SM ");
        let brand = if is_pixel {
            "pixel"
        } else if is_samsung {
            "samsung"
        } else {
            "android"
        };

        let norm_hw = if model_name.to_uppercase().starts_with("SM ") {
            model_name.replace(' ', "-")
        } else {
            model_name.clone()
        };

        let friendly = resolve_marketing_name(
            if norm_hw.is_empty() { None } else { Some(&norm_hw) },
            if mkt.is_empty() { None } else { Some(&mkt) },
            if codename.is_empty() { None } else { Some(&codename) },
        );

        let display_name = if let Some(fr) = friendly {
            if is_samsung && !fr.to_lowercase().starts_with("samsung") {
                format!("Samsung {}", fr)
            } else if is_pixel && !fr.to_lowercase().starts_with("google") {
                format!("Google {}", fr)
            } else {
                fr
            }
        } else if !mkt.is_empty() {
            mkt
        } else if !model_name.is_empty() {
            model_name.clone()
        } else if serial.contains(':') || serial.contains("_adb-tls-") {
            "ADB Device (Wi-Fi)".to_string()
        } else {
            "ADB Device".to_string()
        };

        let conn = if serial.contains(':') || serial.contains("_adb-tls-") {
            "Wi-Fi"
        } else {
            "USB"
        };

        let hw_serial = if !hw_ser_prop.is_empty() {
            hw_ser_prop
        } else if conn == "USB" {
            serial.clone()
        } else if let Some(rest) = serial.strip_prefix("adb-") {
            rest.split('-').next().unwrap_or("").to_string()
        } else {
            String::new()
        };

        devices.push(AdbDevice {
            name: display_name,
            hardware_model: model_name,
            codename,
            manufacturer: if !mfg.is_empty() {
                mfg
            } else if is_pixel {
                "Google".to_string()
            } else if is_samsung {
                "Samsung".to_string()
            } else {
                "Android".to_string()
            },
            serial,
            hw_serial,
            connection: conn.to_string(),
            brand: brand.to_string(),
            authorized: true,
        });
    }

    // Prune stale prop_cache entries against all raw connected serials before deduplication
    if raw_devices_text.is_none() {
        let live: HashSet<String> = devices.iter().map(|d| d.serial.clone()).collect();
        if let Ok(mut map) = prop_cache().lock() {
            map.retain(|k, _| live.contains(k));
        }
    }

    // Sort USB connections ahead of Wi-Fi so wired devices always take priority
    devices.sort_by_key(|d| (d.connection != "USB", !d.authorized));

    // Deduplicate same physical phone connected over both USB and Wi-Fi (keep USB)
    let mut seen_hw: HashSet<String> = HashSet::new();
    let mut deduped: Vec<AdbDevice> = Vec::with_capacity(devices.len());
    for d in devices {
        if d.authorized && !d.hw_serial.is_empty() {
            let key = d.hw_serial.to_lowercase();
            if !seen_hw.insert(key) {
                continue;
            }
        }
        deduped.push(d);
    }
    let mut devices = deduped;

    // Disambiguate genuinely distinct phones with the same model using clean numbering (#2, #3)
    let mut seen_names: HashMap<String, usize> = HashMap::new();
    for d in &mut devices {
        let idx = seen_names.entry(d.name.clone()).or_insert(0);
        *idx += 1;
        if *idx > 1 {
            d.name = format!("{} #{}", d.name, *idx);
        }
    }

    devices
}

/// Printed last by the scan command. Without it the output was cut off.
const SCAN_END: &str = "__SBR_SCAN_END__";

/// A cable pulled mid-scan, a timeout or a locked-down phone still yields some
/// text. Reading that as a finished scan replaced good reports with N/A ones.
fn check_complete(raw: &str) -> Result<(), String> {
    if !raw.contains(SCAN_END) {
        return Err("The connection to the phone was lost before the scan finished. Check the cable and scan again.".to_string());
    }
    if !raw.lines().any(|l| l.trim_start().starts_with("level:")) {
        return Err("The phone did not send any battery data. Unlock it and scan again.".to_string());
    }
    Ok(())
}

pub fn scan_device_fast_adb(
    sock: &AdbSocketClient,
    serial: &str,
    target_device: Option<&AdbDevice>,
) -> Result<(String, String, Telemetry), String> {
    if let Some(why) = adb_problem(sock).filter(|_| !ensure_adb_server(sock)) {
        return Err(why.to_string());
    }

    let owned_target;
    let target = if let Some(td) = target_device {
        td
    } else {
        let devs = detect_adb_devices(sock, None);
        if devs.is_empty() {
            return Err("No ADB device found. Enable USB debugging and tap Allow.".to_string());
        }
        owned_target = devs
            .iter()
            .find(|d| !serial.is_empty() && d.serial == serial)
            .cloned()
            .unwrap_or_else(|| devs[0].clone());
        &owned_target
    };

    if !target.authorized {
        return Err("USB debugging is unauthorized. Unlock the phone and tap Allow.".to_string());
    }

    let shell_cmd = concat!(
        "for p in ro.product.manufacturer ro.boot.em.model ro.product.model ro.product.device ",
        "ro.config.marketing_name ro.build.PDA ro.build.display.id ro.build.id ro.serialno ",
        "ro.build.version.release ro.build.version.security_patch ro.build.version.oneui ril.product_code ro.boot.hardware.color; do ",
        "v=$(getprop $p 2>/dev/null); [ -n \"$v\" ] && echo \"[$p]: [$v]\"; done; ",
        "grep -m1 MemTotal /proc/meminfo 2>/dev/null; ",
        "dumpsys battery 2>/dev/null; ",
        "dumpsys batteryproperties 2>/dev/null; ",
        "dumpsys android.hardware.health.IHealth/default 2>/dev/null; ",
        "cat /sys/class/power_supply/battery/uevent /sys/class/power_supply/bms/uevent 2>/dev/null; ",
        // bms: Qualcomm, maxfg: Pixel. fg_asoc and battery_cycle: Samsung phones
        // from before `dumpsys battery` had these values
        "for d in /sys/class/power_supply/battery /sys/class/power_supply/bms /sys/class/power_supply/maxfg; do ",
        "for f in charge_full charge_full_design cycle_count first_usage_date manufacturing_date health_index current_now batt_full_capacity fg_fullcapnom fg_asoc battery_cycle; do ",
        "[ -r $d/$f ] && { v=; read -r v < $d/$f; ",
        "[ -n \"$v\" ] && echo \"/sys/class/power_supply/battery/$f: $v\"; } 2>/dev/null; done; done; ",
        "stat -f -c 'STAT_STORAGE %b %a %S' /data 2>/dev/null || stat -f -c 'STAT_STORAGE %b %a %S' /storage/emulated/0 2>/dev/null || df /data 2>/dev/null; ", // Android 5 has no stat
        "echo __SBR_SCAN_END__"
    );

    let read = sock
        .shell(&target.serial, shell_cmd, 12_000)
        .or_else(|_| {
            let (ok, out) = run_adb(&["shell", shell_cmd], &target.serial);
            if ok || !out.is_empty() {
                Ok(out)
            } else {
                Err("The phone did not answer. Check the cable and scan again.".to_string())
            }
        })
        .and_then(|raw| check_complete(&raw).map(|_| raw));

    let mut parsed = match read {
        Ok(raw) => parse_fast_adb_dump(&raw, &target.serial, Some(crate::models::without_number(&target.name))),
        // A freshly reset phone at its setup screens refuses every command but this
        Err(why) => sock
            .shell(&target.serial, "tradeinmode getstatus", 3000)
            .ok()
            .and_then(|raw| parse_trade_in_status(&raw, &target.name))
            .ok_or(why)?,
    };
    if target.brand == "pixel" {
        parsed.device_brand = "pixel".to_string();
    }
    let phone_name = if !target.name.is_empty() {
        target.name.clone()
    } else {
        parsed
            .marketing_name
            .clone()
            .unwrap_or_else(|| "Android Phone".to_string())
    };
    Ok((phone_name, target.serial.clone(), parsed))
}

pub fn poll_live_telemetry(
    sock: &AdbSocketClient,
    serial: &str,
    prev_cpu: Option<(u64, u64)>,
) -> (Option<LiveSample>, Option<(u64, u64)>) {
    let cmd = concat!(
        "dumpsys battery 2>/dev/null; ",
        "dumpsys batteryproperties 2>/dev/null; ",
        "dumpsys android.hardware.health.IHealth/default 2>/dev/null | head -n 40; ",
        "echo __PARCEL_NOW__; service call batteryproperties 1 i32 2 2>/dev/null; ",
        "echo __PARCEL_AVG__; service call batteryproperties 1 i32 3 2>/dev/null; ",
        "echo __PARCEL_END__; ",
        "for d in /sys/class/power_supply/battery /sys/class/power_supply/bms; do ",
        "for f in current_now current_avg batt_current_ua_now batt_current_ua_avg voltage_now charge_counter temp charge_type; do ",
        // Shell builtin read instead of $(cat ...): no fork per file. On phones that
        // deny these files the old form cost 1.5-3 s per poll; this costs ~10 ms.
        "[ -r $d/$f ] && { v=; read -r v < $d/$f; [ -n \"$v\" ] && echo \"SYS_$f:$v\"; } 2>/dev/null; done; done; ",
        "{ read -r v < /proc/stat && echo \"$v\"; } 2>/dev/null; ", // Android 5 has no head
        "grep -E '^(MemTotal|MemAvailable):' /proc/meminfo 2>/dev/null"
    );

    let raw = sock
        .shell(serial, cmd, 3500)
        .unwrap_or_else(|_| run_adb_for(&["shell", cmd], serial, Duration::from_secs(4)).1);
    let low = raw.to_lowercase();
    if raw.is_empty() || (!low.contains("level:") && !low.contains("sys_voltage_now")) {
        return (None, prev_cpu);
    }
    let (sample, cur_cpu) = parse_live_telemetry_dump(&raw, prev_cpu);
    (Some(sample), cur_cpu)
}

pub fn normalize_wireless_target(raw_addr: &str) -> Option<String> {
    let s = raw_addr.trim();
    let (ip, port) = s.split_once(':')?;
    let parts: Vec<&str> = ip.split('.').collect();
    if parts.len() != 4 || !parts.iter().all(|p| p.parse::<u8>().is_ok()) {
        return None;
    }
    let port_num: u16 = port.trim().parse().ok()?;
    if port_num == 0 {
        return None;
    }
    Some(format!("{}:{}", ip.trim(), port_num))
}

pub fn adb_wireless_pair(addr: &str, code: &str) -> WirelessResult {
    let Some(target) = normalize_wireless_target(addr) else {
        return WirelessResult {
            success: false,
            message: "Invalid IP:Port (example: 192.168.1.45:37421)".to_string(),
            host_ip: String::new(),
        };
    };
    let clean_code = code.trim();
    if clean_code.len() != 6 || !clean_code.chars().all(|c| c.is_ascii_digit()) {
        return WirelessResult {
            success: false,
            message: "Pairing code must be 6 digits.".to_string(),
            host_ip: String::new(),
        };
    }
    let (ok, out) = run_adb(&["pair", &target, clean_code], "");
    let host_ip = target.split(':').next().unwrap_or("").to_string();
    let success = ok && out.to_lowercase().contains("successfully paired");
    WirelessResult {
        success,
        message: if out.is_empty() {
            if success { "Paired successfully".to_string() } else { "Pairing failed".to_string() }
        } else {
            out
        },
        host_ip,
    }
}

pub fn adb_wireless_connect(addr: &str) -> WirelessResult {
    let Some(target) = normalize_wireless_target(addr) else {
        return WirelessResult {
            success: false,
            message: "Invalid IP:Port (example: 192.168.1.45:41289)".to_string(),
            host_ip: String::new(),
        };
    };
    let (ok, out) = run_adb(&["connect", &target], "");
    let low = out.to_lowercase();
    let success = ok && (low.contains("connected to") || low.contains("already connected"));
    WirelessResult {
        success,
        message: if success {
            if out.is_empty() { format!("Connected to {}", target) } else { out }
        } else {
            friendly_connect_error(&target, &out)
        },
        host_ip: target.split(':').next().unwrap_or("").to_string(),
    }
}

/// Turns adb's raw socket errors into a next step a technician can act on.
fn friendly_connect_error(target: &str, out: &str) -> String {
    let low = out.to_lowercase();
    if low.contains("10060") || low.contains("timed out") || low.contains("failed to respond") {
        format!(
            "No answer from {}. Check the phone is on the same Wi-Fi and use the IP:port shown under Wireless debugging.",
            target
        )
    } else if low.contains("10061") || low.contains("refused") {
        format!(
            "{} refused the connection. The port changes whenever Wireless debugging restarts: copy the current one from the phone.",
            target
        )
    } else if out.trim().is_empty() {
        "Connection failed".to_string()
    } else {
        out.trim().to_string()
    }
}

pub fn adb_wireless_disconnect_all() -> WirelessResult {
    let (ok, out) = run_adb(&["disconnect"], "");
    WirelessResult {
        success: ok,
        message: if out.is_empty() { "Disconnected all wireless devices".to_string() } else { out },
        host_ip: String::new(),
    }
}

pub fn adb_list_mdns_services() -> Vec<MdnsService> {
    static RE_MDNS: OnceLock<Regex> = OnceLock::new();
    let re = RE_MDNS.get_or_init(|| Regex::new(r"^(\S+)\s+(\S+)\s+(\d+\.\d+\.\d+\.\d+:\d+)").unwrap());
    let (ok, out) = run_adb(&["mdns", "services"], "");
    if !ok {
        return Vec::new();
    }
    let mut list = Vec::new();
    for line in out.lines() {
        if let Some(caps) = re.captures(line.trim()) {
            let addr = caps[3].to_string();
            let host = addr.split(':').next().unwrap_or("").to_string();
            list.push(MdnsService {
                name: caps[1].to_string(),
                svc_type: caps[2].to_string(),
                address: addr,
                host,
            });
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache(serial: &str, mfg: &str, mkt: &str, hw: &str) {
        prop_cache()
            .lock()
            .unwrap()
            .insert(serial.to_string(), (mfg.to_string(), mkt.to_string(), hw.to_string()));
    }

    #[test]
    fn cut_off_scans_are_errors() {
        assert!(check_complete("").is_err());
        assert!(check_complete("  level: 50\n  status: 2\n").is_err()); // dropped partway
        assert!(check_complete("[ro.serialno]: [X]\n__SBR_SCAN_END__\n").is_err()); // no battery data
        assert!(check_complete("  level: 50\r\n__SBR_SCAN_END__\r\n").is_ok());
    }

    #[test]
    fn unauthorized_and_offline_devices() {
        let sock = AdbSocketClient::new();
        let raw = "\
TESTUNAUTH01           unauthorized usb:1-1 transport_id:3
TESTOFFLINE1           offline transport_id:4
";
        let devs = detect_adb_devices(&sock, Some(raw));
        assert_eq!(devs.len(), 1); // offline is skipped
        assert!(!devs[0].authorized);
        assert_eq!(devs[0].connection, "USB");
        assert!(devs[0].name.contains("Allow"));
        assert!(detect_adb_devices(&sock, Some("")).is_empty());
    }

    #[test]
    fn same_phone_on_usb_and_wifi_is_listed_once() {
        let sock = AdbSocketClient::new();
        cache("TESTDEDUP01", "samsung", "Galaxy S25+", "TESTDEDUP01");
        cache("adb-TESTDEDUP01-AbCd._adb-tls-connect._tcp", "samsung", "Galaxy S25+", "TESTDEDUP01");
        // Wi-Fi listed first: USB must still win
        let raw = "\
adb-TESTDEDUP01-AbCd._adb-tls-connect._tcp device product:pa2qcsx model:SM_S936U device:pa2q transport_id:2
TESTDEDUP01            device usb:1-1 product:pa2qcsx model:SM_S936U device:pa2q transport_id:1
";
        let devs = detect_adb_devices(&sock, Some(raw));
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].connection, "USB");
        assert_eq!(devs[0].brand, "samsung");
        assert_eq!(devs[0].serial, "TESTDEDUP01");
    }

    #[test]
    fn two_phones_of_the_same_model_are_numbered() {
        let sock = AdbSocketClient::new();
        cache("TESTPIXA01", "Google", "", "TESTPIXA01");
        cache("TESTPIXB01", "Google", "", "TESTPIXB01");
        let raw = "\
TESTPIXA01             device usb:1-1 product:shiba model:Pixel_8 device:shiba transport_id:5
TESTPIXB01             device usb:1-2 product:shiba model:Pixel_8 device:shiba transport_id:6
";
        let devs = detect_adb_devices(&sock, Some(raw));
        assert_eq!(devs.len(), 2);
        assert!(devs.iter().all(|d| d.brand == "pixel"));
        assert_ne!(devs[0].name, devs[1].name, "{:?}", devs.iter().map(|d| &d.name).collect::<Vec<_>>());
    }

    #[test]
    fn connect_errors_are_actionable() {
        let m = friendly_connect_error("192.0.2.1:5555", "cannot connect to 192.0.2.1:5555: A connection attempt failed ... (10060)");
        assert!(m.starts_with("No answer from 192.0.2.1:5555"));
        let m = friendly_connect_error("192.168.1.5:40000", "cannot connect to 192.168.1.5:40000: No connection could be made because the target machine actively refused it. (10061)");
        assert!(m.contains("refused") && m.contains("port changes"));
        assert_eq!(friendly_connect_error("x", ""), "Connection failed");
        assert_eq!(friendly_connect_error("x", " other error \n"), "other error");
    }
}
