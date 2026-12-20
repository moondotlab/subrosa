# sr cargo rustc

Run `sr cargo rustc --frozen --message-format json` when a tool requests `cargo rustc`.
Use [Cargo options](cargo.md) and the selectors, messages and success checks of [sr cargo build](cargo-build.md).

Trailing compiler arguments after `--` give `SR0004` and exit 101.
Stop if the caller requires them. Dropping them can change the artifact.
