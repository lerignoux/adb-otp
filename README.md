# ADB OTP

## Getting started

To make it easy for you to get started with GitLab, here's a list of recommended next steps.

Already a pro? Just edit this README.md and make it your own. Want to make it easy? [Use the template at the bottom](#editing-this-readme)!

## Add your files

* [Create](https://docs.gitlab.com/user/project/repository/web_editor/#create-a-file) or [upload](https://docs.gitlab.com/user/project/repository/web_editor/#upload-a-file) files
* [Add files using the command line](https://docs.gitlab.com/topics/git/add_files/#add-files-to-a-git-repository) or push an existing Git repository with the following command:

```bash
cd existing_repo
git remote add origin https://example.com/your/repository.git
git branch -M main
git push -uf origin main
```

## Integrate with your tools

## Collaborate with your team

* [Invite team members and collaborators](https://docs.gitlab.com/user/project/members/)
* [Create a new merge request](https://docs.gitlab.com/user/project/merge_requests/creating_merge_requests/)
* [Automatically close issues from merge requests](https://docs.gitlab.com/user/project/issues/managing_issues/#closing-issues-automatically)
* [Enable merge request approvals](https://docs.gitlab.com/user/project/merge_requests/approvals/)
* [Set auto-merge](https://docs.gitlab.com/user/project/merge_requests/auto_merge/)

## Test and Deploy

Use the built-in continuous integration in GitLab.

* [Get started with GitLab CI/CD](https://docs.gitlab.com/ci/quick_start/)
* [Analyze your code for known vulnerabilities with Static Application Security Testing (SAST)](https://docs.gitlab.com/user/application_security/sast/)
* [Deploy to Kubernetes, Amazon EC2, or Amazon ECS using Auto Deploy](https://docs.gitlab.com/topics/autodevops/requirements/)
* [Use pull-based deployments for improved Kubernetes management](https://docs.gitlab.com/user/clusters/agent/)
* [Set up protected environments](https://docs.gitlab.com/ci/environments/protected_environments/)

***

# Editing this README

When you're ready to make this README your own, just edit this file and use the handy template below (or feel free to structure it however you want - this is just a starting point!). Thanks to [makeareadme.com](https://www.makeareadme.com/) for this template.

## Suggestions for a good README

Every project is different, so consider which of these sections apply to yours. The sections used in the template are suggestions for most open source projects. Also keep in mind that while a README can be too long and detailed, too long is better than too short. If you think your README is too long, consider utilizing another form of documentation rather than cutting out information.

## Name
Choose a self-explaining name for your project.

## Description
Let people know what your project can do specifically. Provide context and add a link to any reference visitors might be unfamiliar with. A list of Features or a Background subsection can also be added here. If there are alternatives to your project, this is a good place to list differentiating factors.

## Badges
On some READMEs, you may see small images that convey metadata, such as whether or not all the tests are passing for the project. You can use Shields to add some to your README. Many services also have instructions for adding a badge.

## Visuals
Depending on what you are making, it can be a good idea to include screenshots or even a video (you'll frequently see GIFs rather than actual videos). Tools like ttygif can help, but check out Asciinema for a more sophisticated method.

## Installation
Within a particular ecosystem, there may be a common way of installing things, such as using Yarn, NuGet, or Homebrew. However, consider the possibility that whoever is reading your README is a novice and would like more guidance. Listing specific steps helps remove ambiguity and gets people to using your project as quickly as possible. If it only runs in a specific context like a particular programming language version or operating system or has dependencies that have to be installed manually, also add a Requirements subsection.

## Usage
Use examples liberally, and show the expected output if you can. It's helpful to have inline the smallest example of usage that you can demonstrate, while providing links to more sophisticated examples if they are too long to reasonably include in the README.

## Support
Tell people where they can go to for help. It can be any combination of an issue tracker, a chat room, an email address, etc.

## Roadmap
If you have ideas for releases in the future, it is a good idea to list them in the README.

## Contributing
State if you are open to contributions and what your requirements are for accepting them.

For people who want to make changes to your project, it's helpful to have some documentation on how to get started. Perhaps there is a script that they should run or some environment variables that they need to set. Make these steps explicit. These instructions could also be useful to your future self.

You can also document commands to lint the code or run tests. These steps help to ensure high code quality and reduce the likelihood that the changes inadvertently break something. Having instructions for running tests is especially helpful if it requires external setup, such as starting a Selenium server for testing in a browser.

## Authors and acknowledgment
Show your appreciation to those who have contributed to the project.

## License
For open source projects, say how it is licensed.

## Project status
If you have run out of energy or time for your project, put a note at the top of the README saying that development has slowed down or stopped completely. Someone may choose to fork your project or volunteer to step in as a maintainer or owner, allowing your project to keep going. You can also make an explicit request for maintainers.
=======
# otp-bridge

Copy the six-digit sign-in code from an SMS on your Android phone straight to the
Windows clipboard, while you are mid-login — so you paste it yourself instead of
reading digits off a phone and typing them into a browser.

It watches your inbox while armed, prints the code, and puts it on the clipboard.
**It never types, clicks, submits, or touches the sign-in window.**

```
$ ./bin/otp arm
armed: watching adb.exe device R5CT123ABC since 2026-12-07 09:03:11 — 5 message(s) already in the inbox are ignored, Ctrl+C to stop
otp from Microsoft -- 418932 code copied            ← 2 s after the SMS lands; Ctrl+V in the browser
^C
```

## Should you be running this?

The one-time code is the multi-factor control. This tool keeps the human in
the loop — it only moves digits from one screen to another, you still decide when they
are used, and possession stays with your phone (which is what you said the phone is: an
auth key you carry). It does not weaken the control the way, say, a server-side
forwarder that always holds the code would.

If your MDM or security policy forbids USB debugging or tooling next to MFA, ask first.
Run it on your own devices, on your own account, and keep it local: nothing here leaves
the machine.

## Requirements

| Piece | What you need |
|---|---|
| Host | WSL2 distro (Ubuntu) with interop enabled — the tool calls `adb.exe`, `clip.exe`, `powershell.exe` from Linux |
| Windows | `adb` (platform-tools) already working, phone authorised by USB debugging |
| Phone | Any Android with the stock SMS app; **verified on Galaxy S24 (SM-S9210), Android 17**: `adb` can read the SMS provider |
| Build | Rust ≥ 1.61, but use `rustup` stable: the distro's own cargo package is too old (and chokes on a modern `~/.cargo/config.toml`) |
| Nothing else | Zero crates — the build works offline (see `docs/adr/0002-std-only-rust.md`) |

## Build (inside your WSL distro)

```bash
# toolchain, once
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
source "$HOME/.cargo/env"
```

`make build` produces a **statically linked** release binary, so the same file runs on
Ubuntu 22.04 and 24.04. Then run it from here:

```bash
./bin/otp doctor
./bin/otp arm
```

### Footprint

There is **no install step** on purpose (`docs/adr/0004-no-install-step-output-lives-in-bin.md`):

- the project writes only `./target` (cargo) and `./bin` (the binary) - both git-ignored;
- nothing goes to `~/.local/bin` or `/usr/local/bin`, no symlinks outside the folder, no
  `~/.zshrc` / `~/.bashrc` edits, no aliases; if you want the short name `otp`, alias it in
  your own config - that is your call, not the project's;
- the only thing outside the folder is the Rust toolchain you install deliberately
  (`~/.rustup`, `~/.cargo`). The crate has **zero dependencies**, so cargo downloads no
  registry data at all: `cargo test --offline` passes;
- the program writes no files ever - stdout plus one clipboard write. No logs, no state.

Uninstalling: delete the folder (`make clean` removes `./target` and `./bin` first).

`make demo` prints the log lines against the sample fixtures, changing nothing.

## First run

```bash
./bin/otp doctor
```

```
PASS adb: /mnt/c/Users/you/tools/android-sdk/platform-tools/adb.exe
PASS device: RFCY0000000            device product:e1qzhx model:SM_S9210 device:e1q transport_id:3
PASS sms: provider readable, 1 newest message(s) reachable
PASS clipboard: ClipExe
PASS notify: notify-send (a test notification was just shown)
  #1844 Microsoft @ 2026-12-08 01:30:21 — 1 candidate(s)
ready: run `./bin/otp arm`
```

That `PASS sms` line is the one that matters: it answers whether your Android lets `adb`
see the SMS provider at all. If it says `FAIL sms`, see *SMS access denied* below.

## Daily use

```bash
./bin/otp arm            # start watching (terminal stays open)
./bin/otp arm -v         # same, with timestamps and the messages it ignored
./bin/otp status         # one line: what it sees, no watching
./bin/otp doctor         # full health check when something stopped working
```

If you want the bare name, put it in your own shell config - that is deliberately not the
project's job: `alias otp="$PWD/bin/otp"`.

Start `./bin/otp arm` a moment before you sign in. When the SMS arrives you get
`otp from <sender> -- <code> code copied` about two seconds later, the code is already
on the clipboard, and you `Ctrl+V` into the page and validate. `Ctrl+C` (or `SIGTERM`)
stops it.

## What it will and will not copy

| Situation | Behaviour |
|---|---|
| Message already in the inbox when you armed | **never copied** — it is baseline |
| Message that arrives after arming, exactly one 6-digit run | copied |
| Same message seen twice | copied once (`Claimed message`) |
| Message with two different 6-digit runs | **bail**: nothing copied, `-v` says why |
| Message with no 6-digit run (card alerts, 2FA apps, links) | ignored (`-v` says so) |
| Seven digits, five digits, `1,234,567`, a phone number | not a code |
| Several messages at once | all copied, oldest first, so the newest code ends up on the clipboard |
| Phone unplugged / unauthorised | `phone lost: …`, session ends, exit 3 |

## Log lines (stdout only)

| Level | Line |
|---|---|
| default | `otp from <sender> -- <code> code copied` |
| `-v` | `sms from <sender> @ <YYYY-MM-DD HH:MM:SS UTC> -- <code> — code copied` |
| `-v` | skips: `no 6-digit code from <sender> @ <time> (ignored)`, `ambiguous: 2 different 6-digit codes …` |
| `-vv` | raw `adb` invocations and output, message bodies |
| dry run | `would copy (dry run)` instead of `code copied` |

No file is ever written: the codes and the whole history live in your terminal
scrollback and die with it. Do not `tee` the output somewhere permanent by accident.

## Desktop notification

Each copied code also raises a notification titled `otp-bridge` with the text
**`OTP received: 418932`**, so you do not have to watch the terminal while you sign in.

| `--notify` | Backend | Needs |
|---|---|---|
| `auto` *(default)* | `notify-send`, else the PowerShell balloon, else the terminal bell | nothing extra |
| `notify-send` | WSLg forwards it to a Windows toast | `libnotify-bin` **and** a dbus session in the distro |
| `powershell` | `NotifyIcon` balloon tip → Windows notification | nothing (ships with Windows) |
| `bell` | terminal bell | nothing — and the code never leaves the terminal |
| `none`, `--no-notify` | nothing | - |

* The first notification of a session is shown **and waited for**, so a backend that is
  installed but cannot reach the desktop is caught rather than silently ignored:
  `notification: notify-send cannot show one (…); using terminal bell instead`. `doctor`
  runs the same check with a harmless test notification, and reports
  `WARN notify: … could not show one` rather than a false `PASS`.
* Notification failures never affect the copy itself.
* Helpers are spawned, never blocked on, so a notification cannot delay a code; each lives
  ~6 s, because a balloon tip disappears when its process exits.
* **Decide on purpose**: a toast is readable by anyone near your screen and stays in Windows
  Notification centre until you dismiss it, which is storage outside this tool's "nothing on
  disk" rule. If that bothers you, `--notify bell` (you hear it, the code stays in the
  terminal) or `--notify none`.

## Options

| Option | Meaning |
|---|---|
| `--interval <sec>` | poll period, default `2` (accept `10s`) |
| `--limit <n>` | newest messages read per poll, default `5` |
| `--adb <path>` / `OTP_ADB` | which adb to use; default search order `adb.exe`, then `adb` |
| `--serial <serial>` | which device, when more than one is attached |
| `--clipboard <how>` | `auto` (default) \| `clip` \| `powershell` \| `none` |
| `--notify <how>` / `--no-notify` | `auto` (default) \| `notify-send` \| `powershell` \| `bell` \| `none` |
| `--fixture <file>` | read messages from a file instead of a phone (see below) |
| `--once` | single pass, treating the inbox as new — testing and demos |
| `--dry-run` | log what would be copied, write nothing |
| `-v`, `-vv` | detail levels |

Exit codes: `0` stopped or finished cleanly · `2` usage/setup · `3` phone or source lost ·
`4` clipboard write failed.

## Testing without a phone

```bash
# toolchain, once
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
source "$HOME/.cargo/env"
```

The CLI tests drive the real decision path through a fixture source and `--dry-run`, so
`arm` is covered with no device, no adb and no clipboard. Sample fixtures live in
`tests/fixtures/` (`microsoft`, `portal`, `ambiguous`, `no_code`). To replay your own
captured inbox:

```bash
./bin/otp arm --fixture /path/to/captured.txt --once --dry-run -v
```

Fixture records are `id:` / `date:` / `address:` / `body:` blocks separated by `---`.
Anything you drop in `fixtures/real/` is git-ignored, so real captures never get
committed.

## Troubleshooting

```bash
# toolchain, once
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
source "$HOME/.cargo/env"
```

Better: install rustup below - you get a cargo that understands `sparse`, and a rustc new
enough for this crate (`rust-version = 1.61`).

**`FAIL adb: no adb found`** — interop is off or platform-tools is not on the Windows
`PATH`. Check from the distro: `adb.exe version`. If only a Windows path works, use
`--adb /mnt/c/platform-tools/adb.exe` or `export OTP_ADB=...`.

**`FAIL sms: … permission denied` (Android 14+, Samsung)** — the device refused to let
`adb` query `content://sms`. That is the known weak point of this design. Try: revoke and
re-grant the USB-debugging authorization, enable *Show SMS content provider* / keep the
stock Messages app as default, and re-run `doctor`. If your Android simply will not
allow it, the fallback is an on-phone forwarder app pushing messages to the PC — that is
a design change, not a flag (see `docs/adr/0001-windows-adb-via-wsl-interop.md`).

**`FAIL clipboard: no clipboard writer available`** — no `clip.exe` reachable. Use
`--clipboard powershell` (`Set-Clipboard`, ~1 s slower) or re-enable interop.

**`phone lost after 3 failed reads`** — cable, sleep, or the debugging prompt was
dismissed. `./bin/otp doctor` tells you which.

**Two devices** — `./bin/otp arm --serial R5CT123ABC`.

**Busy feel** — each poll is one short `adb.exe` call; raise `--interval 5` if that
bothers your machine.

## Design reading

- `GLOSSARY.md` — the words this tool uses (armed session, baseline, candidate, bail, copy).
- `docs/adr/0001` — why the phone is reached through the Windows adb, not usbipd or a container.
- `docs/adr/0002` — why there are no dependencies.
- `docs/adr/0003` — why it stops at the clipboard.
- `docs/adr/0004` — why the installer never edits your shell config.
