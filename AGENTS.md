# Project rules for otp-bridge

## Footprint: nothing outside this folder
- The project writes only `./target` (cargo) and `./bin` (the runnable binary). Both are git-ignored.
- **No install step.** No `~/.local/bin`, no `/usr/local/bin`, no symlinks outside the folder, and never any shell config (`~/.zshrc`, `~/.bashrc`) or aliases. Users run `./bin/otp arm` from here.
- The only things outside the folder are what the operator installs themselves: the Rust toolchain (`~/.rustup`, `~/.cargo`). The crate has zero dependencies, so cargo needs no registry data at all (`cargo test --offline` proves it).
- The program itself writes no files, ever: stdout only, plus one clipboard write. No logs, no state, no history on disk.

## Build and run location
Build and run inside the WSL distro (not in a container): the tool calls `adb.exe`, `clip.exe` and `powershell.exe` through WSL interop, so it needs the Windows-integrated environment.

## Style
- Rust, standard library only: adding a crate needs a reason (see `docs/adr/0002-std-only-rust.md`).
- Commits: `AI - <subject>`; one concern per commit.
