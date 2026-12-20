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
- `--edits FILE` evaluates a candidate such as an [async helper](preinstantiate.md). Obtain write permission for `--accept` (passing edits) and `--bless` (compile-fail expectations).

## Test environment

Repeat `--unset-env NAME` on `sr test` or `sr ci` to remove inherited test variables.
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
   `SR5072` needs two failures alone and a pass after the named test with the same seed. Keep the failure.
5. For `--verify-reuse`, apply [the verification rules](verify-test-reuse.md).

## Split or bundle tests

Use [the shard procedure](ci.md) with `sr --format json test --workspace --locked` in place of `sr --format json ci --locked`.
For plans, shards and bundles, omit selectors, `--failed`, `--since`, `--bless` and `--no-run`.

1. `--bundle FILE` builds a test archive and plan without running tests. Accepts `--shards N` and repeated `--weights RECORD`.
   Omit `--plan`, `--partition`, `--plan-file` and `--record`. Neither bundle mode accepts `--coverage`, `--edits` or `--accept`.
2. On `SR5055`, run `sr test --workspace --locked kind:doctest kind:ui` separately for the workspace.
   `SR0018` means a test needs its build host. `SR5044` means the write failed.
3. On the matching host, run `sr --format json test --run-bundle FILE` with the same release and trusted archive.
   Omit build, selection and planning options. For shards, add `--partition K/N --record RECORD` and [verify the bundle](ci-verify.md).
   Stop on corruption (`SR5054`) or a release mismatch (`SR5036`).
