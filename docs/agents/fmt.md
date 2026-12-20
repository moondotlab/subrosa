# sr fmt

Check a native workspace without editing files with `sr --format json fmt --check`. The default scope is `--workspace`.

Inspect each `format` record by `package`, `crate`, `kind` and `path`.
Null `drift` means no difference. Otherwise the value identifies a stored diff. `SR5018` reports formatting drift.
With write permission, run `sr fmt` to rewrite files. Review the diff and require a clean check with exit 0.

For one buffer, use `sr --format json fmt --stdin PATH`. Send the source on stdin.
Read `formatted.path` and `formatted.text`. Use `.` for the current directory.
`--check` conflicts with `--stdin` (`SR0005`). A Cargo-only checkout gives `SR1010`.
