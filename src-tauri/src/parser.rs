use crate::models::{
    extract_screen_model, format_row, format_storage_tier, grade_battery_health,
    resolve_marketing_name,
};
use crate::settings::APP_VERSION;
use chrono::{DateTime, Local};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Telemetry {
    pub device_brand: String,
    pub scan_mode: String,
    pub marketing_name: Option<String>,
    pub model_number: Option<String>,
    pub device_codename: Option<String>,
    pub firmware_version: Option<String>,
    pub meid_or_serial: Option<String>,
    pub android_version: Option<String>,
    pub oneui_version: Option<String>,
    pub security_patch: Option<String>,
    pub ram_total_gb: Option<String>,
    pub screen_model: Option<String>,

    pub battery_asoc: Option<i64>,
    pub battery_cycles: Option<f64>,
    pub battery_capacity_mah: Option<i64>,
    pub battery_design_mah: Option<i64>,
    pub battery_charge_counter_mah: Option<i64>,
    pub battery_current_level: Option<i64>,
    pub battery_voltage_v: Option<f64>,
    pub battery_current_ma: Option<i64>,
    pub battery_temp_c: Option<f64>,
    pub battery_tech: Option<String>,
    pub battery_status: Option<String>,
    pub power_source: Option<String>,
    pub battery_first_use: Option<String>,

    pub storage_summary: Option<String>,
    pub storage_used_gb: Option<f64>,
    pub storage_free_gb: Option<f64>,
    pub storage_used_pct: Option<i64>,
    pub data_source: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct LiveSample {
    pub level: Option<i64>,
    pub voltage_v: Option<f64>,
    pub temp_c: Option<f64>,
    pub status: String,
    pub power_source: String,
    pub charge_counter_mah: Option<i64>,
    pub current_ma: Option<i64>,
    pub power_w: Option<f64>,
    pub eta_text: String,
    pub cpu_pct: Option<i64>,
    pub ram_used_gb: Option<f64>,
    pub ram_total_gb: Option<f64>,
    pub ram_pct: Option<i64>,
    pub max_mah: Option<i64>,
    #[serde(skip)]
    pub raw_current: Option<i64>,
    #[serde(skip)]
    pub raw_is_ua: bool,
}

pub fn parse_cpu_stat_line(line: &str) -> Option<(u64, u64)> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 5 || parts[0] != "cpu" {
        return None;
    }
    let vals: Vec<u64> = parts[1..]
        .iter()
        .filter_map(|p| p.parse::<u64>().ok())
        .collect();
    if vals.len() < 4 {
        return None;
    }
    let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
    let total: u64 = vals.iter().sum();
    Some((idle, total))
}

pub fn parse_batteryproperties_parcel(lines: &[String]) -> Option<i64> {
    static RE_HEX: OnceLock<Regex> = OnceLock::new();
    let re_hex = RE_HEX.get_or_init(|| Regex::new(r"\b([0-9a-fA-F]{8})\b").unwrap());
    let joined = lines.join("\n");
    if !joined.contains("Parcel(") {
        return None;
    }
    let mut words: Vec<u32> = Vec::new();
    for line in lines {
        let hex_part = line.split('\'').next().unwrap_or(line);
        for cap in re_hex.captures_iter(hex_part) {
            if let Ok(w) = u32::from_str_radix(&cap[1], 16) {
                words.push(w);
            }
        }
    }
    // Layout A (Android 10-17): [0]=0, [1]=status, [2]=1 (present), [3]=low32, [4]=high32
    // Layout B (older Android): [0]=0, [1]=1 (present), [2]=low32, [3]=high32
    let (lo, hi) = if words.len() >= 5 && words[0] == 0 && words[2] == 1 {
        (words[3], words[4])
    } else if words.len() >= 4 && words[0] == 0 && words[1] == 1 {
        (words[2], words[3])
    } else {
        return None;
    };
    let raw64 = (lo as u64) | ((hi as u64) << 32);
    let signed = raw64 as i64;
    if signed == 0 || signed == i64::MIN || signed == i32::MIN as i64 || signed.abs() > 50_000_000 {
        return None;
    }
    Some(signed)
}

pub fn normalize_current_ma(raw_val: i64, status_str: &str, is_microamps: bool) -> i64 {
    let mut ma = if is_microamps {
        (raw_val as f64 / 1000.0).round() as i64
    } else if raw_val.abs() > 15_000 || (status_str == "Discharging" && raw_val.abs() > 4_500) {
        (raw_val as f64 / 1000.0).round() as i64
    } else {
        raw_val
    };
    if status_str == "Discharging" && ma > 0 {
        ma = -ma;
    } else if status_str == "Charging" && ma < 0 {
        ma = ma.abs();
    }
    ma
}

fn format_epoch_or_date(raw: &str) -> Option<String> {
    // Samsung dumpsys wraps values in brackets, e.g. "battery FirstUseDate: [20250201]"
    let s = raw.trim().trim_start_matches('[').trim_end_matches(']').trim();
    if s.is_empty() || s == "0" || s == "19700101" {
        return None;
    }
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_digit()) {
        return Some(format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]));
    }
    if let Ok(ts) = s.parse::<i64>() {
        let secs = if ts > 1_000_000_000_000 { ts / 1000 } else { ts };
        if secs > 1_400_000_000 && secs < 2_200_000_000 {
            if let Some(dt) = DateTime::from_timestamp(secs, 0) {
                return Some(dt.format("%Y-%m-%d").to_string());
            }
        }
    }
    if s.len() >= 10 && &s[4..5] == "-" && &s[7..8] == "-" {
        return Some(s[..10].to_string());
    }
    None
}

/// Android reports battery temperature in tenths of a degree Celsius
/// (dumpsys "temperature: 277" and sysfs "temp" both mean 27.7 C), including
/// single-digit and negative values from a cold phone ("85" = 8.5 C, "-50" = -5.0 C).
fn tenths_to_celsius(v: i64) -> Option<f64> {
    let c = v as f64 / 10.0;
    if (-30.0..=95.0).contains(&c) {
        Some(c)
    } else {
        None
    }
}

fn first_int(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'-' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
            let start = i;
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            return s[start..i].parse::<i64>().ok();
        }
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            return s[start..i].parse::<i64>().ok();
        }
        i += 1;
    }
    None
}

/// First number in the line. A negative one is None: phones report -1 for "not
/// available", and dropping the minus sign turned that into a real-looking 1.
fn first_uint(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            if start > 0 && b[start - 1] == b'-' && (start < 2 || !b[start - 2].is_ascii_alphanumeric()) {
                return None;
            }
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            return s[start..i].parse::<i64>().ok();
        }
        i += 1;
    }
    None
}

pub fn parse_fast_adb_dump(
    raw_out: &str,
    serial_hint: &str,
    phone_name_reference: Option<&str>,
) -> Telemetry {
    static RE_PROP: OnceLock<Regex> = OnceLock::new();
    let re_prop = RE_PROP.get_or_init(|| Regex::new(r"^\[([^\]]+)\]:\s*\[(.*)\]$").unwrap());

    let mut t = Telemetry {
        device_brand: "android".to_string(),
        scan_mode: "Fast ADB".to_string(),
        data_source: "Fast ADB".to_string(),
        ..Default::default()
    };

    let mut props: HashMap<String, String> = HashMap::new();
    let mut ac_on = false;
    let mut usb_on = false;
    let mut wl_on = false;
    let mut raw_curr: Option<i64> = None;
    let mut raw_curr_is_ua = false;
    let mut sys_cap_full: Option<i64> = None;
    let mut sys_cap_des: Option<i64> = None;

    for raw_line in raw_out.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(caps) = re_prop.captures(line) {
            let k = caps[1].trim().to_string();
            let v = caps[2].trim().to_string();
            if !v.is_empty() {
                props.insert(k, v);
            }
            continue;
        }
        if line.starts_with("MemTotal:") {
            if let Some(kb) = first_uint(line) {
                let gb = (kb as f64 / (1024.0 * 1024.0)).ceil() as i64;
                t.ram_total_gb = Some(format!("{} GB", gb));
            }
            continue;
        }
        if line.starts_with("STAT_STORAGE ") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                if let (Ok(blocks), Ok(avail), Ok(bsize)) = (
                    parts[1].parse::<f64>(),
                    parts[2].parse::<f64>(),
                    parts[3].parse::<f64>(),
                ) {
                    if blocks > 0.0 && bsize > 0.0 {
                        let total_gb = (blocks * bsize) / 1_000_000_000.0;
                        let free_gb = (avail * bsize) / 1_000_000_000.0;
                        let used_gb = (total_gb - free_gb).max(0.0);
                        let pct = ((used_gb / total_gb) * 100.0).round() as i64;
                        t.storage_summary = Some(format_storage_tier(total_gb));
                        t.storage_used_gb = Some((used_gb * 10.0).round() / 10.0);
                        t.storage_free_gb = Some((free_gb * 10.0).round() / 10.0);
                        t.storage_used_pct = Some(pct.clamp(0, 100));
                    }
                }
            }
            continue;
        }

        let low = line.to_lowercase();
        if low.starts_with("ac powered:") {
            ac_on = low.contains("true");
        } else if low.starts_with("usb powered:") {
            usb_on = low.contains("true");
        } else if low.starts_with("wireless powered:") {
            wl_on = low.contains("true");
        } else if low.starts_with("level:") && t.battery_current_level.is_none() {
            if let Some(v) = first_uint(line) {
                t.battery_current_level = Some(v.clamp(0, 100));
            }
        } else if low.starts_with("status:") && t.battery_status.is_none() {
            if let Some(code) = first_uint(line) {
                t.battery_status = Some(
                    match code {
                        2 => "Charging",
                        3 => "Discharging",
                        4 => "Not Charging",
                        5 => "Full",
                        _ => "Unknown",
                    }
                    .to_string(),
                );
            }
        } else if low.starts_with("voltage:") && t.battery_voltage_v.is_none() {
            if let Some(v) = first_uint(line) {
                if v > 100_000 {
                    t.battery_voltage_v = Some((v as f64 / 1_000_000.0 * 1000.0).round() / 1000.0);
                } else if v > 100 {
                    t.battery_voltage_v = Some((v as f64 / 1000.0 * 1000.0).round() / 1000.0);
                }
            }
        } else if low.starts_with("temperature:") && t.battery_temp_c.is_none() {
            if let Some(v) = first_int(line) {
                if let Some(c) = tenths_to_celsius(v) {
                    t.battery_temp_c = Some(c);
                }
            }
        } else if low.starts_with("technology:") && t.battery_tech.is_none() {
            if let Some((_, val)) = line.split_once(':') {
                let v = val.trim();
                if !v.is_empty() {
                    t.battery_tech = Some(v.to_string());
                }
            }
        } else if (low.starts_with("charge counter:") || low.starts_with("charge_counter="))
            && t.battery_charge_counter_mah.is_none()
        {
            if let Some(v) = first_uint(line) {
                let mah = if v > 50_000 {
                    (v as f64 / 1000.0).round() as i64
                } else {
                    v
                };
                if mah > 0 {
                    t.battery_charge_counter_mah = Some(mah);
                }
            }
        } else if low.contains("msavedbatteryasoc")
            || low.contains("battery_health_index")
            || low.contains("/health_index:")
        {
            if let Some(v) = first_uint(line) {
                if (1..=100).contains(&v) {
                    t.battery_asoc = Some(v);
                }
            }
        } else if low.contains("msavedbatteryusage") || low.contains("battery_cycle:") || low.contains("/cycle_count:") {
            if let Some(v) = first_uint(line) {
                if low.contains("msavedbatteryusage") {
                    t.battery_cycles = Some(((v as f64 / 100.0) * 100.0).round() / 100.0);
                } else if v < 10_000 {
                    t.battery_cycles = Some(v as f64);
                }
            }
        } else if low.contains("first_usage_date")
            || low.contains("msavedbatteryfirstusedate")
            || low.contains("battery firstusedate")
            || low.contains("manufacturing_date")
        {
            if t.battery_first_use.is_none() {
                let val = line.rsplit_once(':').or_else(|| line.rsplit_once('=')).map(|(_, v)| v).unwrap_or("");
                if let Some(d) = format_epoch_or_date(val) {
                    t.battery_first_use = Some(d);
                }
            }
        } else if low.contains("/charge_full:") || low.contains("power_supply_charge_full=") || low.contains("/batt_full_capacity:") || low.contains("/fg_fullcapnom:") {
            if let Some(v) = first_uint(line) {
                let mah = if v > 50_000 { (v as f64 / 1000.0).round() as i64 } else { v };
                if (500..=15_000).contains(&mah) && sys_cap_full.is_none() {
                    sys_cap_full = Some(mah);
                }
            }
        } else if low.contains("/charge_full_design:") || low.contains("power_supply_charge_full_design=") {
            if let Some(v) = first_uint(line) {
                let mah = if v > 50_000 { (v as f64 / 1000.0).round() as i64 } else { v };
                if (500..=15_000).contains(&mah) && sys_cap_des.is_none() {
                    sys_cap_des = Some(mah);
                }
            }
        } else if low.contains("batterycurrentmicroamps") || low.contains("/current_now:") || low.contains("power_supply_current_now=") {
            if raw_curr.is_none() {
                if let Some(v) = first_int(line) {
                    raw_curr = Some(v);
                    if low.contains("microamps") {
                        raw_curr_is_ua = true;
                    }
                }
            }
        }
    }

    // Power source
    t.power_source = Some(
        if ac_on {
            "AC"
        } else if usb_on {
            "USB"
        } else if wl_on {
            "Wireless"
        } else {
            "Battery"
        }
        .to_string(),
    );


    t.battery_capacity_mah = sys_cap_full;
    t.battery_design_mah = sys_cap_des;
    if t.battery_asoc.is_none() {
        if let (Some(full), Some(des)) = (t.battery_capacity_mah, t.battery_design_mah) {
            if des > 0 {
                let pct = ((full as f64 / des as f64) * 100.0).round() as i64;
                if (1..=105).contains(&pct) {
                    t.battery_asoc = Some(pct.min(100));
                }
            }
        }
    }

    // Properties -> brand, model, firmware, OS, One UI, security patch, serial
    let mfg = props.get("ro.product.manufacturer").cloned().unwrap_or_default();
    let model = props
        .get("ro.boot.em.model")
        .or_else(|| props.get("ro.product.model"))
        .cloned();
    let codename = props.get("ro.product.device").cloned();
    let log_mkt = props.get("ro.config.marketing_name").cloned();

    let is_pixel = mfg.to_lowercase().contains("google")
        || model.as_deref().unwrap_or("").to_lowercase().contains("pixel");
    let is_samsung = mfg.to_lowercase().contains("samsung")
        || model.as_deref().unwrap_or("").to_uppercase().starts_with("SM-");
    t.device_brand = if is_pixel {
        "pixel".to_string()
    } else if is_samsung {
        "samsung".to_string()
    } else {
        "android".to_string()
    };

    t.model_number = model.clone();
    t.device_codename = codename.clone();
    t.marketing_name = resolve_marketing_name(
        model.as_deref(),
        log_mkt.as_deref(),
        codename.as_deref(),
    )
    .or_else(|| phone_name_reference.map(|s| s.to_string()))
    .or(model);

    t.firmware_version = props
        .get("ro.build.PDA")
        .or_else(|| props.get("ro.build.display.id"))
        .or_else(|| props.get("ro.build.id"))
        .cloned();
    t.meid_or_serial = props
        .get("ro.serialno")
        .cloned()
        .or_else(|| if !serial_hint.is_empty() { Some(serial_hint.to_string()) } else { None });
    t.android_version = props.get("ro.build.version.release").cloned();
    t.security_patch = props.get("ro.build.version.security_patch").cloned();

    if let Some(oui_raw) = props.get("ro.build.version.oneui") {
        if let Ok(n) = oui_raw.parse::<i64>() {
            if n >= 10_000 {
                let major = n / 10_000;
                let minor = (n % 10_000) / 100;
                t.oneui_version = Some(format!("One UI {}.{}", major, minor));
            }
        }
    }

    // Current: Samsung sysfs reports mA, Pixel (like the kernel ABI) reports uA.
    // Decided after the brand is known so small Pixel readings near full aren't read as mA.
    if let Some(rc) = raw_curr {
        let st = t.battery_status.as_deref().unwrap_or("Unknown");
        let is_ua = raw_curr_is_ua || t.device_brand == "pixel";
        t.battery_current_ma = Some(normalize_current_ma(rc, st, is_ua));
    }

    t.screen_model = extract_screen_model(
        t.model_number.as_deref(),
        t.marketing_name.as_deref(),
        &t.device_brand,
    );

    t
}

pub fn parse_live_telemetry_dump(
    raw_out: &str,
    prev_cpu: Option<(u64, u64)>,
) -> (LiveSample, Option<(u64, u64)>) {
    let mut s = LiveSample {
        status: "Unknown".to_string(),
        power_source: "Battery".to_string(),
        eta_text: "-".to_string(),
        ..Default::default()
    };

    let mut ac_on = false;
    let mut usb_on = false;
    let mut wl_on = false;
    let mut sys_vals: HashMap<String, String> = HashMap::new();
    let mut parcel_now: Vec<String> = Vec::new();
    let mut parcel_avg: Vec<String> = Vec::new();
    let mut in_parcel = "";
    let mut cur_cpu: Option<(u64, u64)> = None;
    let mut mem_total_kb: Option<u64> = None;
    let mut mem_avail_kb: Option<u64> = None;
    let mut current_raw: Option<i64> = None;
    let mut current_is_ua = false;

    for raw_line in raw_out.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        match line {
            "__PARCEL_NOW__" => {
                in_parcel = "now";
                continue;
            }
            "__PARCEL_AVG__" => {
                in_parcel = "avg";
                continue;
            }
            "__PARCEL_END__" => {
                in_parcel = "";
                continue;
            }
            _ => {}
        }
        if in_parcel == "now" {
            parcel_now.push(line.to_string());
            continue;
        }
        if in_parcel == "avg" {
            parcel_avg.push(line.to_string());
            continue;
        }

        if let Some(rest) = line.strip_prefix("SYS_") {
            if let Some((k, v)) = rest.split_once(':') {
                let kk = k.trim().to_string();
                let vv = v.trim().to_string();
                if !kk.is_empty() && !vv.is_empty() {
                    sys_vals.entry(kk).or_insert(vv);
                }
            }
            continue;
        }
        if line.starts_with("cpu ") {
            cur_cpu = parse_cpu_stat_line(line);
            continue;
        }
        if line.starts_with("MemTotal:") {
            mem_total_kb = first_uint(line).map(|v| v as u64);
            continue;
        }
        if line.starts_with("MemAvailable:") {
            mem_avail_kb = first_uint(line).map(|v| v as u64);
            continue;
        }

        let low = line.to_lowercase();
        if low.starts_with("ac powered:") {
            ac_on = low.contains("true");
        } else if low.starts_with("usb powered:") {
            usb_on = low.contains("true");
        } else if low.starts_with("wireless powered:") {
            wl_on = low.contains("true");
        } else if low.starts_with("level:") && s.level.is_none() {
            s.level = first_uint(line).map(|v| v.clamp(0, 100));
        } else if low.starts_with("status:") && s.status == "Unknown" {
            if let Some(code) = first_uint(line) {
                s.status = match code {
                    2 => "Charging",
                    3 => "Discharging",
                    4 => "Not Charging",
                    5 => "Full",
                    _ => "Unknown",
                }
                .to_string();
            }
        } else if low.starts_with("voltage:") && s.voltage_v.is_none() {
            if let Some(v) = first_uint(line) {
                if v > 100_000 {
                    s.voltage_v = Some((v as f64 / 1_000_000.0 * 1000.0).round() / 1000.0);
                } else if v > 100 {
                    s.voltage_v = Some((v as f64 / 1000.0 * 1000.0).round() / 1000.0);
                }
            }
        } else if low.starts_with("temperature:") && s.temp_c.is_none() {
            if let Some(v) = first_int(line) {
                s.temp_c = tenths_to_celsius(v);
            }
        } else if low.starts_with("charge counter:") && s.charge_counter_mah.is_none() {
            if let Some(v) = first_uint(line) {
                let mah = if v > 50_000 { (v as f64 / 1000.0).round() as i64 } else { v };
                if mah > 0 {
                    s.charge_counter_mah = Some(mah);
                }
            }
        } else if low.contains("batterycurrentmicroamps") && current_raw.is_none() {
            if let Some(v) = first_int(line) {
                current_raw = Some(v);
                current_is_ua = true;
            }
        }
    }

    s.power_source = if ac_on {
        "AC"
    } else if usb_on {
        "USB"
    } else if wl_on {
        "Wireless"
    } else {
        "Battery"
    }
    .to_string();

    if s.voltage_v.is_none() {
        if let Some(vs) = sys_vals.get("voltage_now").and_then(|v| first_uint(v)) {
            if vs > 100_000 {
                s.voltage_v = Some((vs as f64 / 1_000_000.0 * 1000.0).round() / 1000.0);
            } else if vs > 100 {
                s.voltage_v = Some((vs as f64 / 1000.0 * 1000.0).round() / 1000.0);
            }
        }
    }
    if s.temp_c.is_none() {
        if let Some(ts) = sys_vals.get("temp").and_then(|v| first_int(v)) {
            s.temp_c = tenths_to_celsius(ts);
        }
    }
    if s.charge_counter_mah.is_none() {
        if let Some(cc) = sys_vals.get("charge_counter").and_then(|v| first_uint(v)) {
            let mah = if cc > 50_000 { (cc as f64 / 1000.0).round() as i64 } else { cc };
            if mah > 0 {
                s.charge_counter_mah = Some(mah);
            }
        }
    }

    // Current priority: Binder parcel (always uA) -> sysfs batt_current_ua -> sysfs current_now
    if current_raw.is_none() {
        if let Some(p) = parse_batteryproperties_parcel(&parcel_now)
            .or_else(|| parse_batteryproperties_parcel(&parcel_avg))
        {
            current_raw = Some(p);
            current_is_ua = true;
        }
    }
    if current_raw.is_none() {
        for key in ["batt_current_ua_now", "batt_current_ua_avg"] {
            if let Some(v) = sys_vals.get(key).and_then(|x| first_int(x)) {
                current_raw = Some(v);
                current_is_ua = true;
                break;
            }
        }
    }
    if current_raw.is_none() {
        for key in ["current_now", "current_avg"] {
            if let Some(v) = sys_vals.get(key).and_then(|x| first_int(x)) {
                current_raw = Some(v);
                break;
            }
        }
    }

    s.raw_current = current_raw;
    s.raw_is_ua = current_is_ua;
    if let Some(rc) = current_raw {
        let ma = normalize_current_ma(rc, &s.status, current_is_ua);
        s.current_ma = Some(ma);
        if let Some(vv) = s.voltage_v {
            s.power_w = Some(((vv * ma as f64 / 1000.0) * 100.0).round() / 100.0);
        }
    }

    // CPU %
    if let (Some((p_idle, p_tot)), Some((c_idle, c_tot))) = (prev_cpu, cur_cpu) {
        let dt = c_tot.saturating_sub(p_tot);
        let di = c_idle.saturating_sub(p_idle);
        if dt > 0 {
            let pct = (((dt.saturating_sub(di)) as f64 / dt as f64) * 100.0).round() as i64;
            s.cpu_pct = Some(pct.clamp(0, 100));
        }
    }

    // RAM
    if let (Some(tot), Some(avail)) = (mem_total_kb, mem_avail_kb) {
        if tot > 0 {
            let used = tot.saturating_sub(avail);
            let tot_gb = ((tot as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
            let used_gb = ((used as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
            let pct = ((used as f64 / tot as f64) * 100.0).round() as i64;
            s.ram_total_gb = Some(tot_gb);
            s.ram_used_gb = Some(used_gb);
            s.ram_pct = Some(pct.clamp(0, 100));
        }
    }

    // ETA estimate
    if s.status == "Full" || s.level == Some(100) {
        s.eta_text = "Battery Full".to_string();
    } else if let (Some(cc), Some(ma), Some(lvl)) = (s.charge_counter_mah, s.current_ma, s.level) {
        if ma > 50 && lvl < 100 && lvl > 0 {
            let est_full = (cc as f64 / (lvl as f64 / 100.0)).round();
            let rem_mah = (est_full - cc as f64).max(0.0);
            let mins = ((rem_mah / ma as f64) * 60.0).round() as i64;
            if mins > 0 && mins < 1440 {
                s.eta_text = format!("Est. {} h {} m to full", mins / 60, mins % 60);
            }
        } else if ma < -50 && cc > 0 {
            let mins = ((cc as f64 / ma.abs() as f64) * 60.0).round() as i64;
            if mins > 0 && mins < 10_000 {
                s.eta_text = format!("Est. {} h {} m left", mins / 60, mins % 60);
            }
        }
    }

    (s, cur_cpu)
}

pub fn parse_dumpstate_archive_or_file(
    path: &Path,
    phone_name_reference: Option<&str>,
) -> Result<Telemetry, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mut combined = String::new();

    if ext == "zip" {
        let file = File::open(path).map_err(|e| format!("Cannot open zip: {}", e))?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip: {}", e))?;
        let mut target_idx = None;
        for i in 0..archive.len() {
            if let Ok(entry) = archive.by_index(i) {
                let n = entry.name().to_lowercase();
                if (n.contains("dumpstate") || n.contains("bugreport")) && n.ends_with(".txt") {
                    target_idx = Some(i);
                    break;
                }
            }
        }
        let idx = target_idx.ok_or_else(|| "No dumpstate/bugreport .txt found in archive.".to_string())?;
        let entry = archive.by_index(idx).map_err(|e| e.to_string())?;
        let reader = BufReader::new(entry);
        for line in reader.lines().map_while(Result::ok) {
            let l = line.trim();
            if l.starts_with('[')
                || l.starts_with("MemTotal:")
                || l.contains("mSavedBattery")
                || l.starts_with("level:")
                || l.starts_with("status:")
                || l.starts_with("voltage:")
                || l.starts_with("temperature:")
                || l.starts_with("technology:")
                || l.starts_with("charge counter:")
                || l.starts_with("AC powered:")
                || l.starts_with("USB powered:")
                || l.starts_with("Wireless powered:")
            {
                combined.push_str(l);
                combined.push('\n');
            }
        }
    } else {
        let raw = fs::read_to_string(path).map_err(|e| format!("Cannot read file: {}", e))?;
        combined = raw;
    }

    let mut t = parse_fast_adb_dump(&combined, "", phone_name_reference);
    t.scan_mode = "Local Archive".to_string();
    t.data_source = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Local Archive")
        .to_string();
    Ok(t)
}

pub fn format_diagnostic_report(user_label: &str, phone_name: &str, t: &Telemetry) -> String {
    let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let model = t.marketing_name.as_deref().unwrap_or(phone_name);
    let hw = t.model_number.as_deref().unwrap_or("-");
    let fw = t.firmware_version.as_deref().unwrap_or("-");
    let serial = t.meid_or_serial.as_deref().unwrap_or("-");
    let (grade, _) = grade_battery_health(t.battery_asoc);
    let soh = t
        .battery_asoc
        .map(|v| format!("{}% ({})", v, grade))
        .unwrap_or_else(|| "N/A".to_string());
    let cycles = t
        .battery_cycles
        .map(|c| format!("{}", c))
        .unwrap_or_else(|| "N/A".to_string());
    let level = t
        .battery_current_level
        .map(|l| format!("{}%", l))
        .unwrap_or_else(|| "N/A".to_string());
    let storage = t.storage_summary.as_deref().unwrap_or("N/A");
    let screen = t.screen_model.as_deref().unwrap_or(hw);

    let lines = [
        format!("SB-READER {} DIAGNOSTIC REPORT", APP_VERSION),
        format_row("Date", &now),
        format_row("Label", user_label),
        format_row("Scan Mode", &t.scan_mode),
        format_row("Model", model),
        format_row("Model Code", hw),
        format_row("Screen", screen),
        format_row("Firmware", fw),
        format_row("Serial", serial),
        format_row("Battery Health", &soh),
        format_row("Charge Cycles", &cycles),
        format_row("Current Level", &level),
        format_row("First Use", t.battery_first_use.as_deref().unwrap_or("N/A")),
        format_row("Storage", storage),
    ];
    lines.join("\n")
}

pub fn append_csv_master_log(csv_path: &Path, user_label: &str, t: &Telemetry) -> Result<(), String> {
    if let Some(parent) = csv_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let needs_header = !csv_path.exists() || fs::metadata(csv_path).map(|m| m.len() == 0).unwrap_or(true);
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(csv_path)
        .map_err(|e| e.to_string())?;

    if needs_header {
        writeln!(
            file,
            "Date,User,Brand,Scan_Mode,Device_Model,Model_Code,Firmware,Serial_Number,Battery_Health_Pct,Battery_Grade,Capacity_mAh,Design_mAh,Charge_Cycles,Current_Level_Pct,First_Use_Date,Storage_Tier,Storage_Used_GB,Storage_Free_GB,Source"
        )
        .map_err(|e| e.to_string())?;
    }

    let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let (grade, _) = grade_battery_health(t.battery_asoc);
    let esc = |s: &str| {
        // A cell starting with = + @ runs as a formula in Excel; keep labels as text
        let s = if s.starts_with(['=', '+', '@']) { format!("'{}", s) } else { s.to_string() };
        let s = s.as_str();
        if s.contains(',') || s.contains('"') || s.contains('\n') {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    };

    let row = [
        esc(&now),
        esc(user_label),
        esc(&t.device_brand),
        esc(&t.scan_mode),
        esc(t.marketing_name.as_deref().unwrap_or("")),
        esc(t.model_number.as_deref().unwrap_or("")),
        esc(t.firmware_version.as_deref().unwrap_or("")),
        esc(t.meid_or_serial.as_deref().unwrap_or("")),
        t.battery_asoc.map(|v| v.to_string()).unwrap_or_default(),
        esc(grade),
        t.battery_capacity_mah.map(|v| v.to_string()).unwrap_or_default(),
        t.battery_design_mah.map(|v| v.to_string()).unwrap_or_default(),
        t.battery_cycles.map(|v| v.to_string()).unwrap_or_default(),
        t.battery_current_level.map(|v| v.to_string()).unwrap_or_default(),
        esc(t.battery_first_use.as_deref().unwrap_or("")),
        esc(t.storage_summary.as_deref().unwrap_or("")),
        t.storage_used_gb.map(|v| v.to_string()).unwrap_or_default(),
        t.storage_free_gb.map(|v| v.to_string()).unwrap_or_default(),
        esc(&t.data_source),
    ]
    .join(",");

    writeln!(file, "{}", row).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Samsung reports -1 when it has no value. That must never read as 1%.
    #[test]
    fn minus_one_means_not_available() {
        let dump = "\
  level: -1
  Charge counter: -1
  mSavedBatteryAsoc: [-1]
  mSavedBatteryUsage: [-1]
";
        let t = parse_fast_adb_dump(dump, "SER", None);
        assert_eq!(t.battery_asoc, None);
        assert_eq!(t.battery_cycles, None);
        assert_eq!(t.battery_current_level, None);
        assert_eq!(t.battery_charge_counter_mah, None);
        let report = format_diagnostic_report("", "Phone", &t);
        assert!(!report.contains("REPLACE") && !report.contains("1%"), "{}", report);
        let csv = std::env::temp_dir().join(format!("sbr_minus_one_{}.csv", std::process::id()));
        append_csv_master_log(&csv, "", &t).unwrap();
        let text = std::fs::read_to_string(&csv).unwrap();
        std::fs::remove_file(&csv).unwrap();
        let row: Vec<&str> = text.lines().last().unwrap().split(',').collect();
        for col in [8, 12, 13] {
            assert!(matches!(row[col], "" | "N/A"), "column {}: {}", col, text); // health, cycles, level
        }
        assert!(!text.contains("REPLACE"), "{}", text);
        let (live, _) = parse_live_telemetry_dump("level: -1\nCharge counter: -1\n", None);
        assert_eq!((live.level, live.charge_counter_mah), (None, None));
        assert_eq!(first_uint("bms-1: 42"), Some(1)); // a hyphen inside a name is not a minus sign
    }

    #[test]
    fn date_formats() {
        assert_eq!(format_epoch_or_date(" [20250201]").as_deref(), Some("2025-02-01"));
        assert_eq!(format_epoch_or_date("20250201").as_deref(), Some("2025-02-01"));
        assert_eq!(format_epoch_or_date("[0]"), None);
        assert_eq!(format_epoch_or_date(""), None);
    }

    // Trimmed from a real Galaxy S25+ (SM-S936U, One UI 9) `dumpsys battery`
    #[test]
    fn samsung_s25_first_use_and_cycles() {
        let dump = "\
[ro.product.manufacturer]: [samsung]
[ro.product.model]: [SM-S936U]
Current Battery Service state:
  status: 3
  level: 84
LLB MAN: 20250109
  battery FirstUseDate: [20250201]
  mSavedBatteryAsoc: [98]
  mSavedBatteryUsage: [49036]
";
        let t = parse_fast_adb_dump(dump, "SER", None);
        assert_eq!(t.battery_first_use.as_deref(), Some("2025-02-01"));
        assert_eq!(t.battery_cycles, Some(490.36));
        assert_eq!(t.battery_asoc, Some(98));
        assert_eq!(t.device_brand, "samsung");
    }

    // Pixel: no Samsung keys; health comes from charge_full / charge_full_design,
    // cycles from sysfs, and current_now is in microamps.
    #[test]
    fn pixel_health_from_capacity_and_microamp_current() {
        let dump = "\
[ro.product.manufacturer]: [Google]
[ro.product.model]: [Pixel 8]
[ro.product.device]: [shiba]
[ro.build.id]: [BP1A.250505.005]
[ro.build.version.release]: [16]
[ro.build.version.security_patch]: [2025-11-05]
MemTotal:        7834280 kB
Current Battery Service state:
  AC powered: false
  USB powered: true
  status: 5
  level: 100
  voltage: 4402
  temperature: 285
  technology: Li-ion
  charge counter: 4300000
/sys/class/power_supply/battery/charge_full: 4300000
/sys/class/power_supply/battery/charge_full_design: 4575000
/sys/class/power_supply/battery/cycle_count: 123
/sys/class/power_supply/battery/current_now: 8000
STAT_STORAGE 31250000 15625000 4096
";
        let t = parse_fast_adb_dump(dump, "PX", None);
        assert_eq!(t.device_brand, "pixel");
        assert_eq!(t.battery_capacity_mah, Some(4300));
        assert_eq!(t.battery_design_mah, Some(4575));
        assert_eq!(t.battery_asoc, Some(94)); // 4300 / 4575 = 93.99%
        assert_eq!(t.battery_cycles, Some(123.0));
        assert_eq!(t.battery_current_ma, Some(8)); // 8000 uA, not 8000 mA
        assert_eq!(t.battery_voltage_v, Some(4.402));
        assert_eq!(t.battery_temp_c, Some(28.5));
        assert_eq!(t.battery_status.as_deref(), Some("Full"));
        assert_eq!(t.power_source.as_deref(), Some("USB"));
        assert_eq!(t.ram_total_gb.as_deref(), Some("8 GB"));
        assert_eq!(t.storage_used_pct, Some(50));
        assert_eq!(t.storage_free_gb, Some(64.0));
        assert_eq!(t.android_version.as_deref(), Some("16"));
        assert_eq!(t.meid_or_serial.as_deref(), Some("PX"));
    }

    // Samsung sysfs current_now is in mA and must stay mA
    #[test]
    fn samsung_current_now_is_milliamps() {
        let dump = "\
[ro.product.manufacturer]: [samsung]
[ro.product.model]: [SM-S936U]
  status: 2
  level: 79
  voltage: 4125
/sys/class/power_supply/battery/current_now: 779
";
        let t = parse_fast_adb_dump(dump, "S", None);
        assert_eq!(t.battery_current_ma, Some(779));
        assert_eq!(t.battery_status.as_deref(), Some("Charging"));
    }

    // A generic phone that shares almost nothing must parse without panics or guesses
    #[test]
    fn generic_android_missing_fields_stay_empty() {
        let dump = "\
[ro.product.manufacturer]: [Nothing]
[ro.product.model]: [A065]
  level: 55
  status: 3
/sys/class/power_supply/battery/charge_full_design: 0
STAT_STORAGE 0 0 4096
";
        let t = parse_fast_adb_dump(dump, "", None);
        assert_eq!(t.device_brand, "android");
        assert_eq!(t.battery_asoc, None);
        assert_eq!(t.battery_cycles, None);
        assert_eq!(t.battery_first_use, None);
        assert_eq!(t.battery_design_mah, None); // 0 is not a capacity
        assert_eq!(t.battery_temp_c, None);
        assert_eq!(t.battery_current_ma, None);
        assert_eq!(t.storage_used_pct, None); // zero blocks: no divide by zero
        let report = format_diagnostic_report("Bench 1", "Phone", &t);
        assert!(report.contains("N/A"));
        assert!(!report.contains("NaN") && !report.contains("inf"));
    }

    #[test]
    fn cold_and_hot_temperatures_are_tenths() {
        let t = parse_fast_adb_dump("  temperature: 85\n", "", None);
        assert_eq!(t.battery_temp_c, Some(8.5));
        let t = parse_fast_adb_dump("  temperature: -50\n", "", None);
        assert_eq!(t.battery_temp_c, Some(-5.0));
        let t = parse_fast_adb_dump("  temperature: 412\n", "", None);
        assert_eq!(t.battery_temp_c, Some(41.2));
        let t = parse_fast_adb_dump("  temperature: 9999\n", "", None);
        assert_eq!(t.battery_temp_c, None); // sensor garbage is dropped
        let (s, _) = parse_live_telemetry_dump("SYS_temp:73\nSYS_voltage_now:4100000\n", None);
        assert_eq!(s.temp_c, Some(7.3));
    }

    #[test]
    fn live_sample_power_eta_cpu_ram() {
        let raw = "\
  USB powered: true
  status: 2
  level: 50
  voltage: 4000
  temperature: 300
  charge counter: 2400000
  batteryCurrentMicroamps: 1200000
cpu  100 0 100 700 100 0 0 0 0 0
MemTotal:        8388608 kB
MemAvailable:    2097152 kB
";
        let prev = Some((700u64, 900u64)); // idle 700, total 900
        let (s, cur) = parse_live_telemetry_dump(raw, prev);
        assert_eq!(s.current_ma, Some(1200));
        assert_eq!(s.power_w, Some(4.8)); // 4.0 V x 1.2 A
        assert_eq!(s.voltage_v, Some(4.0));
        assert_eq!(s.temp_c, Some(30.0));
        assert_eq!(s.charge_counter_mah, Some(2400));
        // 2400 mAh at 50% -> 2400 mAh left at 1200 mA = 2 h
        assert_eq!(s.eta_text, "Est. 2 h 0 m to full");
        assert_eq!(cur, Some((800, 1000)));
        // delta total 100, delta idle 100 -> 0% busy
        assert_eq!(s.cpu_pct, Some(0));
        assert_eq!(s.ram_total_gb, Some(8.0));
        assert_eq!(s.ram_used_gb, Some(6.0));
        assert_eq!(s.ram_pct, Some(75));
        assert_eq!(s.power_source, "USB");
    }

    #[test]
    fn live_sample_discharging_and_zero_divisors() {
        let raw = "\
  status: 3
  level: 40
  voltage: 3800
  charge counter: 1600000
  batteryCurrentMicroamps: 400000
cpu  1 0 1 1 0 0 0 0 0 0
MemTotal:        0 kB
MemAvailable:    0 kB
";
        // Same CPU counters as before: no time passed, so no CPU %
        let (s, _) = parse_live_telemetry_dump(raw, Some((1, 3)));
        assert_eq!(s.current_ma, Some(-400)); // discharging is always negative
        assert_eq!(s.power_w, Some(-1.52));
        assert_eq!(s.eta_text, "Est. 4 h 0 m left");
        assert_eq!(s.cpu_pct, None);
        assert_eq!(s.ram_pct, None);
    }

    #[test]
    fn live_sample_from_binder_parcel() {
        // service call batteryproperties: status 0, present 1, value -350000 uA
        let raw = "\
  status: 3
  level: 60
  voltage: 3900
__PARCEL_NOW__
Result: Parcel(00000000 00000000 00000001 fffaa8d0 ffffffff '................')
__PARCEL_END__
";
        let (s, _) = parse_live_telemetry_dump(raw, None);
        assert_eq!(s.current_ma, Some(-350));
        assert!(s.raw_is_ua);
    }

    #[test]
    fn empty_live_dump_is_harmless() {
        let (s, cur) = parse_live_telemetry_dump("", None);
        assert_eq!(s.level, None);
        assert_eq!(s.current_ma, None);
        assert_eq!(s.power_w, None);
        assert_eq!(s.eta_text, "-");
        assert_eq!(cur, None);
    }

    #[test]
    fn csv_quotes_commas_and_formulas() {
        let dir = std::env::temp_dir().join(format!("sbr_csv_test_{}", std::process::id()));
        let csv = dir.join("log.csv");
        let t = Telemetry { marketing_name: Some("Galaxy S25+".into()), battery_asoc: Some(98), ..Default::default() };
        append_csv_master_log(&csv, "=HYPERLINK(\"x\")", &t).unwrap();
        append_csv_master_log(&csv, "Bench 3, \"rush\"", &t).unwrap();
        let out = fs::read_to_string(&csv).unwrap();
        let _ = fs::remove_dir_all(&dir);
        let rows: Vec<&str> = out.lines().collect();
        assert_eq!(rows.len(), 3); // header written once
        assert!(rows[1].contains("\"'=HYPERLINK(\"\"x\"\")\""), "{}", rows[1]);
        assert!(rows[2].contains("\"Bench 3, \"\"rush\"\"\""), "{}", rows[2]);
    }
}
