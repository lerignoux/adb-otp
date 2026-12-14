//! otp-bridge — copy the sign-in code from an SMS on your Android phone to the clipboard,
//! so you can paste it into any browser window yourself. It never types, clicks or submits.

mod adb;
mod arm;
mod clipboard;
mod extract;
mod log;
mod notify;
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
  --notify <how>       auto (default) | notify-send | powershell | bell | none
  --no-notify          same as --notify none
  --max-wait <sec>     stop if no phone is reachable within <sec>s (default 0: keep waiting)
  --max-age <sec>      never copy a message older than <sec>s (default 600 for a phone, off
                       for --fixture, whose samples are historical by nature; 0 = no limit)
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
  * Ctrl+C (or SIGTERM) stops it. Losing the phone does not: it says so, waits, probes the link
    with a rising backoff, and resumes by itself when the phone comes back (ADR 0006).
  * A message older than --max-age is never copied, so a phone that returns an hour late cannot
    drop an hour-old code on the clipboard. Every such skip is announced.
  * A desktop notification fires with each code: \"OTP received: <code>\". auto prefers
    notify-send (WSLg toast), then PowerShell's balloon tip, then the terminal bell;
    --notify bell keeps the code inside the terminal, --notify none turns it off.
";

struct Options {
    verbose: u8,
    adb: Option<String>,
    serial: Option<String>,
    interval: u64,
    limit: usize,
    clipboard: String,
    notify: String,
    fixture: Option<String>,
    once: bool,
    dry_run: bool,
    max_wait: u64,
    max_age: Option<u64>,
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
            notify: "auto".to_string(),
            fixture: None,
            once: false,
            dry_run: false,
            max_wait: 0,
            max_age: None,
        }
    }
}

fn fail<S: Into<String>>(msg: S) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, msg.into())
}

/// A duration in seconds, tolerating the `30s` spelling an operator may type.
fn seconds(v: &str, flag: &str) -> Result<u64, std::io::Error> {
    v.trim_end_matches(['s', 'S'])
        .parse::<u64>()
        .map_err(|_| fail(format!("{flag} wants seconds, got {v}")))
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
                    .trim_end_matches(['s', 'S'])
                    .parse::<u64>()
                    .map_err(|_| fail(format!("--interval wants seconds, got {v}")))?;
            }
            "--limit" => {
                o.limit = value_of("--limit")?
                    .parse::<usize>()
                    .map_err(|_| fail("--limit wants a number"))?
            }
            "--adb" => o.adb = Some(value_of("--adb")?),
            "--serial" => o.serial = Some(value_of("--serial")?),
            "--clipboard" => o.clipboard = value_of("--clipboard")?,
            "--notify" => o.notify = value_of("--notify")?,
            "--no-notify" => o.notify = "none".to_string(),
            "--fixture" => o.fixture = Some(value_of("--fixture")?),
            "--max-wait" => o.max_wait = seconds(&value_of("--max-wait")?, "--max-wait")?,
            "--max-age" => {
                let v = seconds(&value_of("--max-age")?, "--max-age")?;
                o.max_age = Some(v);
            }
            "--once" => o.once = true,
            "--dry-run" => o.dry_run = true,
            other => return Err(fail(format!("unknown argument: {other}"))),
        }
    }
    if cmd.is_empty() {
        cmd = "help".to_string();
    }
    if !matches!(
        o.clipboard.as_str(),
        "auto" | "clip" | "powershell" | "none"
    ) {
        return Err(fail("--clipboard wants auto, clip, powershell or none"));
    }
    if !matches!(
        o.notify.as_str(),
        "auto" | "notify-send" | "powershell" | "bell" | "none"
    ) {
        return Err(fail(
            "--notify wants auto, notify-send, powershell, bell or none",
        ));
    }
    if o.limit == 0 || o.limit > 200 {
        return Err(fail("--limit is between 1 and 200"));
    }
    if let Some(v) = o.max_age {
        if v > 86_400 {
            return Err(fail("--max-age is at most a day: 86400 seconds"));
        }
    }
    if o.max_wait > 86_400 {
        return Err(fail("--max-wait is at most a day: 86400 seconds"));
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
        Box::new(AdbSource {
            adb: adb.clone(),
            limit: o.limit,
        }),
        Some(adb),
    ))
}

fn cmd_arm(o: &Options, log: &Log) -> i32 {
    let (src, adb) = match make_source(o, log) {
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
            notify: &o.notify,
            adb: adb.as_ref(),
            max_wait_s: o.max_wait,
            // A fixture is a recorded sample: its dates are historical on purpose, so a
            // freshness window would reject every line of it.
            max_age_s: o
                .max_age
                .unwrap_or(if o.fixture.is_some() { 0 } else { 600 }),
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
        .map(|m| {
            format!(
                "#{} from {} @ {}",
                m.id,
                m.address,
                util::fmt_utc(m.date_ms)
            )
        })
        .unwrap_or_else(|| "none".to_string());
    let device = adb
        .map(|a| {
            a.serial
                .clone()
                .unwrap_or_else(|| "first attached".to_string())
        })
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
    // Missing adb is a setup problem (2); a broken phone link after that is a lost phone (3).
    let mut exit_code = arm::EXIT_PHONE_LOST;

    // 1. the message source: adb, or a fixture file when one was asked for
    let adb: Option<Adb> = if let Some(ref f) = o.fixture {
        log.plain(&format!("skip adb: messages come from the fixture {f}"));
        None
    } else {
        match adb::resolve(o.adb.as_deref(), log) {
            Ok(a) => {
                log.plain(&format!("PASS adb: {}", a.bin));
                Some(a.with_serial(o.serial.as_deref()))
            }
            Err(e) => {
                ok = false;
                exit_code = arm::EXIT_USAGE_OR_SETUP;
                log.plain(&format!("FAIL adb: {e}"));
                None
            }
        }
    };

    // 2. the phone, 3. SMS access, 6. a look at real bodies: all need the phone.
    if let Some(adb) = adb.as_ref() {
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

        // SMS access: the make-or-break question on newer Android.
        match adb.sms_health(log) {
            Ok(0) => {
                ok = false;
                log.plain("FAIL sms: readable but empty inbox? (query returned nothing)");
            }
            Ok(n) => log.plain(&format!(
                "PASS sms: provider readable, {n} newest message(s) reachable"
            )),
            Err(e) => {
                ok = false;
                log.plain(&format!("FAIL sms: {e}"));
            }
        }
    } else {
        log.plain("skip device, sms: no phone to ask");
    }

    // 4. clipboard and 5. notification: local, and worth reporting with no phone attached
    match clipboard::resolve(&o.clipboard, log) {
        Ok(b) => log.plain(&format!("PASS clipboard: {b:?}")),
        Err(e) => {
            ok = false;
            log.plain(&format!("FAIL clipboard: {e}"));
        }
    }
    let nb = notify::resolve(&o.notify, log);
    if nb == notify::Backend::Off {
        log.plain("notify: off (--notify none)");
    } else {
        // A notification backend is a nicety, so a deaf one is a warning, not "not ready".
        // It really tries, because a binary that exists but cannot reach the desktop is not a pass.
        match notify::probe(nb, log) {
            Ok(()) => log.plain(&format!(
                "PASS notify: {nb} (a test notification was just shown)"
            )),
            Err(e) => {
                log.plain(&format!("WARN notify: {nb} could not show one: {e}"));
                log.plain("       the terminal bell always works: --notify bell");
            }
        }
    }

    // 6. what the extractor sees in the inbox (counts only, unless -v)
    let src: Option<Box<dyn MessageSource>> = if let Some(ref f) = o.fixture {
        Some(Box::new(FixtureSource { path: f.clone() }))
    } else {
        adb.as_ref().map(|a| {
            Box::new(AdbSource {
                adb: a.clone(),
                limit: o.limit,
            }) as Box<dyn MessageSource>
        })
    };
    match src {
        None => log.plain("  no messages to inspect: no source"),
        Some(src) => match src.poll(log) {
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
                        if m.address.trim().is_empty() {
                            "(unknown)"
                        } else {
                            m.address.trim()
                        },
                        util::fmt_utc(m.date_ms),
                        shown
                    ));
                }
            }
            Err(e) => log.plain(&format!("  no messages to inspect: {e}")),
        },
    }

    if ok {
        log.plain("ready: run `./bin/otp arm`");
        arm::EXIT_OK
    } else {
        log.plain("not ready: see the FAIL lines above");
        exit_code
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
