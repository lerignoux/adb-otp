#!/usr/bin/env bash
# Install otp-bridge (+ an `otp` name) into one directory. That is the only thing this writes.
#
# It deliberately does NOT touch your shell config: no ~/.zshrc, no ~/.bashrc, no aliases,
# no PATH edits. If the target directory is not already on your PATH, it says so and prints
# the one line you would have to add yourself - your shell config stays yours.
set -euo pipefail

src=${1:-target/release/otp-bridge}
dest_dir=${DEST:-$HOME/.local/bin}

if [[ ! -x $src ]]; then
  echo "error: $src not found - run 'make static' first" >&2
  exit 1
fi

mkdir -p "$dest_dir"
install -m 755 "$src" "$dest_dir/otp-bridge"
ln -sf otp-bridge "$dest_dir/otp" # `otp` is what people type
echo "installed: $dest_dir/otp-bridge  (and $dest_dir/otp -> otp-bridge)"

if [[ ":$PATH:" != *":$dest_dir:"* ]]; then
  echo
  echo "'$dest_dir' is not on your PATH, so 'otp' will not be found. Options, your choice:"
  echo "  1. call it by path:            $dest_dir/otp arm"
  echo "  2. for this shell only:        export PATH=\"$dest_dir:\$PATH\""
  echo "  3. install where PATH already is:  sudo DEST=/usr/local/bin ./install.sh"
  echo "  4. add the PATH line yourself, in whatever config you prefer:"
  echo "       export PATH=\"$dest_dir:\$PATH\""
fi

echo
"$dest_dir/otp-bridge" doctor || true
