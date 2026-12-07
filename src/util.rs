//! Small helpers shared by the other modules. No external crates.

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since the Unix epoch, on the clock of the machine running the tool.
pub fn now_ms() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(_) => 0,
    }
}

/// Days since 1970-01-01 -> (year, month, day). Howard Hinnant's `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // day of era [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // year of era [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // day of year [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Format an epoch-millisecond timestamp as `YYYY-MM-DD HH:MM:SS` in UTC.
/// UTC on purpose: comparing a PC clock with the phone's clock is already imprecise
/// enough without mixing in timezones.
pub fn fmt_utc(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60
    )
}

/// Look an executable up in `PATH` (plus the usual Windows system dirs that WSL
/// interop usually already provides), returning the first hit.
pub fn which(name: &str) -> Option<String> {
    if name.contains('/') {
        return if std::path::Path::new(name).exists() {
            Some(name.to_string())
        } else {
            None
        };
    }
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in path.split(':') {
        if dir.is_empty() {
            continue;
        }
        let cand = format!("{dir}/{name}");
        if std::path::Path::new(&cand).exists() {
            return Some(cand);
        }
    }
    // Belt and braces: interop paths that are sometimes not on PATH.
    for dir in [
        "/mnt/c/Windows/System32",
        "/mnt/c/Windows",
    ] {
        let cand = format!("{dir}/{name}");
        if std::path::Path::new(&cand).exists() {
            return Some(cand);
        }
    }
    None
}

pub fn single_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_utc_known_instants() {
        assert_eq!(fmt_utc(0), "1970-01-01 00:00:00");
        assert_eq!(fmt_utc(1_700_000_000_000), "2023-11-14 22:13:20");
        // leap day
        assert_eq!(fmt_utc(1_709_296_800_000), "2024-03-01 12:40:00");
    }

    #[test]
    fn now_is_after_2020() {
        assert!(now_ms() > 1_583_020_800_000);
    }

    #[test]
    fn single_line_collapses_newlines() {
        assert_eq!(single_line(" a\r\nb\n"), "a b");
    }
}
