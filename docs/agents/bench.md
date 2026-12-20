# sr bench

Run benchmarks in a native project with `sr --format json bench --locked [-- ARGS...]`.
Apply the [shared options](build-inputs.md). Confirm the measurement scope, host and budget before starting.

The default profile is `bench`. `--release` selects `release` instead.
Subrosa builds benchmark targets first. It runs each alone under its resource coordinator.
The harness receives `--bench` before the arguments after `--`.

Require build success and the expected benchmark runs. Inspect each `test` record's `harness` and `status`, the `tests` summary and final exit.
`SR5017` indicates a failed run. Report measurement data from the harness separately from compiler reuse.
