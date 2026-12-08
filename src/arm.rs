//! The armed session: watch for messages that were not there when arming began, and
//! copy each sign-in code to the clipboard as it arrives, until stopped or the phone
//! link is lost.

use std::collections::HashSet;
use std::time::Duration;

use crate::clipboard::{self, Backend};
use crate::extract;
use crate::log::Log;
use crate::notify::{self, Notifier};
use crate::sms::Sms;
use crate::source::{MessageSource, SourceError};
use crate::util;

pub const EXIT_OK: i32 = 0;
pub const EXIT_USAGE_OR_SETUP: i32 = 2;
pub const EXIT_PHONE_LOST: i32 = 3;
pub const EXIT_COPY_FAILED: i32 = 4;

/// Consecutive failed polls tolerated before declaring the phone lost.
pub const MAX_FAILED_POLLS: u32 = 3;

pub struct ArmOptions<'a> {
    pub interval_ms: u64,
    pub once: bool,
    pub dry_run: bool,
    pub clipboard: &'a str,
    pub notify: &'a str,
}

pub fn run(src: &dyn MessageSource, opts: &ArmOptions, log: &Log) -> i32 {
    let wanted = if opts.dry_run { "none" } else { opts.clipboard };
    let backend = match clipboard::resolve(wanted, log) {
        Ok(b) => b,
        Err(e) => {
            log.error(&e);
            return EXIT_USAGE_OR_SETUP;
        }
    };

    let mut notifier = Notifier::new(notify::resolve(opts.notify, log));

    // First poll sets the baseline. Anything already in the inbox is *not* ours: the
    // operator agreed that only messages arriving after `arm` may be copied (Q22).
    // `--once` is the testing/demo exception, where the fixture *is* the new message.
    let first = match src.poll(log) {
        Ok(rows) => rows,
        Err(SourceError::Fatal(m)) | Err(SourceError::Retryable(m)) => {
            log.error(&format!(
                "cannot read messages from {}: {m}",
                src.describe()
            ));
            return EXIT_PHONE_LOST;
        }
    };
    let mut seen: HashSet<i64> = if opts.once {
        HashSet::new()
    } else {
        first.iter().map(|m| m.id).collect()
    };
    log.plain(&format!(
        "armed: watching {} since {} — {} message(s) already in the inbox are ignored, Ctrl+C to stop",
        src.describe(),
        util::fmt_utc(util::now_ms()),
        seen.len()
    ));

    let mut fails: u32 = 0;
    let mut batch = first;
    loop {
        if batch.is_empty() {
            log.detail("nothing new");
        }
        // The query returns newest-first; copy oldest-first so the newest code wins.
        for msg in batch.iter().rev() {
            if seen.contains(&msg.id) {
                continue;
            }
            seen.insert(msg.id);
            if let Err(code) = handle(msg, backend, &mut notifier, opts, log) {
                return code;
            }
        }
        if opts.once {
            return EXIT_OK;
        }
        if opts.interval_ms > 0 {
            std::thread::sleep(Duration::from_millis(opts.interval_ms));
        }
        batch = match src.poll(log) {
            Ok(rows) => {
                fails = 0;
                rows
            }
            Err(SourceError::Fatal(m)) => {
                log.error(&format!("phone lost: {m}"));
                return EXIT_PHONE_LOST;
            }
            Err(SourceError::Retryable(m)) => {
                fails += 1;
                if fails >= MAX_FAILED_POLLS {
                    log.error(&format!("phone lost after {fails} failed reads: {m}"));
                    return EXIT_PHONE_LOST;
                }
                log.detail(&format!(
                    "read failed ({fails}/{MAX_FAILED_POLLS}), retrying: {m}"
                ));
                Vec::new()
            }
        };
    }
}

/// One message in, one decision out. `Err(exit_code)` aborts the session.
fn handle(
    msg: &Sms,
    backend: Backend,
    notifier: &mut Notifier,
    opts: &ArmOptions,
    log: &Log,
) -> Result<(), i32> {
    let sender = if msg.address.trim().is_empty() {
        "(unknown)".to_string()
    } else {
        msg.address.trim().to_string()
    };
    log.dump(&format!(
        "body #{}: {}",
        msg.id,
        util::single_line(&msg.body)
    ));
    let cands = extract::candidates(&msg.body);
    let when = util::fmt_utc(msg.date_ms);
    match cands.len() {
        0 => {
            log.detail(&format!("no 6-digit code from {sender} @ {when} (ignored)"));
            Ok(())
        }
        1 => {
            let code = &cands[0];
            if !opts.dry_run {
                if let Err(e) = clipboard::copy(backend, code, log) {
                    log.error(&format!("clipboard write failed: {e}"));
                    return Err(EXIT_COPY_FAILED);
                }
            }
            let verb = if opts.dry_run {
                "would copy (dry run)"
            } else {
                "code copied"
            };
            if log.level >= 1 {
                log.plain(&format!("sms from {sender} @ {when} -- {code} — {verb}"));
            } else {
                log.plain(&format!("otp from {sender} -- {code} {verb}"));
            }
            // Desktop notification once the code is where it should be, so the operator
            // does not have to watch the terminal while they are mid-sign-in.
            notifier.notify(&notify::body(code, opts.dry_run), log);
            Ok(())
        }
        n => {
            log.detail(&format!(
                "ambiguous: {n} different 6-digit codes from {sender} @ {when} — not copied"
            ));
            Ok(())
        }
    }
}
