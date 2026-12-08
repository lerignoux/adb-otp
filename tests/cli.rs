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
    let (out, code) = run(&["arm", "--clipboard", "xclip"]);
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
