//! The phone link. Deliberately thin: every call is one short-lived `adb` invocation,
//! and the only ADB feature we use is `content query` on the device's SMS provider.

use std::process::{Command, Stdio};

use crate::log::Log;
use crate::sms::{self, Sms};
use crate::util;

#[derive(Debug)]
pub enum AdbError {
    /// The link to the phone is gone (no device, offline, unauthorized): retrying will not help.
    Lost(String),
    /// Something else went wrong; the caller may retry.
    Transient(String),
}

impl std::fmt::Display for AdbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AdbError::Lost(m) => write!(f, "phone link gone: {m}"),
            AdbError::Transient(m) => write!(f, "adb error: {m}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Adb {
    pub bin: String,
    pub serial: Option<String>,
}

/// One line of `adb devices -l`: which serial, and what adb thinks its state is
/// (`device`, `offline`, `unauthorized`, ...).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceLine {
    pub serial: String,
    pub state: String,
}

pub fn parse_devices(out: &str) -> Vec<DeviceLine> {
    let mut list = Vec::new();
    for line in out.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("List of devices") || line.starts_with('*') {
            continue;
        }
        let mut it = line.split_whitespace();
        let serial = it.next().unwrap_or("").to_string();
        let state = it.next().unwrap_or("unknown").to_string();
        if !serial.is_empty() {
            list.push(DeviceLine { serial, state });
        }
    }
    list
}

/// The phone link, as an armed session needs to know it: usable now, or not usable and
/// why. The waiting loop is driven by this, so an absent phone must be an answer rather
/// than an error.
#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    /// Usable right now: serial and state.
    Up(String),
    /// Not usable, phrased as something the operator can act on.
    Down(String),
}

pub fn link_explain(lines: &[DeviceLine], want: Option<&str>) -> Link {
    let usable = |d: &DeviceLine| d.state == "device";
    let others = |skip: Option<&str>| -> String {
        let seen: Vec<String> = lines
            .iter()
            .filter(|d| Some(d.serial.as_str()) != skip)
            .map(|d| format!("{} ({})", d.serial, d.state))
            .collect();
        if seen.is_empty() {
            "nothing else is attached".to_string()
        } else {
            format!("adb sees {}", seen.join(", "))
        }
    };
    if let Some(w) = want {
        return match lines.iter().find(|d| d.serial == w) {
            Some(d) if usable(d) => Link::Up(format!("{w} {}", d.state)),
            Some(d) => Link::Down(hint(d)),
            None => Link::Down(format!("no device named {w}: {}", others(None))),
        };
    }
    match lines.iter().find(|d| usable(d)) {
        Some(d) => Link::Up(format!("{} {}", d.serial, d.state)),
        None if lines.is_empty() => {
            Link::Down("no phone attached (is USB debugging approved?)".to_string())
        }
        None => Link::Down(hint(&lines[0])),
    }
}

/// A device that is attached but useless, phrased as something to do about it.
fn hint(d: &DeviceLine) -> String {
    match d.state.as_str() {
        "unauthorized" => format!(
            "{} is asking for USB debugging approval: tap Allow on the phone",
            d.serial
        ),
        "offline" => format!(
            "{} says it is offline: unplug and replug the cable, or `adb kill-server`",
            d.serial
        ),
        other => format!("{} is {other}", d.serial),
    }
}

/// `--adb` beats `OTP_ADB`, which beats whatever `adb.exe`/`adb` resolves to.
/// `adb.exe` first because this tool is meant to run inside WSL and reuse the
/// Windows ADB that already owns the USB connection (see ADR 0001).
pub fn resolve(explicit: Option<&str>, log: &Log) -> Result<Adb, String> {
    if let Some(p) = explicit {
        if util::which(p).is_some() {
            return Ok(Adb {
                bin: p.to_string(),
                serial: None,
            });
        }
        return Err(format!("adb not found: {p}"));
    }
    if let Ok(p) = std::env::var("OTP_ADB") {
        if util::which(&p).is_some() {
            return Ok(Adb {
                bin: p,
                serial: None,
            });
        }
        return Err(format!("OTP_ADB points at a missing adb: {p}"));
    }
    for cand in ["adb.exe", "adb"] {
        if let Some(found) = util::which(cand) {
            log.detail(&format!("adb: using {found}"));
            return Ok(Adb {
                bin: found,
                serial: None,
            });
        }
    }
    Err("no adb found (looked for adb.exe then adb). Install platform-tools on Windows, or set OTP_ADB.".to_string())
}

impl Adb {
    pub fn with_serial(mut self, serial: Option<&str>) -> Self {
        if let Some(s) = serial {
            self.serial = Some(s.to_string());
        }
        self
    }

    fn base(&self) -> Vec<String> {
        let mut a: Vec<String> = Vec::new();
        if let Some(s) = &self.serial {
            a.push("-s".to_string());
            a.push(s.clone());
        }
        a
    }

    /// Run one adb command, returning stdout (as UTF-8, lossy) plus stderr for diagnostics.
    fn run(&self, args: &[&str], log: &Log) -> Result<String, AdbError> {
        let mut argv = self.base();
        argv.extend(args.iter().map(|s| s.to_string()));
        log.dump(&format!("$ {} {}", self.bin, argv.join(" ")));
        let child = match Command::new(&self.bin)
            .args(&argv)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                return Err(AdbError::Lost(format!(
                    "cannot run {}: {e} (is Windows interop enabled?)",
                    self.bin
                )))
            }
        };
        let out = match child.wait_with_output() {
            Ok(o) => o,
            Err(e) => return Err(AdbError::Transient(format!("adb failed: {e}"))),
        };
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        log.dump(&format!("< stdout: {}", stdout.trim().replace('\n', " ⏎ ")));
        if !stderr.trim().is_empty() {
            log.dump(&format!("! stderr: {}", stderr.trim().replace('\n', " ⏎ ")));
        }
        let blob = format!("{stdout}\n{stderr}");
        if blob.contains("no devices")
            || blob.contains("device offline")
            || blob.contains("unauthorized")
            || blob.contains("protocol fault")
        {
            return Err(AdbError::Lost(util::single_line(&blob)));
        }
        if !out.status.success() || blob.contains("error:") {
            let said = util::single_line(&blob);
            let msg = if said.is_empty() {
                format!(
                    "{} exited with {} and said nothing (is it really adb?)",
                    self.bin, out.status
                )
            } else {
                said
            };
            return Err(AdbError::Transient(msg));
        }
        Ok(stdout)
    }

    /// `adb devices -l` -> one line per attached device.
    pub fn devices(&self, log: &Log) -> Result<Vec<String>, AdbError> {
        let out = self.run(&["devices", "-l"], log)?;
        Ok(parse_devices(&out)
            .into_iter()
            .map(|d| format!("{} {}", d.serial, d.state))
            .collect())
    }

    /// Is a usable phone on the link right now?
    ///
    /// `Ok(Some(what))` names the device we can talk to; `Ok(None)` says why we cannot,
    /// in words the operator can act on. This is what the waiting loop of an armed
    /// session asks, so it must never be fatal: an absent phone is an answer, not an error.
    pub fn link(&self, log: &Log) -> Result<Link, AdbError> {
        let out = match self.run(&["devices", "-l"], log) {
            Ok(o) => o,
            // Some adb builds answer `devices` with "error: no devices/emulators found"
            // on stderr. That is the state of the link, not a broken adb: the waiting loop
            // needs an answer it can act on, not an error.
            Err(AdbError::Lost(m)) => return Ok(Link::Down(util::single_line(&m))),
            Err(e) => return Err(e),
        };
        Ok(link_explain(&parse_devices(&out), self.serial.as_deref()))
    }

    /// Newest `limit` messages from the device SMS provider.
    ///
    /// Quoting is the delicate part: `adb shell` re-parses the string on the device, so
    /// the sort order keeps its own single quotes to survive that second parse.
    pub fn query_sms(&self, limit: usize, log: &Log) -> Result<Vec<Sms>, AdbError> {
        let cmd = format!(
            "content query --uri content://sms/ --projection _id:address:body:date --sort 'date DESC limit {limit}'"
        );
        match self.run(&["exec-out", cmd.as_str()], log) {
            Ok(out) => Ok(sms::parse_query_rows(&out)),
            Err(AdbError::Transient(msg))
                if msg.contains("near \"LIMIT\"") || msg.contains("syntax") =>
            {
                // Some builds refuse LIMIT inside the sort order; fall back to sorting only.
                log.detail("device rejected LIMIT in the sort order, retrying without it");
                let cmd2 = "content query --uri content://sms/ --projection _id:address:body:date --sort 'date DESC'";
                let out = self.run(&["exec-out", cmd2], log)?;
                let mut rows = sms::parse_query_rows(&out);
                rows.truncate(limit);
                Ok(rows)
            }
            Err(e) => Err(e),
        }
    }

    /// Human-readable reason why the SMS provider is not readable, if it is not.
    pub fn sms_health(&self, log: &Log) -> Result<usize, String> {
        match self.query_sms(1, log) {
            Ok(rows) => Ok(rows.len()),
            Err(AdbError::Lost(m)) => Err(format!("phone not reachable: {m}")),
            Err(AdbError::Transient(m)) => {
                if m.contains("Permission Denial")
                    || m.contains("SecurityException")
                    || m.contains("READ_SMS")
                {
                    Err("the device refused to share SMS with adb (permission denied). See README 'SMS access denied'.".to_string())
                } else {
                    Err(format!("sms query failed: {m}"))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_lines_carry_the_state() {
        let out = "List of devices attached\nRFCY415ZWPN device product:SM-S9210 model:SM-S9210\nemulator-5554 offline transport-id:2\n";
        let d = parse_devices(out);
        assert_eq!(d.len(), 2, "{d:?}");
        assert_eq!(d[0].serial, "RFCY415ZWPN");
        assert_eq!(d[0].state, "device");
        assert_eq!(d[1].state, "offline");
    }

    #[test]
    fn an_empty_link_says_so_usably() {
        assert_eq!(
            link_explain(&[], None),
            Link::Down("no phone attached (is USB debugging approved?)".to_string())
        );
    }

    #[test]
    fn an_unauthorized_phone_is_phrased_as_a_task() {
        let d = parse_devices("adb-serial unauthorized\n");
        let got = link_explain(&d, None);
        match got {
            Link::Down(why) => {
                assert!(why.contains("tap Allow on the phone"), "{why}");
            }
            other => panic!("expected Down, got {other:?}"),
        }
    }

    #[test]
    fn a_usable_phone_is_named() {
        let d = parse_devices("RFCY415ZWPN device product:x\n");
        assert_eq!(
            link_explain(&d, None),
            Link::Up("RFCY415ZWPN device".to_string())
        );
    }

    #[test]
    fn asking_for_one_serial_and_getting_another_explains_the_substitute() {
        let d = parse_devices("AAA device\nBBB unauthorized\n");
        let got = link_explain(&d, Some("ZZZ9"));
        match got {
            Link::Down(why) => {
                assert!(why.contains("no device named ZZZ9"), "{why}");
                assert!(why.contains("AAA (device)"), "{why}");
            }
            other => panic!("expected Down, got {other:?}"),
        }
    }

    #[test]
    fn the_wanted_serial_wins_over_another_usable_one() {
        let d = parse_devices("AAA device\nBBB device\n");
        assert_eq!(
            link_explain(&d, Some("BBB")),
            Link::Up("BBB device".to_string())
        );
    }
}
