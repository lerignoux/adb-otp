//! Where messages come from. `arm` only ever talks to this trait, which is what makes
//! the phone optional in tests (`--fixture`) and lets a non-adb source be added later
//! without touching the copy logic.

use crate::adb::{self, Adb};
use crate::log::Log;
use crate::sms::{self, Sms};

#[derive(Debug)]
pub enum SourceError {
    /// No point retrying: the link or the file is gone.
    Fatal(String),
    /// Worth another attempt; `arm` retries a few times before giving up.
    Retryable(String),
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SourceError::Fatal(m) => write!(f, "{m}"),
            SourceError::Retryable(m) => write!(f, "{m}"),
        }
    }
}

pub trait MessageSource {
    fn describe(&self) -> String;
    /// Currently newest messages, newest first. Repeated polls may return the same rows.
    fn poll(&self, log: &Log) -> Result<Vec<Sms>, SourceError>;
}

/// How many newest messages one poll reads. Deliberately not one, and deliberately not a
/// flag: a sign-in commonly arrives as a *pair* — the code, then a newer "New sign-in"
/// notice from the same sender — so a poll that read only the newest row would read the
/// notice and never the code. Five covers that pair plus a couple of unrelated messages
/// landing in the same gap. It is not a safety knob either: the baseline, the per-id claim
/// and the freshness window decide what reaches the clipboard, not this number.
pub const POLL_WINDOW: usize = 5;

pub struct AdbSource {
    pub adb: Adb,
}

impl MessageSource for AdbSource {
    fn describe(&self) -> String {
        match &self.adb.serial {
            Some(s) => format!("{} device {s}", self.adb.bin),
            None => self.adb.bin.clone(),
        }
    }

    fn poll(&self, log: &Log) -> Result<Vec<Sms>, SourceError> {
        match self.adb.query_sms(POLL_WINDOW, log) {
            Ok(rows) => Ok(rows),
            Err(adb::AdbError::Lost(m)) => Err(SourceError::Fatal(m)),
            Err(adb::AdbError::Transient(m)) => Err(SourceError::Retryable(m)),
        }
    }
}

pub struct FixtureSource {
    pub path: String,
}

impl MessageSource for FixtureSource {
    fn describe(&self) -> String {
        format!("fixture {}", self.path)
    }

    fn poll(&self, _log: &Log) -> Result<Vec<Sms>, SourceError> {
        let text = std::fs::read_to_string(&self.path)
            .map_err(|e| SourceError::Fatal(format!("cannot read {}: {e}", self.path)))?;
        Ok(sms::parse_fixture(&text))
    }
}
