# sr tool install

Legacy scripts can preview `sr --format json tool install [NAME[@VERSION]] --locked --plan` in a native checkout.

Omit the package for all declared tools. Use `--bin BINARY` only with one explicit package. Versions must be exact.
Require `tool-plan.effect=copy` and check [the tool selection](tool-run.md).
Omit `--plan` to stage the set and copy it into the store's shared `bin` directory.

Require exit 0 and one `installed-tool` with `scope=workspace`, `effect=copied`, `bin`, `path` and `digest` per tool.
On `SR5013`, preserve foreign or modified files. Prefer [direct execution](tool-run.md) in scripts or [personal installation](install-tools.md) for persistent commands.
