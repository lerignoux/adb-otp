//! End-to-end checks of the `arm` decision path, without a phone: the fixture source
//! plus `--dry-run` exercise exactly the code the real path runs.

use std::io::Read;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_otp-bridge")
}

fn run(args: &[&str]) -> (String, i32) {
    let out = Command::new(bin())
        .args(args)
        .output()
        .expect("run otp-bridge");
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (text, out.status.code().unwrap_or(-1))
}

#[test]
fn copies_a_six_digit_microsoft_code() {
    let (out, code) = run(&[
        "arm",
        "--fixture",
        "tests/fixtures/microsoft.txt",
        "--once",
        "--dry-run",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("otp from Microsoft -- 418932 would copy (dry run)"),
        "{out}"
    );
}

#[test]
fn verbose_shows_the_sender_and_the_message_time() {
    let (out, code) = run(&[
        "arm",
        "--fixture",
        "tests/fixtures/portal.txt",
        "--once",
        "--dry-run",
        "-v",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("sms from MyOperator @ 2024-04-05 19:34:40 -- 907145"),
        "{out}"
    );
}

#[test]
fn ambiguous_message_is_bailed_on_and_no_code_is_shown() {
    let (out, code) = run(&[
        "arm",
        "--fixture",
        "tests/fixtures/ambiguous.txt",
        "--once",
        "--dry-run",
        "-v",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("ambiguous: 2 different 6-digit codes"),
        "{out}"
    );
    assert!(!out.contains("code copied"), "{out}");
    assert!(!out.contains("would copy"), "{out}");
    assert!(!out.contains("418932"), "{out}");
    assert!(!out.contains("552013"), "{out}");
}

#[test]
fn shopping_alert_produces_nothing_unless_verbose() {
    let (out, code) = run(&[
        "arm",
        "--fixture",
        "tests/fixtures/no_code.txt",
        "--once",
        "--dry-run",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("otp from"), "{out}");
    assert!(out.contains("armed: watching"), "{out}");

    let (out, _) = run(&[
        "arm",
        "--fixture",
        "tests/fixtures/no_code.txt",
        "--once",
        "--dry-run",
        "-v",
    ]);
    assert!(out.contains("no 6-digit code from N26"), "{out}");
}

#[test]
fn the_inbox_at_arm_time_is_a_baseline_and_is_never_copied() {
    // Same fixture, but without --once: the first pass only establishes the baseline,
    // so nothing may be copied. Kill the child instead of letting it poll forever.
    let mut child = Command::new(bin())
        .args([
            "arm",
            "--fixture",
            "tests/fixtures/microsoft.txt",
            "--dry-run",
            "--interval",
            "0",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn otp-bridge");
    std::thread::sleep(std::time::Duration::from_millis(400));
    let _ = child.kill();
    // Reap it: an unreaped child would linger as a zombie for the rest of the test run.
    let _ = child.wait();
    let mut out = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        let _ = pipe.read_to_string(&mut out);
    }
    assert!(out.contains("armed: watching"), "{out}");
    assert!(
        out.contains("1 message(s) already in the inbox are ignored"),
        "{out}"
    );
    assert!(!out.contains("418932"), "{out}");
}

#[test]
fn bad_flags_are_usage_errors_before_anything_is_read() {
    let (out, code) = run(&["arm", "--clipboard", "invalid"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("--clipboard wants"), "{out}");

    let (out, code) = run(&["arm", "--nope"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("unknown argument"), "{out}");
}

#[test]
fn help_and_version_work_without_adb() {
    let (out, code) = run(&["help"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("Only messages that arrived after arming are ever copied"),
        "{out}"
    );

    let (out, code) = run(&["version"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("otp-bridge 0.1.0"), "{out}");
}

#[test]
fn the_terminal_bell_backend_rings_on_a_code() {
    let (out, code) = run(&[
        "arm",
        "--fixture",
        "tests/fixtures/microsoft.txt",
        "--once",
        "--dry-run",
        "--notify",
        "bell",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains('\u{7}'), "expected a terminal bell in: {out}");
}

#[test]
fn notify_none_stays_silent() {
    let (out, code) = run(&[
        "arm",
        "--fixture",
        "tests/fixtures/microsoft.txt",
        "--once",
        "--dry-run",
        "--no-notify",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains('\u{7}'), "expected no bell in: {out}");
    assert!(out.contains("would copy (dry run)"), "{out}");
}

#[test]
fn an_unknown_notify_backend_is_a_usage_error() {
    let (out, code) = run(&["arm", "--notify", "carrier-pigeon"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("--notify wants"), "{out}");
}

#[cfg(unix)]
mod linux_clipboard {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn run_with_writer(name: &str, pref: Option<&str>) -> (String, i32, String, String) {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("tests")
            .join("linux-clipboard")
            .join(name)
            .join(if pref.is_some() { "explicit" } else { "auto" });
        std::fs::create_dir_all(&dir).expect("create the fake clipboard directory");
        let capture = dir.join("capture");
        let args = dir.join("args");
        let _ = std::fs::remove_file(&capture);
        let _ = std::fs::remove_file(&args);
        let writer = dir.join(name);
        std::fs::write(
            &writer,
            "#!/bin/sh\nif [ \"$#\" -gt 0 ]; then printf '%s\\n' \"$@\" > \"$FAKE_CLIPBOARD_ARGS\"; fi\n/bin/cat > \"$FAKE_CLIPBOARD_CAPTURE\"\n",
        )
        .expect("write the fake clipboard writer");
        let mut permissions = std::fs::metadata(&writer)
            .expect("inspect the fake clipboard writer")
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&writer, permissions).expect("make the fake writer executable");

        let mut command = Command::new(bin());
        command.args([
            "arm",
            "--fixture",
            "tests/fixtures/microsoft.txt",
            "--once",
            "--notify",
            "none",
            "-v",
        ]);
        if let Some(pref) = pref {
            command.args(["--clipboard", pref]);
        }
        command
            .env("PATH", &dir)
            .env("FAKE_CLIPBOARD_CAPTURE", &capture)
            .env("FAKE_CLIPBOARD_ARGS", &args)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY");
        if name == "wl-copy" {
            command.env("WAYLAND_DISPLAY", "wayland-0");
        } else {
            command.env("DISPLAY", ":0");
        }
        let out = command.output().expect("run otp-bridge");
        let mut text = String::from_utf8_lossy(&out.stdout).to_string();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        let captured = std::fs::read_to_string(capture).unwrap_or_default();
        let called_with = std::fs::read_to_string(args).unwrap_or_default();
        (
            text,
            out.status.code().unwrap_or(-1),
            captured,
            called_with,
        )
    }

    #[test]
    fn auto_copies_through_xclip_on_x11() {
        let (out, code, captured, args) = run_with_writer("xclip", None);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("clipboard: xclip"), "{out}");
        assert_eq!(captured, "418932", "the writer did not receive the code");
        assert_eq!(args, "-selection\nclipboard\n");
    }

    #[test]
    fn auto_copies_through_the_available_x11_or_wayland_writer() {
        for (name, expected_args) in [
            ("xsel", "--clipboard\n--input\n"),
            ("wl-copy", ""),
        ] {
            let (out, code, captured, args) = run_with_writer(name, None);
            assert_eq!(code, 0, "{name}: {out}");
            assert!(out.contains(&format!("clipboard: {name}")), "{out}");
            assert_eq!(captured, "418932", "{name} did not receive the code");
            assert_eq!(args, expected_args, "{name} received the wrong arguments");
        }
    }

    #[test]
    fn linux_writers_can_be_selected_explicitly() {
        for name in ["xclip", "xsel", "wl-copy"] {
            let (out, code, captured, _) = run_with_writer(name, Some(name));
            assert_eq!(code, 0, "{name}: {out}");
            assert_eq!(captured, "418932", "{name} did not receive the code");
        }
    }
}

/// The phone-link tests, driven by `tests/fake-adb.sh`: a link that is down, then up, so
/// the waiting loop, the give-up deadline and the freshness window are all exercised without
/// a real phone. Unix only, because the stand-in is a shell script.
#[cfg(unix)]
mod phone_link {
    use super::*;
    use std::path::PathBuf;

    /// Call counters live under ./target, the only place this project writes.
    fn state(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("tests")
            .join("fake-adb");
        std::fs::create_dir_all(&dir).expect("create the test state directory");
        let path = dir.join(format!("{name}.count"));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(format!("{}.sms", path.display()));
        path
    }

    fn scripted(name: &str, down: &str, empty: &str, age_ms: &str) -> Command {
        let mut c = Command::new(bin());
        c.env("FAKE_ADB_STATE", state(name))
            .env("FAKE_ADB_DOWN", down)
            .env("FAKE_ADB_EMPTY", empty)
            .env("FAKE_ADB_AGE_MS", age_ms);
        c
    }

    fn run_scripted(
        args: &[&str],
        name: &str,
        down: &str,
        empty: &str,
        age_ms: &str,
    ) -> (String, i32) {
        let out = scripted(name, down, empty, age_ms)
            .args(args)
            .output()
            .expect("run otp-bridge");
        let mut text = String::from_utf8_lossy(&out.stdout).to_string();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        (text, out.status.code().unwrap_or(-1))
    }

    fn collected(mut child: std::process::Child) -> String {
        let _ = child.wait();
        let mut out = String::new();
        if let Some(mut pipe) = child.stdout.take() {
            let _ = pipe.read_to_string(&mut out);
        }
        out
    }

    /// A sign-in that arrives as a pair: the code, then a newer notice from the same
    /// sender. The code is then not the newest row in the inbox, so a poll that read only
    /// the newest message would read the notice, ignore it, and never see the code at all -
    /// on this poll or any later one. This is what pins `source::POLL_WINDOW` above one.
    #[test]
    fn a_code_that_is_not_the_newest_message_still_gets_copied() {
        let mut c = scripted("pair", "0", "1", "0");
        c.env("FAKE_ADB_PAIR", "1");
        let mut child = c
            .args([
                "arm",
                "--adb",
                "tests/fake-adb.sh",
                "--dry-run",
                "--no-notify",
                "--interval",
                "0",
                "--max-wait",
                "30",
                "-v",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn otp-bridge");
        std::thread::sleep(std::time::Duration::from_millis(1_500));
        let _ = child.kill();
        let out = collected(child);
        assert!(
            out.contains("418932 — would copy (dry run)"),
            "the code was missed because a newer notice sat on top of it: {out}"
        );
        assert!(
            out.contains("no 6-digit code from Microsoft"),
            "the newer notice should be read and ignored, not skipped: {out}"
        );
        // Both rows are re-read on every poll; each must still be handled exactly once.
        assert_eq!(
            out.matches("would copy").count(),
            1,
            "a re-read message was copied twice: {out}"
        );
    }

    /// The arm of a session that starts with no phone at all: it must wait, find the phone
    /// on its own, take its baseline from the empty inbox, and then copy the real code.
    #[test]
    fn arming_with_no_phone_waits_and_resumes_by_itself() {
        let mut child = scripted("resumes", "1", "1", "0")
            .args([
                "arm",
                "--adb",
                "tests/fake-adb.sh",
                "--dry-run",
                "--no-notify",
                "--interval",
                "0",
                "--max-wait",
                "30",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn otp-bridge");
        std::thread::sleep(std::time::Duration::from_millis(4_000));
        let _ = child.kill();
        let out = collected(child);
        assert!(out.contains("no usable phone yet"), "{out}");
        assert!(out.contains("phone back: FAKE0001 device"), "{out}");
        assert!(
            out.contains("baseline: 0 message(s) already in the inbox are ignored"),
            "{out}"
        );
        assert!(
            out.contains("otp from Microsoft -- 418932 would copy (dry run)"),
            "{out}"
        );
        let back = out.find("phone back").expect("the phone back line");
        let copied = out.find("would copy").expect("the copy line");
        assert!(
            back < copied,
            "the code was handled before the phone came back: {out}"
        );
    }

    /// A bounded wait has to end, with the documented exit code, and copy nothing.
    #[test]
    fn waiting_for_a_phone_gives_up_at_max_wait() {
        let (out, code) = run_scripted(
            &[
                "arm",
                "--adb",
                "tests/fake-adb.sh",
                "--dry-run",
                "--no-notify",
                "--max-wait",
                "1",
            ],
            "gives_up",
            "50",
            "1",
            "0",
        );
        assert_eq!(code, 3, "{out}");
        assert!(out.contains("no usable phone yet"), "{out}");
        assert!(out.contains("giving up (--max-wait)"), "{out}");
        assert!(!out.contains("would copy"), "{out}");
    }

    /// The safety net for a phone that comes back late: an old code is refused, loudly.
    #[test]
    fn a_day_old_code_from_the_phone_is_refused_and_explained() {
        let (out, code) = run_scripted(
            &[
                "arm",
                "--adb",
                "tests/fake-adb.sh",
                "--once",
                "--dry-run",
                "--no-notify",
            ],
            "stale",
            "0",
            "0",
            "86400000",
        );
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("not copied:"), "{out}");
        assert!(out.contains("1 day old"), "{out}");
        assert!(out.contains("--max-age"), "{out}");
        assert!(!out.contains("would copy"), "{out}");
    }

    #[test]
    fn the_freshness_window_can_be_switched_off() {
        let (out, code) = run_scripted(
            &[
                "arm",
                "--adb",
                "tests/fake-adb.sh",
                "--once",
                "--dry-run",
                "--no-notify",
                "--max-age",
                "0",
            ],
            "no_window",
            "0",
            "0",
            "86400000",
        );
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("would copy (dry run)"), "{out}");
    }

    /// --once is the testing mode: a single pass, so there is nothing to wait for.
    #[test]
    fn once_mode_still_fails_fast_when_the_phone_is_missing() {
        let (out, code) = run_scripted(
            &[
                "arm",
                "--adb",
                "tests/fake-adb.sh",
                "--once",
                "--dry-run",
                "--no-notify",
            ],
            "once_no_phone",
            "2",
            "0",
            "0",
        );
        assert_eq!(code, 3, "{out}");
        assert!(out.contains("cannot read messages"), "{out}");
    }

    #[test]
    fn a_missing_fixture_file_is_a_setup_error() {
        let (out, code) = run(&[
            "arm",
            "--fixture",
            "tests/fixtures/definitely-not-here.txt",
            "--once",
            "--dry-run",
        ]);
        assert_eq!(code, 2, "{out}");
        assert!(out.contains("cannot read messages"), "{out}");
    }

    #[test]
    fn silly_durations_are_usage_errors() {
        let (out, code) = run(&["arm", "--max-age", "banana"]);
        assert_eq!(code, 2, "{out}");
        assert!(out.contains("--max-age wants seconds"), "{out}");

        let (out, code) = run(&["arm", "--max-wait", "999999"]);
        assert_eq!(code, 2, "{out}");
        assert!(out.contains("--max-wait is at most a day"), "{out}");
    }
}
