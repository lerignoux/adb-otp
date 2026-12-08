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

Copies the six-digit sign-in code from an SMS on your Android phone to the Windows
clipboard while you are mid-login, so you paste it instead of typing digits off a phone.

```
$ ./bin/otp arm
armed: watching adb.exe device RFCY0000000 since 2026-12-08 09:03:11 — 5 message(s) already in the inbox are ignored, Ctrl+C to stop
otp from Microsoft -- 418932 code copied     ← ~2 s after the SMS lands; Ctrl+V in the browser
```

It only moves the code to the clipboard: **it never types, clicks, submits, or touches the
sign-in window**, and you stay the one who decides where the code goes. It writes no files:
stdout only, and the history ends with the terminal.

## Requirements

| | |
|---|---|
| Where | a WSL2 distro (interop must be on — the tool calls `adb.exe` and `clip.exe`) |
| Windows | `adb` (platform-tools) already working, phone approved for USB debugging |
| Phone | stock Android SMS app; verified on Galaxy S24 (SM-S9210), Android 17 |
| Build | `rustup` stable (distro cargo packages are too old). Zero crates, builds offline |

## Build and run

In the project folder, in WSL:

```bash
# toolchain, once
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
source "$HOME/.cargo/env"
```

Other `make` targets: `fmt` (rustfmt), `lint` (clippy, `-D warnings`), `check` (both plus
tests), `demo`, `status`, `arm`, `clean`. `fmt`/`lint` need `rustup component add rustfmt clippy`. Everything it writes is `./target` and
`./bin`, both git-ignored: no install step, no `PATH` or shell-config edits, nothing
outside this folder except the Rust toolchain you install yourself.

## What it copies

| Situation | Result |
|---|---|
| message already in the inbox when you armed | never copied |
| new message with exactly one 6-digit run | copied, oldest batch first so the newest code wins |
| same message seen again | copied once |
| two different 6-digit runs in one message | nothing copied, `-v` says why |
| no 6-digit run (card alerts, links, 4- or 7-digit runs) | ignored |
| phone unplugged or unauthorised | `phone lost: …`, exits 3 |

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
| `--interval <sec>` | poll period, default `2` |
| `--limit <n>` | newest messages read per poll, default `5` |
| `--adb <path>` / `OTP_ADB` | which adb; default `adb.exe` then `adb` |
| `--serial <serial>` | which device, if several are attached |
| `--clipboard <how>` | `auto` \| `clip` \| `powershell` \| `none` |
| `--notify <how>` | `auto` \| `notify-send` \| `powershell` \| `bell` \| `none` (`--no-notify`) |
| `--fixture <file>` | read messages from a file instead of a phone |
| `--once` | one pass, treating the inbox as new (testing) |
| `--dry-run` | log what would be copied, change nothing |
| `-v`, `-vv` | detail levels |

Exit codes: `0` stopped cleanly · `2` usage/setup · `3` phone or source lost · `4` clipboard
write failed.

## Troubleshooting

- **`FAIL adb`** — interop off, or platform-tools not on the Windows `PATH`. Check `adb.exe version`; else `--adb /mnt/c/.../adb.exe` or `export OTP_ADB=...`.
- **`FAIL sms: permission denied`** — the device is refusing `adb` access to the SMS provider. Revoke/re-grant the USB-debugging prompt, then re-run `doctor`; see `docs/adr/0001`.
- **`WARN notify: … could not show one`** — no desktop bus for `notify-send`; `--notify powershell` or `--notify bell`.
- **`FAIL clipboard`** — no `clip.exe` reachable; `--clipboard powershell`.
- **`no source location specified for source.<name>`** — cargo older than 1.68 cannot read the `sparse` key in `~/.cargo/config.toml`. Install rustup (or move that file aside: this crate has no dependencies, `cargo test --offline` passes).

## Testing without a phone

```bash
./bin/otp arm --fixture tests/fixtures/microsoft.txt --once --dry-run -v
```

Fixtures are `id:` / `date:` / `address:` / `body:` blocks separated by `---`; anything in
`fixtures/real/` is git-ignored so real captures never get committed.

## Design reading

`GLOSSARY.md` (armed session, baseline, candidate, bail, copy) and four ADRs in `docs/adr/`:
why the Windows adb, why no dependencies, why it stops at the clipboard, why there is no
install step.
