//! A desktop notification when a sign-in code arrives, so you look up from what you are
//! doing without watching the terminal. Nothing needs installing on either side:
//!
//! * `notify-send` - WSLg shows it as a Windows toast, when the distro has libnotify;
//! * PowerShell `NotifyIcon` - a Windows balloon/toast from a binary that ships with Windows;
//! * the terminal bell - always available, and it never puts the code anywhere but the terminal.
//!
//! The helper process is spawned and not waited for, so a notification never delays a
//! copy; each one lives a few seconds (a balloon tip dies with its process, so it has to
//! stay up while Windows displays it) and is reaped on the next poll.

use std::io::Write;
use std::process::{Child, Command, Stdio};

use crate::log::Log;
use crate::util;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    NotifySend,
    PowerShell,
    Bell,
    Off,
}

impl std::fmt::Display for Backend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Backend::NotifySend => "notify-send",
            Backend::PowerShell => "PowerShell balloon",
            Backend::Bell => "terminal bell",
            Backend::Off => "off",
        };
        write!(f, "{name}")
    }
}

/// How long Windows is given to show a balloon tip before its helper exits.
const BALLOON_MS: u64 = 6000;

pub fn title() -> String {
    "otp-bridge".to_string()
}

/// The text the operator asked for. The code is in it by design: the log line prints it
/// anyway, and `--notify bell` is the option for anyone who wants it kept in the terminal.
pub fn body(code: &str, dry_run: bool) -> String {
    if dry_run {
        format!("OTP received: {code} (dry run)")
    } else {
        format!("OTP received: {code}")
    }
}

/// PowerShell single-quoted string: only `'` needs doubling.
fn ps_quote(s: &str) -> String {
    s.replace('\'', "''")
}

pub fn balloon_script(title: &str, text: &str, ms: u64) -> String {
    format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $n = New-Object System.Windows.Forms.NotifyIcon; \
         $n.Icon = [System.Drawing.SystemIcons]::Exclamation; \
         $n.BalloonTipIcon = 'Info'; \
         $n.BalloonTipTitle = '{title}'; \
         $n.BalloonTipText = '{text}'; \
         $n.Visible = $true; \
         $n.ShowBalloonTip({ms}); \
         Start-Sleep -Milliseconds {sleep}; \
         $n.Visible = $false; $n.Dispose()",
        title = ps_quote(title),
        text = ps_quote(text),
        ms = ms,
        sleep = ms + 500,
    )
}

/// The helper process for one notification, as (program, arguments). Pure, so the shape
/// of each backend's call is pinned by a test without running anything.
pub fn argv(
    backend: Backend,
    title: &str,
    text: &str,
    ms: u64,
) -> Option<(&'static str, Vec<String>)> {
    match backend {
        Backend::NotifySend => Some((
            "notify-send",
            vec![
                "-t".to_string(),
                ms.to_string(),
                title.to_string(),
                text.to_string(),
            ],
        )),
        Backend::PowerShell => {
            let exe = if util::which("pwsh.exe").is_some() {
                "pwsh.exe"
            } else {
                "powershell.exe"
            };
            Some((
                exe,
                vec![
                    "-NoProfile".to_string(),
                    "-NonInteractive".to_string(),
                    "-WindowStyle".to_string(),
                    "Hidden".to_string(),
                    "-Command".to_string(),
                    balloon_script(title, text, ms),
                ],
            ))
        }
        Backend::Bell | Backend::Off => None,
    }
}

/// Try to show one harmless notification, and report what happened. Used by `doctor`, where
/// a binary that exists but cannot reach the desktop is not a PASS.
pub fn probe(backend: Backend, log: &Log) -> Result<(), String> {
    match backend {
        Backend::Off | Backend::Bell => Ok(()),
        b => {
            let (exe, args) =
                match argv(b, &title(), "test notification: no code in this one", 3000) {
                    Some(v) => v,
                    None => return Ok(()),
                };
            let out = Command::new(exe)
                .args(&args)
                .output()
                .map_err(|e| format!("{exe}: {e}"))?;
            if out.status.success() {
                log.detail(&format!("{exe} reported no problem"));
                Ok(())
            } else {
                let mut blob = String::from_utf8_lossy(&out.stdout).to_string();
                blob.push_str(&String::from_utf8_lossy(&out.stderr));
                let said = util::single_line(&blob);
                Err(if said.is_empty() {
                    format!("{exe} exited with {}", out.status)
                } else {
                    format!("{exe}: {said}")
                })
            }
        }
    }
}

pub fn resolve(pref: &str, log: &Log) -> Backend {
    let chosen = match pref {
        "notify-send" => {
            if util::which("notify-send").is_some() {
                Backend::NotifySend
            } else {
                log.detail(
                    "notify-send not installed (apt install libnotify-bin); using another backend",
                );
                fallback(log)
            }
        }
        "powershell" => {
            if util::which("powershell.exe").is_some() || util::which("pwsh.exe").is_some() {
                Backend::PowerShell
            } else {
                log.detail(
                    "no Windows PowerShell reachable from this distro; using another backend",
                );
                fallback(log)
            }
        }
        "bell" => Backend::Bell,
        "none" => Backend::Off,
        _ => fallback(log),
    };
    log.detail(&format!("notify: {chosen}"));
    chosen
}

fn fallback(log: &Log) -> Backend {
    if util::which("notify-send").is_some() {
        Backend::NotifySend
    } else if util::which("powershell.exe").is_some() || util::which("pwsh.exe").is_some() {
        Backend::PowerShell
    } else {
        log.detail("no desktop notification backend found; falling back to the terminal bell");
        Backend::Bell
    }
}

/// Fires notifications, and keeps the handful of live helper processes reaped.
pub struct Notifier {
    pub backend: Backend,
    live: Vec<Child>,
    /// Has a helper been seen to work? The first notification is run and waited for, so a
    /// backend that is installed but cannot reach the desktop is caught, not silently ignored.
    verified: bool,
}

impl Notifier {
    pub fn new(backend: Backend) -> Self {
        Notifier {
            backend,
            live: Vec::new(),
            verified: false,
        }
    }

    /// Never fatal: a missing notification must not stop a code reaching the clipboard.
    pub fn notify(&mut self, text: &str, log: &Log) {
        self.reap();
        if self.backend == Backend::Off {
            return;
        }
        if self.backend == Backend::Bell {
            Self::bell();
            return;
        }
        if !self.verified {
            // First one is shown and waited for: it doubles as the check that this backend
            // can actually reach the desktop.
            match self.run_now(text) {
                Ok(()) => {
                    self.verified = true;
                    return;
                }
                Err(why) => self.downgrade(log, &why),
            }
        }
        if self.backend == Backend::Bell {
            Self::bell();
            return;
        }
        if let Some((exe, args)) = argv(self.backend, &title(), text, BALLOON_MS) {
            match Command::new(exe).args(&args).stderr(Stdio::null()).spawn() {
                Ok(child) => self.live.push(child),
                Err(e) => {
                    log.detail(&format!(
                        "notification via {exe} failed: {e}, using the terminal bell"
                    ));
                    self.backend = Backend::Bell;
                    Self::bell();
                }
            }
        }
    }

    fn bell() {
        let mut err = std::io::stderr();
        let _ = err.write_all(b"\x07");
        let _ = err.flush();
    }

    fn run_now(&self, text: &str) -> Result<(), String> {
        let (exe, args) = match argv(self.backend, &title(), text, BALLOON_MS) {
            Some(v) => v,
            None => return Ok(()),
        };
        let out = Command::new(exe)
            .args(&args)
            .output()
            .map_err(|e| format!("{exe}: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let mut blob = String::from_utf8_lossy(&out.stdout).to_string();
            blob.push_str(&String::from_utf8_lossy(&out.stderr));
            let said = util::single_line(&blob);
            Err(if said.is_empty() {
                format!("{exe} exited with {}", out.status)
            } else {
                format!("{exe}: {said}")
            })
        }
    }

    /// A backend that is present but deaf must not cost the operator the alert.
    fn downgrade(&mut self, log: &Log, why: &str) {
        let next = match self.backend {
            Backend::NotifySend
                if util::which("powershell.exe").is_some() || util::which("pwsh.exe").is_some() =>
            {
                Backend::PowerShell
            }
            _ => Backend::Bell,
        };
        log.plain(&format!(
            "notification: {} cannot show one ({why}); using {next} instead",
            self.backend
        ));
        self.backend = next;
    }

    fn reap(&mut self) {
        self.live.retain_mut(|c| match c.try_wait() {
            Ok(None) => true,     // still showing its notification
            Ok(Some(_)) => false, // exited: collect it
            Err(_) => false,      // lost track of it
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_is_what_the_operator_asked_for() {
        assert_eq!(body("418932", false), "OTP received: 418932");
        assert_eq!(body("418932", true), "OTP received: 418932 (dry run)");
    }

    #[test]
    fn notify_send_gets_a_timeout_and_two_positional_fields() {
        let (exe, args) = argv(
            Backend::NotifySend,
            "otp-bridge",
            "OTP received: 418932",
            6000,
        )
        .unwrap();
        assert_eq!(exe, "notify-send");
        assert_eq!(
            args,
            vec![
                "-t".to_string(),
                "6000".to_string(), // notify-send's -t is already milliseconds
                "otp-bridge".to_string(),
                "OTP received: 418932".to_string()
            ]
        );
    }

    #[test]
    fn the_balloon_script_carries_the_text_in_a_single_quoted_string() {
        let s = balloon_script("otp-bridge", "OTP received: 418932", 6000);
        assert!(
            s.contains("$n.BalloonTipText = 'OTP received: 418932';"),
            "{s}"
        );
        assert!(s.contains("ShowBalloonTip(6000)"), "{s}");
        assert!(!s.contains('"'), "no embedded double quotes: {s}");
    }

    #[test]
    fn apostrophes_in_text_are_escaped_for_powershell() {
        assert_eq!(ps_quote("don't"), "don''t");
        let s = balloon_script("it's", "you're here", 6000);
        assert!(s.contains("'it''s'"), "{s}");
        assert!(s.contains("'you''re here'"), "{s}");
    }

    #[test]
    fn the_bell_backend_runs_no_helper() {
        assert!(argv(Backend::Bell, "t", "x", 6000).is_none());
        assert!(argv(Backend::Off, "t", "x", 6000).is_none());
    }

    #[test]
    fn an_unknown_backend_preference_still_gives_something_that_works() {
        let log = Log { level: 2 };
        let b = resolve("nonsense", &log);
        assert!(matches!(
            b,
            Backend::NotifySend | Backend::PowerShell | Backend::Bell
        ));
    }

    #[test]
    fn off_means_no_helper_and_no_bell() {
        let log = Log { level: 2 };
        assert_eq!(resolve("none", &log), Backend::Off);
    }
}
