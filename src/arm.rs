//! The armed session: watch for messages that were not there when arming began, and
//! copy each sign-in code to the clipboard as it arrives, until the operator stops it.
//!
//! A dead phone link is a state, not an end: the session waits, probes the link on a
//! backoff, and resumes on its own when the phone comes back (see ADR 0006). What keeps
//! that safe is *staleness*: a message older than `max_age_s` is never copied, so a phone
//! that returns after an hour cannot put an hour-old code on the clipboard.

use std::collections::HashSet;
use std::time::Duration;

use crate::adb::{Adb, Link};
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

/// Consecutive failed reads tolerated before the link is probed to find out why.
pub const MAX_FAILED_POLLS: u32 = 3;

/// How long to wait before the next link probe, for the nth probe since the phone went away.
/// It climbs so a machine that has had no phone all afternoon is not hammering adb.
pub fn wait_backoff_ms(attempt: u32) -> u64 {
    const FIRST_MS: u64 = 2_000;
    const CAP_MS: u64 = 30_000;
    FIRST_MS.saturating_mul(1u64 << attempt.min(4)).min(CAP_MS)
}

/// A message older than `max_age_s` seconds. Sign-in codes are short-lived, so after a
/// long disconnect an old message is not worth pasting - and must not arrive on the
/// clipboard unannounced. `max_age_s == 0` turns the guard off.
pub fn is_stale(date_ms: i64, now_ms: i64, max_age_s: u64) -> bool {
    if max_age_s == 0 {
        return false;
    }
    // A phone clock ahead of ours must not make its messages look old, so a negative age
    // counts as brand new.
    let age_ms = now_ms.saturating_sub(date_ms).max(0) as u64;
    age_ms > max_age_s.saturating_mul(1000)
}

/// An age in words, for the line that explains why nothing was copied.
fn human_age(date_ms: i64, now_ms: i64) -> String {
    let secs = now_ms.saturating_sub(date_ms).max(0) / 1000;
    if secs < 120 {
        return format!("{secs}s");
    }
    let mins = secs / 60;
    if mins < 120 {
        return format!("{mins} min");
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours}h {} min", mins % 60);
    }
    let days = hours / 24;
    if days == 1 {
        "1 day".to_string()
    } else {
        format!("{days} days")
    }
}

pub struct ArmOptions<'a> {
    pub interval_ms: u64,
    pub once: bool,
    pub dry_run: bool,
    pub clipboard: &'a str,
    pub notify: &'a str,
    /// The adb handle behind the source, when there is one: this is what makes a lost
    /// phone *provable*, and therefore waitable. A fixture source has none, so a fixture
    /// that cannot be read stays a setup error (2) instead of waiting forever.
    pub adb: Option<&'a Adb>,
    /// Give up waiting for a phone after this many seconds; 0 = wait until stopped.
    pub max_wait_s: u64,
    /// Never copy a message older than this many seconds; 0 = no limit.
    pub max_age_s: u64,
}

/// The pause between polls. Never below 200 ms, so a mistyped `--interval 0` cannot turn
/// into a query loop against the phone; never above 15 minutes, so a mistyped big number
/// cannot sleep through an entire sign-in.
pub fn pause_ms(interval_ms: u64) -> u64 {
    interval_ms.clamp(200, 900_000)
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

    // A phone link can be probed and waited for; a file cannot.
    let waitable = opts.adb.is_some() && !opts.once;
    // --once is the testing/demo mode: one pass, and what is in the source *is* the new
    // message, so there is no baseline to take (Q22).
    let mut baseline_taken = opts.once;

    let armed_at = util::now_ms();
    log.plain(&format!(
        "armed: watching {} since {} — Ctrl+C to stop",
        src.describe(),
        util::fmt_utc(armed_at)
    ));

    let mut seen: HashSet<i64> = HashSet::new();
    let mut link_up = true;
    let mut fails: u32 = 0;
    let mut probe_attempt: u32 = 0;
    let mut waiting_since: i64 = 0;
    let mut last_news: i64 = 0;

    loop {
        if !link_up {
            // ---- waiting for the phone: the session is alive, nothing can be read ----
            let waited_s = (util::now_ms() - waiting_since) / 1000;
            if opts.max_wait_s > 0 && waited_s >= opts.max_wait_s as i64 {
                log.error(&format!(
                    "no phone for {waited_s}s: giving up (--max-wait). Nothing was copied."
                ));
                return EXIT_PHONE_LOST;
            }
            let adb = match opts.adb {
                Some(a) => a,
                None => {
                    log.error("the phone link is gone and there is nothing to probe");
                    return EXIT_PHONE_LOST;
                }
            };
            let mut pause = wait_backoff_ms(probe_attempt);
            if opts.max_wait_s > 0 {
                let left = (opts.max_wait_s as i64 - waited_s).max(0) as u64;
                pause = pause.min(left * 1000);
            }
            log.detail(&format!("probing the phone link in {}s", pause / 1000));
            std::thread::sleep(Duration::from_millis(pause));
            probe_attempt += 1;
            match adb.link(log) {
                Ok(Link::Up(desc)) => {
                    log.plain(&format!("phone back: {desc} — resuming"));
                    link_up = true;
                    fails = 0;
                    probe_attempt = 0;
                }
                Ok(Link::Down(why)) => {
                    let now = util::now_ms();
                    if now - last_news >= 60_000 {
                        // a heartbeat, so "still trying" is visible without -v
                        last_news = now;
                        log.plain(&format!("still waiting for a phone ({}s): {why}", waited_s));
                    } else {
                        log.detail(&format!("still waiting: {why}"));
                    }
                }
                Err(e) => {
                    // adb itself is unhappy (server died, interop glitch): worth retrying.
                    log.detail(&format!("link probe failed: {e}"));
                }
            }
            continue;
        }

        // ---- the link is up: read the newest messages ----
        let rows = match src.poll(log) {
            Ok(rows) => {
                fails = 0;
                if !baseline_taken {
                    // Anything already in the inbox is *not* ours: the operator agreed that
                    // only messages arriving after `arm` may be copied (Q22).
                    baseline_taken = true;
                    seen = rows.iter().map(|m| m.id).collect();
                    log.plain(&format!(
                        "baseline: {} message(s) already in the inbox are ignored",
                        seen.len()
                    ));
                }
                rows
            }
            Err(SourceError::Fatal(m)) => {
                if !waitable {
                    let setup = opts.adb.is_none();
                    log.error(&format!(
                        "cannot read messages from {}: {m}",
                        src.describe()
                    ));
                    return if setup {
                        EXIT_USAGE_OR_SETUP
                    } else {
                        EXIT_PHONE_LOST
                    };
                }
                if baseline_taken {
                    log.plain(&format!(
                        "phone link gone: {m} — waiting for it to come back"
                    ));
                } else {
                    log.plain(&format!("no usable phone yet: {m} — waiting for one"));
                }
                link_up = false;
                waiting_since = util::now_ms();
                last_news = waiting_since;
                probe_attempt = 0;
                continue;
            }
            Err(SourceError::Retryable(m)) => {
                fails += 1;
                if fails >= MAX_FAILED_POLLS && waitable {
                    // Reads keep failing: ask adb directly whether the phone is still there.
                    match opts.adb.map(|a| a.link(log)) {
                        Some(Ok(Link::Down(why))) => {
                            log.plain(&format!("phone link gone: {m} — {why}"));
                            link_up = false;
                            waiting_since = util::now_ms();
                            last_news = waiting_since;
                            probe_attempt = 0;
                            continue;
                        }
                        _ => {
                            log.detail(&format!(
                                "read failed {fails} times but the phone still answers, trying again: {m}"
                            ));
                        }
                    }
                } else {
                    log.detail(&format!("read failed ({fails}), retrying: {m}"));
                }
                Vec::new()
            }
        };

        if rows.is_empty() {
            log.detail("nothing new");
        }
        // The query returns newest-first; copy oldest-first so the newest code wins.
        for msg in rows.iter().rev() {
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
        std::thread::sleep(Duration::from_millis(pause_ms(opts.interval_ms)));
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
            if is_stale(msg.date_ms, util::now_ms(), opts.max_age_s) {
                // Deliberately loud: an old code appearing (or not appearing) on the
                // clipboard must never be a surprise.
                log.plain(&format!(
                    "not copied: {sender} @ {when} is {} old, older than --max-age {}s",
                    human_age(msg.date_ms, util::now_ms()),
                    opts.max_age_s
                ));
                return Ok(());
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pause_between_polls_is_clamped_at_both_ends() {
        assert_eq!(pause_ms(0), 200, "a mistyped 0 must not hammer the phone");
        assert_eq!(pause_ms(5_000), 5_000);
        assert_eq!(pause_ms(900_000), 900_000);
        assert_eq!(
            pause_ms(99_999_999),
            900_000,
            "and cannot sleep away a sign-in"
        );
    }

    #[test]
    fn the_link_backoff_starts_quickly_and_caps() {
        assert_eq!(wait_backoff_ms(0), 2_000);
        assert_eq!(wait_backoff_ms(1), 4_000);
        assert_eq!(wait_backoff_ms(2), 8_000);
        assert_eq!(wait_backoff_ms(20), 30_000, "must never grow past the cap");
    }

    #[test]
    fn staleness_is_a_window_not_a_guess() {
        let now = 1_700_000_000_000;
        assert!(
            !is_stale(now - 10_000, now, 600),
            "10s old with a 600s window"
        );
        assert!(!is_stale(now - 600_000, now, 600), "exactly at the window");
        assert!(is_stale(now - 601_000, now, 600), "just past it");
        assert!(!is_stale(0, now, 0), "0 turns the guard off");
        assert!(
            !is_stale(now + 600_000, now, 600),
            "a phone clock ahead of ours must not make its message look stale"
        );
    }

    #[test]
    fn ages_are_readable() {
        let now = 1_700_000_000_000;
        assert_eq!(human_age(now - 45_000, now), "45s");
        assert_eq!(human_age(now - 300_000, now), "5 min");
        assert_eq!(human_age(now - 7_500_000, now), "2h 5 min");
        assert_eq!(human_age(now - 200_000_000, now), "2 days");
        assert_eq!(human_age(now - 90_000_000, now), "1 day");
        assert_eq!(
            human_age(now + 60_000, now),
            "0s",
            "a clock ahead is never old"
        );
    }
}
