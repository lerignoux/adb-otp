//! The only side effect the tool has: one write to the shared clipboard.
//!
//! Both backends are reached through WSL interop, so nothing needs installing on either
//! side: `clip.exe` is a Windows system binary, and `Set-Clipboard` ships with the
//! PowerShell that is already on every Windows install.

use std::io::Write;
use std::process::{Command, Stdio};

use crate::log::Log;
use crate::util;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    ClipExe,
    PowerShell,
    /// Writes nothing; used by `--dry-run` and by tests.
    Disabled,
}

pub fn resolve(pref: &str, log: &Log) -> Result<Backend, String> {
    let chosen = match pref {
        "clip" => {
            if util::which("clip.exe").is_some() {
                Backend::ClipExe
            } else {
                return Err(
                    "clip.exe not found (Windows interop disabled in this distro?)".to_string(),
                );
            }
        }
        "powershell" => {
            if util::which("powershell.exe").is_some() || util::which("pwsh.exe").is_some() {
                Backend::PowerShell
            } else {
                return Err("neither powershell.exe nor pwsh.exe found".to_string());
            }
        }
        "none" => Backend::Disabled,
        _ => {
            // auto
            if util::which("clip.exe").is_some() {
                Backend::ClipExe
            } else if util::which("powershell.exe").is_some() || util::which("pwsh.exe").is_some() {
                log.detail("clip.exe unavailable, falling back to Set-Clipboard");
                Backend::PowerShell
            } else {
                return Err(
                    "no clipboard writer available: neither clip.exe nor powershell.exe found"
                        .to_string(),
                );
            }
        }
    };
    let name = match chosen {
        Backend::ClipExe => "clip.exe",
        Backend::PowerShell => "Set-Clipboard",
        Backend::Disabled => "disabled",
    };
    log.detail(&format!("clipboard: {name}"));
    Ok(chosen)
}

pub fn copy(backend: Backend, code: &str, log: &Log) -> Result<(), String> {
    match backend {
        Backend::Disabled => Ok(()),
        Backend::ClipExe => {
            log.dump("$ clip.exe");
            let mut child = Command::new("clip.exe")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("clip.exe: {e}"))?;
            {
                let stdin = child.stdin.as_mut().ok_or("clip.exe: no stdin")?;
                stdin
                    .write_all(code.as_bytes())
                    .map_err(|e| format!("clip.exe write: {e}"))?;
            }
            let out = child
                .wait_with_output()
                .map_err(|e| format!("clip.exe wait: {e}"))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "clip.exe exited with {}: {}",
                    out.status,
                    util::single_line(&String::from_utf8_lossy(&out.stderr))
                ))
            }
        }
        Backend::PowerShell => {
            // -EncodedCommand would be needed only for non-ASCII; a sign-in code is six ASCII digits.
            let exe = if util::which("pwsh.exe").is_some() {
                "pwsh.exe"
            } else {
                "powershell.exe"
            };
            log.dump(&format!("$ {exe} Set-Clipboard {code}"));
            let out = Command::new(exe)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "Set-Clipboard",
                    "-Value",
                    code,
                ])
                .output()
                .map_err(|e| format!("{exe}: {e}"))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "{exe} Set-Clipboard exited with {}: {}",
                    out.status,
                    util::single_line(&String::from_utf8_lossy(&out.stderr))
                ))
            }
        }
    }
}
