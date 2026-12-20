# sr why reuse

Read the last recorded test selection in this workspace with a build from `main` after 0.3.0.

Run `sr --format json why reuse [SELECTOR...]` before another test run, including verification.
Match `operation` and `profile` to the intended run. Another terminal can replace the report.
The query reads history. It never checks current inputs or authorizes reuse.

- Without selectors, expect a `reuse` line per selected case and one `reuse-summary`.
  Check `selected`, `executed`, `reused`, `executed_by_reason` and the [verification counts](verify-test-reuse.md).
- With [test selectors](test.md), require one `reuse` line and no summary.
  On `SR5083`, list the selection and narrow the match with `package:`, `crate:` or `test:`.
- On `SR5082`, missing records or an operation mismatch, use the original test output. Report any gaps.

Keep `package`, `kind`, `crate`, `name`, `scope` and `outcome`. Read `previous` for the prior decision,
`execution` for what ran, `result` for future eligibility and `verification` for the comparison.
The recorded reason (`recorded`) and input name (`input`) can be null.

## Environment changes

For `variable-changed`, check `input`. For `environment-changed`, a process could read the whole environment.
Match `environment_group` to an `id` in `reuse-summary.environment_changes` within the same report.
For `sr --format json why reuse test:NAME`, read the group under `environment`.
In live test output, use `case.reuse.environment_group` and `tests.environment_changes`.

Each group gives `cases` and lists of `added`, `removed` and `changed` names. Subrosa omits the group when evidence is unavailable.
Never infer an unchanged environment from missing names. Reports omit values.
The local store keeps names and fingerprints. Someone with access can check guesses about values.
