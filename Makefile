# Build where you run it: inside your WSL distro, so adb.exe/clip.exe interop work.
BIN := otp-bridge

.PHONY: help build static test demo install clean

help:
	@awk 'BEGIN {FS=":.*?## "} /^[a-z-]+:.*?## / {printf "  %-8s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: ## debug build (fast)
	cargo build

static: ## release build, statically linked: runs on any glibc (Ubuntu 22.04/24.04, Debian)
	RUSTFLAGS="-C target-feature=+crt-static" cargo build --release

test: ## unit tests + fixture-driven CLI tests, no phone needed
	cargo test

demo: static ## show the log lines against the sample fixtures, touching nothing
	./target/release/$(BIN) arm --fixture tests/fixtures/microsoft.txt --once --dry-run -v
	./target/release/$(BIN) arm --fixture tests/fixtures/ambiguous.txt --once --dry-run -v

install: static ## install into ~/.local/bin (+ otp symlink); never edits your shell config
	./install.sh

clean:
	cargo clean
