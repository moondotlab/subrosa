# sr fix

Use `sr --format json fix` only with permission to edit project files, including dependencies and policy.

Start with [sr query invariants](query-invariants.md). Preserve the original diff and use a disposable worktree for review.
Default scope is all members. Use `--package NAME` or `-p NAME` for one member. `--workspace` overrides that selection.
Match `--target TRIPLE` and `--profile NAME` or `--release`.
`--baseline` only adds exceptions for unused dependencies to the root manifest. It requires a policy decision.

Inspect each `fix.round`, `edits[]` by `path`, `base` and `digest`, and `fixes[]` by `code`, `file` and `change`.
Count changes only when `kept` is true. Check [lock changes](lock.md).
Require exit 0 and review the resulting diff even after failure. Verify affected contexts, tests and any [Cargo export](export.md).
Stop on unapproved changes. Preserve unrelated edits.
