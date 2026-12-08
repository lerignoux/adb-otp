# Everything this project writes stays inside this folder: ./target (cargo) and ./bin (the
# runnable binary). Both are git-ignored. Build and run here, in your WSL distro, so the
# adb.exe / clip.exe interop calls work.
BIN := otp-bridge
export RUSTFLAGS := -C target-feature=+crt-static

.PHONY: help build test fmt lint check demo doctor status arm clean

help:
	@awk 'BEGIN {FS=":.*?## "} /^[a-z-]+:.*?## / {printf "  %-8s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: ## static release build, then expose it as ./bin/otp-bridge and ./bin/otp
	cargo build --release
	@mkdir -p bin
	@cp -f target/release/$(BIN) bin/$(BIN)
	@ln -sf $(BIN) bin/otp
	@echo "run it:  ./bin/otp arm"

test: ## unit tests + fixture-driven CLI tests, no phone needed
	cargo test

fmt: ## format with rustfmt (needs: rustup component add rustfmt)
	cargo fmt

lint: ## clippy with warnings as errors (needs: rustup component add clippy)
	cargo clippy --all-targets -- -D warnings

check: fmt lint test ## the whole gate before committing

demo: build ## print the log lines against the sample fixtures, changing nothing
	./bin/$(BIN) arm --fixture tests/fixtures/microsoft.txt --once --dry-run -v
	./bin/$(BIN) arm --fixture tests/fixtures/ambiguous.txt --once --dry-run -v

doctor: build ## is adb, the device, the SMS provider and the clipboard all reachable?
	./bin/$(BIN) doctor

status: build ## one line about what it currently sees
	./bin/$(BIN) status

arm: build ## watch for new SMS and copy each sign-in code (Ctrl+C to stop)
	./bin/$(BIN) arm

clean: ## delete the build output - the only files this project ever writes
	cargo clean
	rm -rf bin
