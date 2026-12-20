# Check an edit

Choose the smallest command that answers your question. Each command builds what it needs.

These examples use a library package named `greet` and a binary package named `welcome`.
Replace them with your package names. Start in a trusted workspace with a current lockfile.

| I need to… | Run |
| --- | --- |
| Check the library for compiler errors | `sr check --locked -p greet` |
| Run a test whose name contains `handles_name` | `sr test --locked -p greet handles_name` |
| Run the program with an argument | `sr run --locked -p welcome -- Ada` |
| Produce a binary without running it | `sr build --locked -p welcome` |
| Test all workspace members | `sr test --workspace --locked` |

A check can stop before linking. You can go straight to the test after an edit.
Read the test summary for the result. The build summary tells you how many units Subrosa compiled or reused.

## Before you merge

Repeat the checks your team requires with the agreed features and targets.
For benchmarks in a Subrosa project, run `sr bench --locked` separately.
Subrosa builds the benchmarks first, then runs each one alone.

[Run one failing test](run-one-test.md) · [Investigate a rebuild](explain-a-build.md) · [Test a Rust example](test-rust-examples.md)
