#!/usr/bin/env bash
# Install otp-bridge into ~/.local/bin and alias it as 'otp'.
set -euo pipefail

src=${1:-target/release/otp-bridge}
dest_dir=${DEST:-$HOME/.local/bin}

if [[ ! -x $src ]]; then
  echo "error: $src not found - run 'make static' first" >&2
  exit 1
fi

mkdir -p "$dest_dir"
install -m 755 "$src" "$dest_dir/otp-bridge"
echo "installed $dest_dir/otp-bridge"

rc="$HOME/.bashrc"
if [[ -f $rc ]] && ! grep -qs "alias otp=" "$rc"; then
  printf '\n# otp-bridge: SMS sign-in code to clipboard\nalias otp="%s/otp-bridge"\n' "$dest_dir" >> "$rc"
  echo "added: alias otp=\"$dest_dir/otp-bridge\" to $rc (open a new shell, or run: source $rc)"
fi

"$dest_dir/otp-bridge" doctor || true
