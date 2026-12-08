# The installer never edits your shell config

Installers routinely append aliases and `PATH` lines to `~/.bashrc` or `~/.zshrc`, which silently rewrites a file the operator owns and curates. `install.sh` therefore writes exactly one thing - the binary and its `otp` symlink into the install directory (default `~/.local/bin`, override with `DEST=...`) - and if that directory is not on `PATH` it *prints* the alternatives (by path, a one-off `export`, or `sudo DEST=/usr/local/bin`) rather than picking one for you.

## Consequences

A fresh install may leave `otp` unresolvable until the operator chooses how to put it on `PATH`; the trade is accepted on purpose. Shell config edits stay a human decision, and the tool itself never needs a shell at all - it calls `adb.exe`/`clip.exe` directly.
