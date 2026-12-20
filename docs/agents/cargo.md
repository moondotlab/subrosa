# sr cargo

Use `sr cargo COMMAND` when a tool expects Cargo output from a trusted native project.
A child whose `CARGO` resolves to `sr` can invoke these commands directly. Keep that setting local to the child.

- [metadata](cargo-metadata.md), [locate-project](cargo-locate-project.md) and [version](cargo-version.md) answer project queries.
- [build](cargo-build.md) and [rustc](cargo-rustc.md) can run project code.

Put options after the command. A leading `--format json` can return a help record with exit 0. Check the output shape.

For queries and builds that accept `--manifest-path PATH`, supply the path to `Cargo.toml`.
These commands accept `--quiet` (`-q`) and `--verbose` (`-v`) with no effect.
`--frozen` combines `--locked` and `--offline`. `--locked` alone still permits downloads.

Expect exit 0 on success. On exit 101, read stderr. Check unsupported arguments (`SR0004`) with `sr help cargo COMMAND`.
On `SR1010`, check the workspace type before trying the [Cargo trial](cargo-trial.md).
