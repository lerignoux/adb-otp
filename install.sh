#!/usr/bin/env bash
# Install otp-bridge, plus an `otp` name you can actually type, into the right shell config.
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
echo "installed $dest_dir/otp-bridge (and $dest_dir/otp -> otp-bridge)"

# Which shell config to touch: the shell the user actually logs into, not a guess.
case "$(basename "${SHELL:-/bin/sh}")" in
  zsh) rc="$HOME/.zshrc" ;;
  bash) rc="$HOME/.bashrc" ;;
  fish) rc="$HOME/.config/fish/config.fish" ;;
  *) rc="$HOME/.profile" ;;
esac

if [[ ":$PATH:" != *":$dest_dir:"* ]] && ! grep -q "$dest_dir" "$rc" 2>/dev/null; then
  mkdir -p "$(dirname "$rc")"
  if [[ $rc == *fish* ]]; then
    printf '\n# otp-bridge\nset -gx PATH $HOME/.local/bin $PATH\n' >>"$rc"
  else
    printf '\n# otp-bridge: SMS sign-in code to clipboard\nexport PATH="$HOME/.local/bin:$PATH"\n' >>"$rc"
  fi
  echo "added $dest_dir to PATH in $rc"
fi

echo "activate in this shell:  source $rc      (or just: $dest_dir/otp arm)"
"$dest_dir/otp-bridge" doctor || true
