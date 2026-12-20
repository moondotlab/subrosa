# sr test

Run `sr --format json test --locked [SELECTOR...] [-- ARGS...]` with the [shared options](build-inputs.md).
Pass harness arguments after `--`. The default selection includes library doctests.

## Select

- Bare words match name fragments. `package:`, `crate:` and `test:` match whole values with `*` as a wildcard.
  `kind:doctest` selects documentation tests. Match any term per key and all keys. Exclusions (`!` prefix) win. Quote shell metacharacters.
- `--failed` selects failures and tests without recorded outcomes (`SR5028`). `--since REV` selects affected units. `REV...` uses the merge base.
- `--no-run` builds test binaries without executing tests or compiling doctests.
  Combining it with `--no-capture`, `--junit`, `--failed`, `--seed`, `--verify-reuse`, `--bless` or `--coverage` gives `SR0005`.
- `--seed HEX` takes 1–16 hex digits. `--no-capture` shows libtest output. `--junit FILE` writes a report.
  `--coverage` writes `lcov`, `json` or `html` under `target/`.
- `--edits FILE` evaluates a candidate. Obtain write permission for `--accept` (passing edits) and `--bless` (compile-fail expectations).

## Test environment

On `main` after 0.3.0, repeat `--unset-env NAME` on `sr test` or `sr ci` to remove inherited test variables.
The names add to `[test] unset-env` in the root `subrosa.toml`. Builds keep their inputs.
Project and runner settings can supply values. Cargo ignores this setting after export.
Use nonempty names without `=` or NUL (`SR0004`). Windows ignores case. Omit `--no-run` (`SR0005`).
Keep the same options for verification. Read [sr why reuse](why-reuse.md) before rerunning.

## Read results

1. Keep each `case` by `package`, `crate`, `kind`, `name`, `outcome` and `reused`. Preserve duplicates.
   For passes, null `reused` means fresh. An object gives `origin`, Unix `time` in seconds and duration in `micros`.
   Case `status`, `duration` and `seed` can be null.
2. Each `test` run unit has zero or more cases. Keep `harness`, `class`, `status` and `counters`.
   Both records use microseconds for `duration`. Non-null `stdout` and `stderr` are output digests.
3. For ordinary execution, require one `tests` summary. Match `runs` to units and counts to cases.
   Report `passed`, `failed`, `ignored`, `filtered`, `unstarted` and `omitted` separately. Absent `omitted` means zero.
4. Reject missing expected cases, unfinished work, failures (`SR5077` case, `SR5017` run) and late errors.
   `SR5047` means no match. A build failure (`SR5003`) can follow a zero-case summary. Coverage remains unknown.
5. For `--verify-reuse`, apply [the verification rules](verify-test-reuse.md).

## Split a run

1. Save stdout from `sr --format json test --workspace --locked --plan --shards N` outside the Git worktree.
   Omit selectors, `--failed`, `--since`, `--bless` and `--no-run`. Repeat `--weights RECORD` for prior shard records.
2. Read `ci-plan.shards` and each `assignment.item` and `shard`. The limit defaults to 1. Recorded work can reduce the count.
3. Keep source and scope fixed. Replace planning options with `--partition K/N --plan-file PLAN --record RECORD`.
   Require `1 ≤ K ≤ N` and `N ≥ ci-plan.shards`. Use distinct record paths. Extra slots can exit 0 with `shard-end.items=0`.
4. Match `shard.plan` to `ci-plan.digest`. Require one successful `item-end` per assignment across all records.

`--bundle FILE` packages tests without running them. It excludes doctests and UI tests.
`--run-bundle FILE` runs a trusted bundle without compiling.
