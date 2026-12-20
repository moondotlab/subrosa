# sr add

Edit a native manifest and resolve its locks with `sr --format json add NAME[@REQUIREMENT]... -p PACKAGE`.

Choose the consuming package with `-p` or `--package`. The default is the current member.
Use `--test` for `[test-deps]` or `--build` for `[build-deps]`. Otherwise use `[deps]`.
`--when 'cfg(…)'` selects a conditional entry. Omit it for all targets.

- Choose one source. The default is crates.io. Use `--registry NAME`, manifest-relative `--path DIR` or `--git URL`.
  Git requires exactly one of `--rev COMMIT`, `--tag TAG` or `--branch BRANCH`.
- `-F LIST` or `--features LIST` enables comma-separated dependency features. `--no-default-features` disables defaults.
  `--optional` lets a `dep:NAME` feature activate the dependency.

Check `edit.file`, `key` and `value` against the intended table. Apply the [lock checks](lock.md).
`SR0005` indicates conflicting options. `SR0006` can indicate a missing Git reference. Inspect the diff on failure.

Use `sr add --tool NAME` from any member. Save an explicit binary with `--bin BINARY`.
With 0.4.0, review `[tools]` and `[tool.NAME]` in the root manifest and lock together.
