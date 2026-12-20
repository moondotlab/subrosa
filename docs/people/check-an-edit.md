# Check an edit

Choose the smallest command that answers your question. Each command builds what it needs.

Start in a trusted workspace with a current lockfile.
Replace `greet` and `welcome` with your library and binary package names.

| Task | Command |
| --- | --- |
| Check the library for compiler errors | `sr check --locked -p greet` |
| Run a test whose name contains `handles_name` | `sr test --locked -p greet handles_name` |
| Run the program with an argument | `sr run --locked -p welcome -- Ada` |
| Produce a binary without running it | `sr build --locked -p welcome` |
| Test all workspace members | `sr test --workspace --locked` |

A check can stop before the linker runs. You can run the test directly after an edit.
The test summary reports the result. The build summary counts the units Subrosa compiled or reused.

## Before you merge

Repeat the checks your team requires with the agreed features and targets.
For benchmarks in a Subrosa project, run `sr bench --locked` separately.
Subrosa builds the benchmarks first, then runs each one alone.

[Run one failing test](run-one-test.md) · [Investigate a rebuild](explain-a-build.md) · [Test a Rust example](test-rust-examples.md)
