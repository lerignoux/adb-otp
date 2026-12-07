//! otp-bridge — copy the sign-in code from an SMS on your Android phone to the clipboard,
//! so you can paste it into any browser window yourself. It never types, clicks or submits.

mod adb;
mod arm;
mod clipboard;
mod extract;
mod log;
mod sms;
mod source;
mod util;

use std::process::ExitCode;

use crate::adb::Adb;
use crate::log::Log;
use crate::source::{AdbSource, FixtureSource, MessageSource};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
otp-bridge — SMS sign-in code to clipboard (WSL + adb on Windows)

USAGE
  otp-bridge arm [options]        watch for new SMS and copy each sign-in code to the clipboard
  otp-bridge status               what it sees, in one line (device, last message, clipboard)
  otp-bridge doctor [options]     full health check: adb, device, SMS access, clipboard, extractor
  otp-bridge version | help

ARM OPTIONS
  --interval <sec>     poll every <sec> seconds (default 2)
  --limit <n>          how many newest messages to read per poll (default 5)
  --adb <path>         adb binary to use (default: OTP_ADB, else adb.exe, else adb)
  --serial <serial>    which device to talk to, if more than one is attached
  --clipboard <how>    auto (default) | clip | powershell | none
  --fixture <file>     read messages from a fixture file instead of a phone (testing)
  --once               single pass over the inbox, treating what is there as new (testing)
  --dry-run            log what would be copied, touch nothing
  -v, -vv              more detail: -v adds timestamps and skipped messages, -vv dumps raw output

LOG LINES
  otp from <sender> -- <code> code copied                       (default, and stdout only)
  sms from <sender> @ <YYYY-MM-DD HH:MM:SS UTC> -- <code> — code copied   (-v and up)
  dry runs say \"would copy (dry run)\" instead of \"code copied\".

BEHAVIOUR
  * Only messages that arrived after arming are ever copied.
  * A code is a maximal run of exactly six digits; two different codes in one message means
    nothing is copied (bail), the newest message wins when several arrive at once.
  * Logs go to stdout only: the code is printed, message bodies are not, nothing is written
    to disk, and the history ends when the terminal does.
  * Ctrl+C (or SIGTERM) stops it. Losing the phone is fatal, and says so.
";

struct Options {
    verbose: u8,
    adb: Option<String>,
    serial: Option<String>,
    interval: u64,
    limit: usize,
    clipboard: String,
    fixture: Option<String>,
    once: bool,
    dry_run: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            verbose: 0,
            adb: None,
            serial: None,
            interval: 2,
            limit: 5,
            clipboard: "auto".to_string(),
            fixture: None,
            once: false,
            dry_run: false,
        }
    }
}

fn fail<S: Into<String>>(msg: S) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, msg.into())
}

fn parse(argv: &[String]) -> Result<(String, Options), std::io::Error> {
    let mut cmd = String::new();
    let mut o = Options::default();
    let mut it = argv.iter().peekable();
    while let Some(a) = it.next() {
        let mut value_of = |flag: &str| -> Result<String, std::io::Error> {
            it.next()
                .cloned()
                .ok_or_else(|| fail(format!("{flag} needs a value")))
        };
        match a.as_str() {
            "arm" | "status" | "doctor" | "version" | "help" => {
                if !cmd.is_empty() {
                    return Err(fail(format!("two commands given: {cmd} and {a}")));
                }
                cmd = a.clone();
            }
            "-v" | "--verbose" => o.verbose = (o.verbose + 1).min(2),
            "-vv" => o.verbose = 2,
            "-h" | "--help" => cmd = "help".to_string(),
            "--version" | "-V" => cmd = "version".to_string(),
            "--interval" => {
                let v = value_of("--interval")?;
                o.interval = v
                    .trim_end_matches(|c| c == 's' || c == 'S')
                    .parse::<u64>()
                    .map_err(|_| fail(format!("--interval wants seconds, got {v}")))?;
            }
            "--limit" => o.limit = value_of("--limit")?
                .parse::<usize>()
                .map_err(|_| fail("--limit wants a number"))?,
            "--adb" => o.adb = Some(value_of("--adb")?),
            "--serial" => o.serial = Some(value_of("--serial")?),
            "--clipboard" => o.clipboard = value_of("--clipboard")?,
            "--fixture" => o.fixture = Some(value_of("--fixture")?),
            "--once" => o.once = true,
            "--dry-run" => o.dry_run = true,
            other => return Err(fail(format!("unknown argument: {other}"))),
        }
    }
    if cmd.is_empty() {
        cmd = "help".to_string();
    }
    if !matches!(o.clipboard.as_str(), "auto" | "clip" | "powershell" | "none") {
        return Err(fail("--clipboard wants auto, clip, powershell or none"));
    }
    if o.limit == 0 || o.limit > 200 {
        return Err(fail("--limit is between 1 and 200"));
    }
    Ok((cmd, o))
}

/// Build the message source for this run, plus the adb handle when one is in use.
fn make_source(o: &Options, log: &Log) -> Result<(Box<dyn MessageSource>, Option<Adb>), String> {
    if let Some(f) = &o.fixture {
        return Ok((Box::new(FixtureSource { path: f.clone() }), None));
    }
    let adb = adb::resolve(o.adb.as_deref(), log)?.with_serial(o.serial.as_deref());
    Ok((
        Box::new(AdbSource { adb: adb.clone(), limit: o.limit }),
        Some(adb),
    ))
}

fn cmd_arm(o: &Options, log: &Log) -> i32 {
    let (src, _) = match make_source(o, log) {
        Ok(v) => v,
        Err(e) => {
            log.error(&e);
            return arm::EXIT_USAGE_OR_SETUP;
        }
    };
    arm::run(
        src.as_ref(),
        &arm::ArmOptions {
            interval_ms: o.interval.saturating_mul(1000),
            once: o.once,
            dry_run: o.dry_run,
            clipboard: &o.clipboard,
        },
        log,
    )
}

fn cmd_status(o: &Options, log: &Log) -> i32 {
    let (src, adb) = match make_source(o, log) {
        Ok(v) => v,
        Err(e) => {
            log.error(&e);
            return arm::EXIT_USAGE_OR_SETUP;
        }
    };
    let clip = clipboard::resolve(&o.clipboard, log)
        .map(|b| format!("{b:?}"))
        .unwrap_or_else(|e| format!("unavailable ({e})"));
    let msgs = match src.poll(log) {
        Ok(m) => m,
        Err(e) => {
            log.error(&format!("{}: {e}", src.describe()));
            return arm::EXIT_PHONE_LOST;
        }
    };
    let newest = msgs
        .first()
        .map(|m| format!("#{} from {} @ {}", m.id, m.address, util::fmt_utc(m.date_ms)))
        .unwrap_or_else(|| "none".to_string());
    let device = adb
        .map(|a| a.serial.clone().unwrap_or_else(|| "first attached".to_string()))
        .unwrap_or_else(|| "fixture".to_string());
    log.plain(&format!(
        "source {} · device {} · {} message(s) read, newest {} · clipboard {}",
        src.describe(),
        device,
        msgs.len(),
        newest,
        clip
    ));
    arm::EXIT_OK
}

fn cmd_doctor(o: &Options, log: &Log) -> i32 {
    let mut ok = true;

    // 1. adb itself
    let adb = match adb::resolve(o.adb.as_deref(), log) {
        Ok(a) => {
            log.plain(&format!("PASS adb: {}", a.bin));
            a.with_serial(o.serial.as_deref())
        }
        Err(e) => {
            log.plain(&format!("FAIL adb: {e}"));
            return arm::EXIT_USAGE_OR_SETUP;
        }
    };

    // 2. the phone
    match adb.devices(log) {
        Ok(list) if list.is_empty() => {
            ok = false;
            log.plain("FAIL device: adb answers, but no device is attached (check USB debugging approval)");
        }
        Ok(list) => {
            for l in &list {
                log.plain(&format!("PASS device: {l}"));
            }
        }
        Err(e) => {
            ok = false;
            log.plain(&format!("FAIL device: {e}"));
        }
    }

    // 3. SMS access: the make-or-break question on newer Android.
    match adb.sms_health(log) {
        Ok(n) if n == 0 => {
            ok = false;
            log.plain("FAIL sms: readable but empty inbox? (query returned nothing)");
        }
        Ok(n) => log.plain(&format!("PASS sms: provider readable, {n} newest message(s) reachable")),
        Err(e) => {
            ok = false;
            log.plain(&format!("FAIL sms: {e}"));
        }
    }

    // 4. clipboard
    match clipboard::resolve(&o.clipboard, log) {
        Ok(b) => log.plain(&format!("PASS clipboard: {b:?}")),
        Err(e) => {
            ok = false;
            log.plain(&format!("FAIL clipboard: {e}"));
        }
    }

    // 5. what the extractor sees in the real inbox (counts only, unless -v)
    let src = AdbSource { adb: adb.clone(), limit: o.limit };
    match src.poll(log) {
        Ok(rows) => {
            for m in rows.iter() {
                let cands = extract::candidates(&m.body);
                let shown = if log.level >= 1 && cands.len() == 1 {
                    format!("code {}", cands[0])
                } else {
                    format!("{} candidate(s)", cands.len())
                };
                log.plain(&format!(
                    "  #{} {} @ {} — {}",
                    m.id,
                    if m.address.trim().is_empty() { "(unknown)" } else { m.address.trim() },
                    util::fmt_utc(m.date_ms),
                    shown
                ));
            }
        }
        Err(e) => log.plain(&format!("  no messages to inspect: {e}")),
    }

    if ok {
        log.plain("ready: run `otp arm`");
        arm::EXIT_OK
    } else {
        log.plain("not ready: see the FAIL lines above");
        arm::EXIT_PHONE_LOST
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, o) = match parse(&argv) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            eprintln!("run `otp-bridge help`");
            return ExitCode::from(2);
        }
    };
    let log = Log { level: o.verbose };
    let code = match cmd.as_str() {
        "help" => {
            print!("{HELP}");
            0
        }
        "version" => {
            println!("otp-bridge {VERSION}");
            0
        }
        "arm" => cmd_arm(&o, &log),
        "status" => cmd_status(&o, &log),
        "doctor" => cmd_doctor(&o, &log),
        other => {
            eprintln!("error: unknown command {other}");
            2
        }
    };
    ExitCode::from(code as u8)
}
