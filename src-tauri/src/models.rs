use regex::Regex;
use std::sync::OnceLock;

pub fn lookup_offline_samsung(base4: &str) -> Option<&'static str> {
    match base4 {
        "A055" => Some("Galaxy A05"),
        "A065" => Some("Galaxy A06"),
        "A135" => Some("Galaxy A13"),
        "A136" => Some("Galaxy A13 5G"),
        "A145" => Some("Galaxy A14"),
        "A146" => Some("Galaxy A14 5G"),
        "A155" => Some("Galaxy A15"),
        "A156" => Some("Galaxy A15 5G"),
        "A165" => Some("Galaxy A16"),
        "A166" => Some("Galaxy A16 5G"),
        "A235" => Some("Galaxy A23"),
        "A236" => Some("Galaxy A23 5G"),
        "A256" => Some("Galaxy A25 5G"),
        "A266" => Some("Galaxy A26 5G"),
        "A326" => Some("Galaxy A32 5G"),
        "A336" => Some("Galaxy A33 5G"),
        "A346" => Some("Galaxy A34 5G"),
        "A356" => Some("Galaxy A35 5G"),
        "A366" => Some("Galaxy A36 5G"),
        "A515" => Some("Galaxy A51"),
        "A526" => Some("Galaxy A52 5G"),
        "A536" => Some("Galaxy A53 5G"),
        "A546" => Some("Galaxy A54 5G"),
        "A556" => Some("Galaxy A55 5G"),
        "A566" => Some("Galaxy A56 5G"),
        "A715" => Some("Galaxy A71"),
        "A725" => Some("Galaxy A72"),
        "A736" => Some("Galaxy A73 5G"),
        "G930" => Some("Galaxy S7"),
        "G935" => Some("Galaxy S7 edge"),
        "G950" => Some("Galaxy S8"),
        "G955" => Some("Galaxy S8+"),
        "G960" => Some("Galaxy S9"),
        "G965" => Some("Galaxy S9+"),
        "G970" => Some("Galaxy S10e"),
        "G973" => Some("Galaxy S10"),
        "G975" => Some("Galaxy S10+"),
        "G977" => Some("Galaxy S10 5G"),
        "G780" => Some("Galaxy S20 FE"),
        "G781" => Some("Galaxy S20 FE 5G"),
        "G980" => Some("Galaxy S20"),
        "G981" => Some("Galaxy S20 5G"),
        "G985" => Some("Galaxy S20+"),
        "G986" => Some("Galaxy S20+ 5G"),
        "G988" => Some("Galaxy S20 Ultra 5G"),
        "G990" => Some("Galaxy S21 FE 5G"),
        "G991" => Some("Galaxy S21 5G"),
        "G996" => Some("Galaxy S21+ 5G"),
        "G998" => Some("Galaxy S21 Ultra 5G"),
        "N950" => Some("Galaxy Note8"),
        "N960" => Some("Galaxy Note9"),
        "N970" => Some("Galaxy Note10"),
        "N971" => Some("Galaxy Note10 5G"),
        "N975" => Some("Galaxy Note10+"),
        "N976" => Some("Galaxy Note10+ 5G"),
        "N980" => Some("Galaxy Note20"),
        "N981" => Some("Galaxy Note20 5G"),
        "N985" => Some("Galaxy Note20 Ultra"),
        "N986" => Some("Galaxy Note20 Ultra 5G"),
        "S901" => Some("Galaxy S22"),
        "S906" => Some("Galaxy S22+"),
        "S908" => Some("Galaxy S22 Ultra"),
        "S911" => Some("Galaxy S23"),
        "S916" => Some("Galaxy S23+"),
        "S918" => Some("Galaxy S23 Ultra"),
        "S711" => Some("Galaxy S23 FE"),
        "S921" => Some("Galaxy S24"),
        "S926" => Some("Galaxy S24+"),
        "S928" => Some("Galaxy S24 Ultra"),
        "S721" => Some("Galaxy S24 FE"),
        "S931" => Some("Galaxy S25"),
        "S936" => Some("Galaxy S25+"),
        "S937" => Some("Galaxy S25 Edge"),
        "S938" => Some("Galaxy S25 Ultra"),
        "S731" => Some("Galaxy S25 FE"),
        "F916" => Some("Galaxy Z Fold2"),
        "F926" => Some("Galaxy Z Fold3"),
        "F936" => Some("Galaxy Z Fold4"),
        "F946" => Some("Galaxy Z Fold5"),
        "F956" => Some("Galaxy Z Fold6"),
        "F966" => Some("Galaxy Z Fold7"),
        "F700" => Some("Galaxy Z Flip"),
        "F707" => Some("Galaxy Z Flip 5G"),
        "F711" => Some("Galaxy Z Flip3"),
        "F721" => Some("Galaxy Z Flip4"),
        "F731" => Some("Galaxy Z Flip5"),
        "F741" => Some("Galaxy Z Flip6"),
        "F751" => Some("Galaxy Z Flip7"),
        _ => None,
    }
}

pub fn lookup_pixel_codename(codename: &str) -> Option<&'static str> {
    match codename.trim().to_lowercase().as_str() {
        "sunfish" => Some("Pixel 4a"),
        "bramble" => Some("Pixel 4a (5G)"),
        "redfin" => Some("Pixel 5"),
        "barbet" => Some("Pixel 5a"),
        "oriole" => Some("Pixel 6"),
        "raven" => Some("Pixel 6 Pro"),
        "bluejay" => Some("Pixel 6a"),
        "panther" => Some("Pixel 7"),
        "cheetah" => Some("Pixel 7 Pro"),
        "lynx" => Some("Pixel 7a"),
        "felix" => Some("Pixel Fold"),
        "shiba" => Some("Pixel 8"),
        "husky" => Some("Pixel 8 Pro"),
        "akita" => Some("Pixel 8a"),
        "tokay" => Some("Pixel 9"),
        "caiman" => Some("Pixel 9 Pro"),
        "komodo" => Some("Pixel 9 Pro XL"),
        "comet" => Some("Pixel 9 Pro Fold"),
        "tegu" => Some("Pixel 9a"),
        "frankel" => Some("Pixel 10"),
        "blazer" => Some("Pixel 10 Pro"),
        "mustang" => Some("Pixel 10 Pro XL"),
        "rango" => Some("Pixel 10 Pro Fold"),
        _ => None,
    }
}

pub fn resolve_marketing_name(
    model_code: Option<&str>,
    log_market_name: Option<&str>,
    device_codename: Option<&str>,
) -> Option<String> {
    static RE_STRIP_BRAND: OnceLock<Regex> = OnceLock::new();
    let re_strip = RE_STRIP_BRAND.get_or_init(|| Regex::new(r"(?i)^(?:Samsung|Google)\s+").unwrap());

    if let Some(mkt) = log_market_name {
        let cleaned = re_strip.replace(mkt.trim(), "").to_string();
        if !cleaned.is_empty() {
            return Some(cleaned);
        }
    }

    if let Some(mc) = model_code {
        if mc.to_lowercase().contains("pixel") {
            let cleaned = re_strip.replace(mc.trim(), "").to_string();
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
    }

    if let Some(code) = device_codename {
        if let Some(px) = lookup_pixel_codename(code) {
            return Some(px.to_string());
        }
    }

    if let Some(mc) = model_code {
        let norm = mc.trim().to_uppercase().replace(' ', "-");
        let stripped = norm.strip_prefix("SM-").unwrap_or(&norm);
        // get(), not [..4]: a model name in another script would stop the app
        if let Some(found) = stripped.get(..4).and_then(lookup_offline_samsung) {
            return Some(found.to_string());
        }
    }

    None
}

pub fn extract_screen_model(
    model_number: Option<&str>,
    marketing_name: Option<&str>,
    brand: &str,
) -> Option<String> {
    static RE_SM: OnceLock<Regex> = OnceLock::new();
    let re_sm = RE_SM.get_or_init(|| Regex::new(r"(?i)^SM-([A-Z]\d{3})([A-Z0-9/]*)$").unwrap());

    let raw_model = model_number.unwrap_or("").trim().to_uppercase().replace(' ', "-");
    if brand == "samsung" || raw_model.starts_with("SM-") {
        if let Some(caps) = re_sm.captures(&raw_model) {
            let base = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            let suffix = caps.get(2).map(|m| m.as_str()).unwrap_or("");
            let region = if matches!(suffix, "U" | "U1" | "W" | "VL") {
                "U/W"
            } else if suffix.starts_with("B/") || suffix == "B" {
                "B"
            } else if suffix.starts_with("F/") || suffix == "F" {
                "F"
            } else if suffix.starts_with("N") {
                "N"
            } else if suffix.starts_with("0") {
                "0"
            } else {
                suffix
            };
            return Some(format!("SM-{}{}", base, region));
        }
        if !raw_model.is_empty() {
            return Some(raw_model);
        }
    }

    if brand == "pixel" {
        let mkt = marketing_name.unwrap_or("").trim();
        if !mkt.is_empty() && !raw_model.is_empty() && mkt.to_uppercase() != raw_model {
            return Some(format!("{} ({})", mkt, raw_model));
        }
        if !mkt.is_empty() {
            return Some(mkt.to_string());
        }
    }

    if !raw_model.is_empty() {
        Some(raw_model)
    } else {
        marketing_name.map(|s| s.to_string())
    }
}

pub fn sanitize_filename(name: &str) -> String {
    static RE_BAD: OnceLock<Regex> = OnceLock::new();
    let re = RE_BAD.get_or_init(|| Regex::new(r#"[^A-Za-z0-9._-]+"#).unwrap());
    // Capped so label + model + folder stay well under the Windows 260-character path limit;
    // trailing dots are stripped because Windows silently drops them from file names.
    let cleaned: String = re.replace_all(name.trim(), "_").chars().take(48).collect();
    let cleaned = cleaned.trim_matches(|c| c == '_' || c == '.').to_string();
    if cleaned.is_empty() {
        "Unknown".to_string()
    } else {
        cleaned
    }
}

pub fn extract_owner_from_phone_name(phone_name: &str) -> Option<String> {
    static RE_EN: OnceLock<Regex> = OnceLock::new();
    let re_en = RE_EN.get_or_init(|| Regex::new(r"^\s*([A-Za-z][A-Za-z0-9_-]{1,24})['’]s\s+").unwrap());
    if let Some(caps) = re_en.captures(phone_name) {
        return Some(caps[1].to_string());
    }
    None
}

pub fn infer_user_label(phone_name: &str, explicit_input: &str) -> String {
    let trimmed = explicit_input.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    if let Some(owner) = extract_owner_from_phone_name(phone_name) {
        return owner;
    }
    "Default".to_string()
}

pub fn format_storage_tier(total_gb: f64) -> String {
    let tiers = [16.0, 32.0, 64.0, 128.0, 256.0, 512.0, 1024.0, 2048.0];
    for t in tiers {
        if total_gb <= t * 1.05 {
            if t >= 1024.0 {
                return format!("{} TB", (t / 1024.0) as i32);
            }
            return format!("{} GB", t as i32);
        }
    }
    format!("{} GB", total_gb.round() as i64)
}

/// Memory size as sold. Phones report less than that, because part of it is
/// set aside at startup: a 12 GB phone says 10.8.
pub fn format_ram(kb: i64) -> String {
    let gb = kb as f64 / (1024.0 * 1024.0);
    let sold = [1, 2, 3, 4, 6, 8, 10, 12, 16, 18, 24, 32];
    let size = sold.into_iter().find(|s| gb <= *s as f64).unwrap_or(gb.ceil() as i64);
    format!("{} GB", size)
}

pub fn grade_battery_health(asoc: Option<i64>) -> (&'static str, &'static str) {
    match asoc {
        Some(v) if v >= 95 => ("EXCELLENT", "ok"),
        Some(v) if v >= 85 => ("NORMAL", "ok"),
        Some(v) if v >= 80 => ("FAIR", "warn"),
        Some(_) => ("REPLACE", "bad"),
        None => ("UNVERIFIED", ""),
    }
}

pub fn format_row(label: &str, value: &str) -> String {
    format!("{:<24}: {}", label, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_and_storage_are_shown_as_sold() {
        for (kb, want) in [(11_330_000, "12 GB"), (15_600_000, "16 GB"), (7_834_280, "8 GB"), (3_700_000, "4 GB")] {
            assert_eq!(format_ram(kb), want);
        }
        assert_eq!(format_storage_tier(16.0), "16 GB"); // iPhone 6
        assert_eq!(format_storage_tier(24.5), "32 GB");
        assert_eq!(format_storage_tier(110.0), "128 GB");
    }

    #[test]
    fn model_names_in_any_script_are_safe() {
        assert_eq!(resolve_marketing_name(Some("\u{5c0f}\u{7c73}14"), None, None), None);
        assert_eq!(resolve_marketing_name(Some("SM-\u{d55c}\u{ae00}"), None, None), None);
        assert_eq!(resolve_marketing_name(Some("SM-S936U"), None, None).as_deref(), Some("Galaxy S25+"));
    }

    #[test]
    fn filenames_are_safe_and_short() {
        assert_eq!(sanitize_filename("Bench 3 / J. Doe \"rush\""), "Bench_3_J._Doe_rush");
        assert_eq!(sanitize_filename("   "), "Unknown");
        assert_eq!(sanitize_filename("..."), "Unknown");
        assert_eq!(sanitize_filename("label."), "label");
        assert!(sanitize_filename(&"x".repeat(500)).len() <= 48);
    }
}
