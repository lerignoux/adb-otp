# Std-only Rust: no dependencies

`otp-bridge` uses only the Rust standard library. Keeping the crate dependency-free allows `cargo build --offline` and `cargo test --offline` without registry access.

## Consequences

Digit-run scanning, timestamp formatting and PATH lookup are hand-written (each about 20 lines, each unit-tested), and any future feature that needs real parsing or native APIs must justify adding a dependency.

With no dependencies, the build needs no registry at all and works with offline Cargo commands.
