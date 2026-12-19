//! Content of the one-page customer report (PDF). Only values the phone
//! reported are filled in; anything else stays `None` and is printed as
//! "Not reported by phone".

use crate::models::{grade_battery_health, sanitize_filename};
use crate::parser::Telemetry;
use crate::settings::APP_VERSION;
use chrono::{DateTime, Local, NaiveDate};
use serde::Serialize;
use std::path::PathBuf;

/// `infer_user_label` returns this when nobody typed a label.
const NO_LABEL: &str = "Default";
const MAX_LABEL_CHARS: usize = 80;

/// One finished scan, kept so a report can be saved later from Overview or Log.
#[derive(Debug, Clone)]
pub struct SavedScan {
    pub label: String,
    pub phone_name: String,
    pub parsed: Telemetry,
    pub scanned_at: DateTime<Local>,
    /// Folder that holds the TXT report of this scan.
    pub dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportRow {
    pub label: &'static str,
    /// None = the phone did not report it.
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CustomerReport {
    pub shop_name: Option<String>,
    pub device: Option<String>,
    pub health_pct: Option<i64>,
    pub grade: Option<&'static str>,
    pub grade_note: &'static str,
    pub phone_rows: Vec<ReportRow>,
    pub battery_rows: Vec<ReportRow>,
    pub app_version: &'static str,
}

/// Single line of printable text, or None when nothing is left.
pub fn clean_line(raw: &str, max_chars: usize) -> Option<String> {
    let text: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = line.chars().take(max_chars).collect();
    let cut = cut.trim_end();
    (!cut.is_empty()).then(|| cut.to_string())
}

fn customer_label(raw: &str) -> Option<String> {
    clean_line(raw, MAX_LABEL_CHARS).filter(|l| l != NO_LABEL)
}

/// 4755 -> "4,755"
fn thousands(v: i64) -> String {
    let digits = v.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if v < 0 {
        out.insert(0, '-');
    }
    out
}

/// Day first with the month spelled out, so no country reads it the wrong way round.
fn readable_date(raw: &str) -> String {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map(|d| d.format("%-d %b %Y").to_string())
        .unwrap_or_else(|_| raw.to_string())
}

fn grade_for(pct: Option<i64>) -> (Option<&'static str>, &'static str) {
    match grade_battery_health(pct).0 {
        "EXCELLENT" => (Some("Excellent"), "The battery holds close to its original charge."),
        "NORMAL" => (Some("Normal"), "Normal wear for a used phone. No action needed."),
        "FAIR" => (Some("Fair"), "Noticeable wear. Plan for a battery replacement."),
        "REPLACE" => (Some("Replace"), "The battery is worn. Replacement is recommended."),
        _ => (None, "The phone did not report a battery health value."),
    }
}

/// A log file that names no phone is filed under whichever phone is selected
/// in the app, so that name says nothing about the file.
fn device_name(scan: &SavedScan) -> Option<String> {
    let t = &scan.parsed;
    if is_log_file(t) && t.model_number.is_none() && t.device_codename.is_none() {
        return None;
    }
    clean_line(t.marketing_name.as_deref().unwrap_or(&scan.phone_name), MAX_LABEL_CHARS)
}

fn is_log_file(t: &Telemetry) -> bool {
    t.scan_mode == "Local Archive"
}

fn capacity_text(t: &Telemetry) -> Option<String> {
    match (t.battery_capacity_mah, t.battery_design_mah) {
        (Some(full), Some(design)) => {
            Some(format!("{} of {} mAh when new", thousands(full), thousands(design)))
        }
        (Some(full), None) => Some(format!("{} mAh", thousands(full))),
        // The design figure alone says nothing about this battery today
        _ => None,
    }
}

/// `label_override` is what the Label box shows now: people often type it
/// after the automatic scan. None keeps the label saved with the scan.
pub fn build_customer_report(
    scan: &SavedScan,
    label_override: Option<&str>,
    shop_name: &str,
) -> CustomerReport {
    let t = &scan.parsed;
    let device = device_name(scan);
    let (grade, grade_note) = grade_for(t.battery_asoc);

    let mut phone_rows = Vec::new();
    if let Some(l) = customer_label(label_override.unwrap_or(&scan.label)) {
        phone_rows.push(ReportRow { label: "Label", value: Some(l) });
    }
    phone_rows.push(ReportRow { label: "Phone model", value: device.clone() });
    phone_rows.push(ReportRow {
        label: "Model code",
        value: t.model_number.as_deref().and_then(|m| clean_line(m, MAX_LABEL_CHARS)),
    });
    // The time inside a log file is unknown, so do not call this the scan date
    phone_rows.push(ReportRow {
        label: if is_log_file(t) { "Log file read" } else { "Scan date" },
        value: Some(scan.scanned_at.format("%-d %b %Y, %H:%M").to_string()),
    });

    let mut battery_rows = vec![
        ReportRow {
            label: "Charge cycles",
            value: t.battery_cycles.map(|c| thousands(c.round() as i64)),
        },
        ReportRow { label: "Full charge capacity", value: capacity_text(t) },
        ReportRow {
            label: "First-use date",
            value: t.battery_first_use.as_deref().map(readable_date),
        },
    ];
    if let Some(lvl) = t.battery_current_level {
        let mah = t
            .battery_charge_counter_mah
            .map(|cc| format!(" ({} mAh)", thousands(cc)))
            .unwrap_or_default();
        battery_rows.push(ReportRow {
            label: "Charge level at scan",
            value: Some(format!("{}%{}", lvl, mah)),
        });
    }

    CustomerReport {
        shop_name: clean_line(shop_name, crate::settings::MAX_SHOP_NAME_CHARS),
        device,
        health_pct: t.battery_asoc,
        grade,
        grade_note,
        phone_rows,
        battery_rows,
        app_version: APP_VERSION,
    }
}

/// SB_Reader_<label>_<model>_<date>.pdf, next to the TXT report by default.
pub fn pdf_file_name(scan: &SavedScan, label_override: Option<&str>) -> String {
    let parts = [
        customer_label(label_override.unwrap_or(&scan.label)),
        device_name(scan),
    ];
    let mut name = "SB_Reader".to_string();
    for part in parts.into_iter().flatten() {
        let slug = sanitize_filename(&part);
        // "Unknown" = nothing usable in a file name (for example a Korean label)
        if slug != "Unknown" {
            name.push('_');
            name.push_str(&slug);
        }
    }
    format!("{}_{}.pdf", name, scan.scanned_at.format("%Y-%m-%d"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn scan(parsed: Telemetry) -> SavedScan {
        SavedScan {
            label: "Default".into(),
            phone_name: "Galaxy S25+".into(),
            parsed,
            scanned_at: Local.with_ymd_and_hms(2026, 3, 4, 15, 42, 0).unwrap(),
            dir: PathBuf::from("."),
        }
    }

    fn full_phone() -> Telemetry {
        Telemetry {
            scan_mode: "Fast ADB".into(),
            marketing_name: Some("Galaxy S25+".into()),
            model_number: Some("SM-S936U".into()),
            meid_or_serial: Some("TESTSERIAL123".into()),
            battery_asoc: Some(98),
            battery_cycles: Some(1490.59),
            battery_capacity_mah: Some(4755),
            battery_design_mah: Some(4900),
            battery_current_level: Some(49),
            battery_charge_counter_mah: Some(2310),
            battery_first_use: Some("2025-02-01".into()),
            ..Default::default()
        }
    }

    fn value<'a>(rows: &'a [ReportRow], label: &str) -> Option<&'a str> {
        rows.iter()
            .find(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
            .value
            .as_deref()
    }

    #[test]
    fn full_report_has_every_field() {
        let r = build_customer_report(&scan(full_phone()), Some(" Ticket 1042 "), " Bench & Co ");
        assert_eq!(r.shop_name.as_deref(), Some("Bench & Co"));
        assert_eq!(r.device.as_deref(), Some("Galaxy S25+"));
        assert_eq!((r.health_pct, r.grade), (Some(98), Some("Excellent")));
        assert_eq!(value(&r.phone_rows, "Label"), Some("Ticket 1042"));
        assert_eq!(value(&r.phone_rows, "Model code"), Some("SM-S936U"));
        assert_eq!(value(&r.phone_rows, "Scan date"), Some("4 Mar 2026, 15:42"));
        assert_eq!(value(&r.battery_rows, "Charge cycles"), Some("1,491"));
        assert_eq!(value(&r.battery_rows, "Full charge capacity"), Some("4,755 of 4,900 mAh when new"));
        assert_eq!(value(&r.battery_rows, "First-use date"), Some("1 Feb 2025"));
        assert_eq!(value(&r.battery_rows, "Charge level at scan"), Some("49% (2,310 mAh)"));
    }

    #[test]
    fn missing_fields_stay_missing() {
        let r = build_customer_report(&scan(Telemetry::default()), None, "  ");
        assert_eq!(r.shop_name, None);
        assert_eq!((r.health_pct, r.grade), (None, None));
        assert_eq!(value(&r.phone_rows, "Model code"), None);
        for label in ["Charge cycles", "Full charge capacity", "First-use date"] {
            assert_eq!(value(&r.battery_rows, label), None, "{label}");
        }
        // Optional rows are left out instead of printed empty
        assert!(!r.phone_rows.iter().any(|x| x.label == "Label"));
        assert!(!r.battery_rows.iter().any(|x| x.label == "Charge level at scan"));
    }

    // Samsung phones often report only the charge right now. That is not the
    // battery's full capacity and must not be printed as if it were.
    #[test]
    fn capacity_is_never_guessed() {
        let t = Telemetry {
            battery_charge_counter_mah: Some(2310),
            battery_current_level: Some(49),
            ..Default::default()
        };
        let r = build_customer_report(&scan(t), None, "");
        assert_eq!(value(&r.battery_rows, "Full charge capacity"), None);

        let t = Telemetry { battery_design_mah: Some(4900), ..Default::default() };
        let r = build_customer_report(&scan(t), None, "");
        assert_eq!(value(&r.battery_rows, "Full charge capacity"), None);
    }

    #[test]
    fn grades_follow_the_app() {
        for (pct, want) in [
            (100, "Excellent"), (95, "Excellent"), (94, "Normal"), (85, "Normal"),
            (84, "Fair"), (80, "Fair"), (79, "Replace"), (1, "Replace"),
        ] {
            assert_eq!(grade_for(Some(pct)).0, Some(want), "{pct}%");
        }
    }

    #[test]
    fn serial_number_is_never_on_the_report() {
        let s = scan(full_phone());
        let r = build_customer_report(&s, None, "Shop");
        assert!(!serde_json::to_string(&r).unwrap().contains("TESTSERIAL123"));
        assert!(!pdf_file_name(&s, None).contains("TESTSERIAL123"));
    }

    #[test]
    fn label_box_wins_over_the_saved_label() {
        let mut s = scan(full_phone());
        s.label = "Anna".into();
        let label = |o: Option<&str>| {
            build_customer_report(&s, o, "")
                .phone_rows
                .iter()
                .find(|r| r.label == "Label")
                .and_then(|r| r.value.clone())
        };
        assert_eq!(label(None).as_deref(), Some("Anna"));
        assert_eq!(label(Some("Ticket 7")).as_deref(), Some("Ticket 7"));
        assert_eq!(label(Some("")), None); // box was cleared
    }

    #[test]
    fn log_file_without_a_model_names_no_phone() {
        let t = Telemetry {
            scan_mode: "Local Archive".into(),
            marketing_name: Some("Galaxy S25+".into()), // the phone selected in the app
            ..Default::default()
        };
        let r = build_customer_report(&scan(t), None, "");
        assert_eq!(r.device, None);
        assert!(r.phone_rows.iter().any(|x| x.label == "Log file read"));
        assert!(!r.phone_rows.iter().any(|x| x.label == "Scan date"));
    }

    #[test]
    fn text_is_one_short_line() {
        assert_eq!(clean_line("a\r\n\tb  c", 80).as_deref(), Some("a b c"));
        assert_eq!(clean_line(&"x".repeat(500), 80).unwrap().chars().count(), 80);
        assert_eq!(clean_line(" \n ", 80), None);
    }

    #[test]
    fn file_names() {
        let s = scan(full_phone());
        assert_eq!(pdf_file_name(&s, None), "SB_Reader_Galaxy_S25_2026-03-04.pdf");
        assert_eq!(
            pdf_file_name(&s, Some("Job 7 / Ann")),
            "SB_Reader_Job_7_Ann_Galaxy_S25_2026-03-04.pdf"
        );
        assert_eq!(pdf_file_name(&s, Some("\u{ae40}")), "SB_Reader_Galaxy_S25_2026-03-04.pdf");
    }
}
