# ADB OTP

Copies the six-digit sign-in code from an SMS on your Android phone to the desktop
clipboard (Windows, X11 or Wayland) while you are mid-login, so you paste it instead of typing digits off a phone.

```
$ ./bin/otp arm
armed: watching adb.exe device RFCY0000000 since 2026-12-08 09:03:11 — Ctrl+C to stop
baseline: 5 message(s) already in the inbox are ignored
otp from Microsoft -- 418932 code copied     ← ~2 s after the SMS lands; Ctrl+V in the browser
```

It only moves the code to the clipboard: **it never types, clicks, submits, or touches the
sign-in window**, and you stay the one who decides where the code goes. It writes no files:
stdout only, and the history ends with the terminal.

## Requirements

| | |
|---|---|
| Where | native Linux, or WSL2 for phone access through Windows `adb.exe` |
| Clipboard | Windows: `clip.exe`/`powershell.exe`; X11: `xclip` or `xsel`; Wayland: `wl-copy` |
| Windows adb | `adb` (platform-tools) already working, phone approved for USB debugging |
| Phone | stock Android SMS app; verified on Galaxy S24 (SM-S9210), Android 17 |
| Build | `rustup` stable (distro cargo packages are too old). Zero crates, builds offline |

## Build and run

In the project folder (native Linux or WSL):

```bash
# toolchain, once
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
source "$HOME/.cargo/env"
make build
./bin/otp arm
```

Phone access still uses Windows adb through WSL. Clipboard writes use the active desktop:
`clip.exe` or PowerShell in WSL, `xclip`/`xsel` on X11, and `wl-copy` on Wayland.

Other `make` targets: `fmt` (rustfmt, rewrites), `fmt-check` (rustfmt, only reports), `lint`
(clippy, `-D warnings`), `check` (= `fmt-check` + `lint` + `test`, i.e. what CI runs), `windows`
(compile-check the MSVC target), `demo`, `status`, `arm`, `clean`. `fmt`/`lint` need
`rustup component add rustfmt clippy`, `windows` needs `rustup target add x86_64-pc-windows-msvc`.
Everything the build writes is `./target` and
`./bin`, both git-ignored: no install step, no `PATH` or shell-config edits, nothing
outside this folder except the Rust toolchain you install yourself.

## What it copies

| Situation | Result |
|---|---|
| message already in the inbox when you armed | never copied |
| new message with exactly one 6-digit run | copied, oldest batch first so the newest code wins |
| same message seen again | copied once |
| a newer message lands on top of the code (the usual "new sign-in" notice) | the code is still copied: a poll reads the 5 newest messages, not just the newest |
| two different 6-digit runs in one message | nothing copied, `-v` says why |
| no 6-digit run (card alerts, links, 4- or 7-digit runs) | ignored |
| phone unplugged, asleep or unapproved | says so, waits, and resumes by itself when it returns | | phone back after a long gap | only copies what is still fresh (see `--max-age`) | | a code older than `--max-age` | **not** copied, and the refusal is printed |

Log line: `otp from <sender> -- <code> code copied`. Add `-v` for timestamps and the
ignored messages, `-vv` for raw `adb` output. Dry runs say `would copy (dry run)`.

## Notification

Each copied code raises a notification: `OTP received: 418932`. `auto` (default) uses
`notify-send` (WSLg toast), else a PowerShell balloon tip, else the terminal bell — the
first one is checked, and if a backend cannot reach the desktop it says so and switches.
A toast is visible to anyone nearby and stays in Windows Notification centre until dismissed,
so use `--notify bell` to keep the code in the terminal, or `--notify none`.

## Options

| Option | Meaning |
|---|---|
| `--interval <sec>` | poll period, default `2` (never below 0.2 s, never above 15 min) | | `--max-wait <sec>` | how long to wait for a phone that is not there; default `0` = keep waiting | | `--max-age <sec>` | never copy a message older than this; default `600`, `0` = no limit |
| `--adb <path>` / `OTP_ADB` | which adb; default `adb.exe` then `adb` |
| `--serial <serial>` | which device, if several are attached |
| `--clipboard <how>` | `auto` \| `clip` \| `powershell` \| `xclip` \| `xsel` \| `wl-copy` \| `none` |
| `--notify <how>` | `auto` \| `notify-send` \| `powershell` \| `bell` \| `none` (`--no-notify`) |
| `--fixture <file>` | read messages from a file instead of a phone |
| `--once` | one pass, treating the inbox as new (testing) |
| `--dry-run` | log what would be copied, change nothing |
| `-v`, `-vv` | detail levels |

Exit codes: `0` stopped cleanly · `2` usage/setup · `3` the `--max-wait` patience ran out (or no phone on a
one-shot `--once`/`doctor`/`status` pass) · `4` clipboard write failed.

## Troubleshooting

- **`FAIL adb`** — interop off, or platform-tools not on the Windows `PATH`. Check `adb.exe version`; else `--adb /mnt/c/.../adb.exe` or `export OTP_ADB=...`.
- **`FAIL sms: permission denied`** — the device is refusing `adb` access to the SMS provider. Revoke/re-grant the USB-debugging prompt, then re-run `doctor`; see `docs/adr/0001`.
- **`WARN notify: … could not show one`** — no desktop bus for `notify-send`; `--notify powershell` or `--notify bell`.
- **`FAIL clipboard`** — no writer for the active desktop. On X11 use `xclip` or `xsel`; on
  Wayland use `wl-copy`. In WSL, `clip.exe` and PowerShell remain available as fallbacks.
- **`no source location specified for source.<name>`** — cargo older than 1.68 cannot read the `sparse` key in `~/.cargo/config.toml`. Install rustup (or move that file aside: this crate has no dependencies, `cargo test --offline` passes).

## Testing without a phone

```bash
./bin/otp arm --fixture tests/fixtures/microsoft.txt --once --dry-run -v
```

Fixtures are `id:` / `date:` / `address:` / `body:` blocks separated by `---`; anything in
`fixtures/real/` is git-ignored so real captures never get committed.

## Design reading

`GLOSSARY.md` (armed session, baseline, phone loss, freshness window, candidate, bail, copy)
and five ADRs in `docs/adr/`: why the Windows adb, why no dependencies, why it stops at the
clipboard, why there is no install step, and why a lost phone is a state rather than an exit.
