# sr why rebuild

Run `sr --format json why rebuild CRATE` in the build's worktree. Use the crate name.

Read one `rebuild` record per matching action. Keep `crate`, `action`, `end` and optional `reason` and `input`.
`end="reused"` means the action reused a result. `end="ran"` with `reason="file"` names the changed input.
A null `end` gives no final outcome.

For scripts, query `build-script-build`. A reused compile can coexist with `end=ran` and `reason=impure` for execution.
On macOS, `input` can identify missing process records, the protected program and its interpreter. Preserve the reason.

The newest event log can predate the command or belong to another terminal.
Check [sr query timings](query-timings.md) against the original events. The rebuild records lack operation IDs.
If attribution is uncertain, report only the original command's results.
On `SR5008`, check the crate name and log. These records cannot explain individual test outcomes.
