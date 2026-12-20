# sr export

Regenerate Cargo files from the native project. Use `--check` first to detect drift without writing.

1. Run `sr --format json export --check`. Add `--locked` to refuse a required lock change.
2. Read all `export` records by `file`. Check `status` (`fresh`, `stale`, `missing`, `untracked`) and optional `line`.
3. Require exit 0, no errors, `export-check.applies=true` and a fresh result for each expected tracked file.
   `applies=false` means Git tracks no export files. `processes` counts Git processes.
4. On `SR3013`, inspect the reported files. Save manual changes before regenerating. A legacy `rust-toolchain` can require separate action.
5. After approval, edit `subrosa.toml` and run `sr --format json export [--locked]`.
   Review each `written` or `unchanged` status and the diff. Repeat the check.
6. Run `cargo metadata --locked --format-version 1` and the original Cargo build and tests.
   Compare sources, dependency edges, artifacts and named outcomes with the baseline. Report any difference.
