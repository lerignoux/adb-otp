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

pub struct AdbSource {
    pub adb: Adb,
    pub limit: usize,
}

impl MessageSource for AdbSource {
    fn describe(&self) -> String {
        match &self.adb.serial {
            Some(s) => format!("{} device {s}", self.adb.bin),
            None => self.adb.bin.clone(),
        }
    }

    fn poll(&self, log: &Log) -> Result<Vec<Sms>, SourceError> {
        match self.adb.query_sms(self.limit, log) {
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
