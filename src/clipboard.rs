//! The only side effect the tool has: one write to the shared clipboard.
//!
//! Windows backends use WSL interop. Linux backends write to the active X11 or Wayland
//! clipboard through the standard clipboard utilities already on `PATH`.

use std::io::Write;
use std::process::{Command, Stdio};

use crate::log::Log;
use crate::util;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    ClipExe,
    PowerShell,
    XClip,
    XSel,
    WlCopy,
    /// Writes nothing; used by `--dry-run` and by tests.
    Disabled,
}

/// Pick a writer for the desktop session that is actually in use. A binary on PATH is not
/// enough: xclip/xsel need X11, while wl-copy needs Wayland.
fn linux_auto() -> Option<Backend> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        if util::which("wl-copy").is_some() {
            return Some(Backend::WlCopy);
        }
        return None;
    }
    if std::env::var_os("DISPLAY").is_some() {
        if util::which("xclip").is_some() {
            return Some(Backend::XClip);
        }
        if util::which("xsel").is_some() {
            return Some(Backend::XSel);
        }
    }
    None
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
        "xclip" => {
            if util::which("xclip").is_some() {
                Backend::XClip
            } else {
                return Err("xclip not found on PATH".to_string());
            }
        }
        "xsel" => {
            if util::which("xsel").is_some() {
                Backend::XSel
            } else {
                return Err("xsel not found on PATH".to_string());
            }
        }
        "wl-copy" => {
            if util::which("wl-copy").is_some() {
                Backend::WlCopy
            } else {
                return Err("wl-copy not found on PATH".to_string());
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
            } else if let Some(backend) = linux_auto() {
                backend
            } else {
                return Err(
                    "no clipboard writer available: clip.exe, powershell.exe, xclip, xsel or wl-copy not found"
                        .to_string(),
                );
            }
        }
    };
    let name = match chosen {
        Backend::ClipExe => "clip.exe",
        Backend::PowerShell => "Set-Clipboard",
        Backend::XClip => "xclip",
        Backend::XSel => "xsel",
        Backend::WlCopy => "wl-copy",
        Backend::Disabled => "disabled",
    };
    log.detail(&format!("clipboard: {name}"));
    Ok(chosen)
}

pub fn copy(backend: Backend, code: &str, log: &Log) -> Result<(), String> {
    fn copy_stdin(exe: &str, args: &[&str], code: &str, log: &Log) -> Result<(), String> {
        log.dump(format!("$ {exe} {}", args.join(" ")).trim_end());
        let mut child = Command::new(exe)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{exe}: {e}"))?;
        {
            let stdin = child
                .stdin
                .as_mut()
                .ok_or_else(|| format!("{exe}: no stdin"))?;
            stdin
                .write_all(code.as_bytes())
                .map_err(|e| format!("{exe} write: {e}"))?;
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("{exe} wait: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "{exe} exited with {}: {}",
                out.status,
                util::single_line(&String::from_utf8_lossy(&out.stderr))
            ))
        }
    }

    match backend {
        Backend::Disabled => Ok(()),
        Backend::ClipExe => copy_stdin("clip.exe", &[], code, log),
        Backend::XClip => copy_stdin("xclip", &["-selection", "clipboard"], code, log),
        Backend::XSel => copy_stdin("xsel", &["--clipboard", "--input"], code, log),
        Backend::WlCopy => copy_stdin("wl-copy", &[], code, log),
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
