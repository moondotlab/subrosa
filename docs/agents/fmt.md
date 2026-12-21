# sr fmt

Run `sr --format json fmt --check` to check a native workspace without edits. The default scope is `--workspace`.

The native formatter is the default. To use the project toolchain's rustfmt, set `engine = "rustfmt"` under `[format]` in the root `subrosa.toml`.
The editor and `sr fmt` use the nearest configuration from the crate root's directory up to the workspace root.
`SR8202` identifies an unsupported native setting or edition. `SR2005` reports a missing rustfmt.

Inspect each `format` record by `package`, `crate`, `kind` and `path`.
Null `drift` means no difference. Otherwise the value identifies the diff. `SR5018` reports formatting drift.
With write permission, run `sr fmt` to rewrite files. Review the diff and require a clean check with exit 0.

For one buffer, use `sr --format json fmt --stdin PATH`. Send the source on stdin.
Read `formatted.path` and `formatted.text`. Use `.` for the current directory.
Outside a project, the native formatter uses the nearest configuration.
`--check` conflicts with `--stdin` (`SR0005`). A Cargo-only checkout gives `SR1010`.
