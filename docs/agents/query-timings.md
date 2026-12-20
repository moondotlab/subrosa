# sr query timings

Run `sr --format json query timings` in the same worktree to read its newest event log.

Require exit 0. Match `timings.operation` and `generation` to the original [build records](build-inputs.md).
A fully reused build can leave an older log. Without a match, skip attribution.
`SR5001` can mean the store is missing. `SR5007` means no log is readable.

All durations use microseconds.

| Record | Fields |
| --- | --- |
| `timings` | `wall`, `tokens`, `compiled`, `reused`, `failed`, `skipped`, `test_runs`, `test_failures` |
| `critical` | Critical path in order. `action`, `crate`, `wait`, `run` |
| `slowest` | `action`, `crate`, `duration`, optional `codegen` |
| `wait` | `reason`, `count`, `total`. When present, `longest` and its `action` and `crate` |
| `token` | `token` and `busy` |

Only the human table includes rebuild reasons. For JSON, match [sr why rebuild](why-rebuild.md) by action number within the same log.
`codegen` estimates process time after metadata. The table shows this estimate as a percentage. Use a compiler profile to distinguish phases.

Waits can overlap. Use `wall` for elapsed time. Read individual test outcomes from [sr test](test.md).
