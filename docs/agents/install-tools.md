# sr install and personal tools

Use Subrosa 0.4.0. Inspect `sr --format json install NAME[@REQUIREMENT] --plan`. Omit `--plan` to install.
Use `--bin BINARY` for an ambiguous package. Personal operations use user policy and leave checkout locks unchanged.

- Read `tool-plan` for intent. A first install can lack a selected version until resolution.
- Require exit 0 and `installed-tool` with `scope=user`, `package`, `requirement`, `version`, `bin`, `path` and `digest`.
  Repeating the same request gives `effect=unchanged`.
- List with `sr --format json tool list`. An empty list gives `tool-list` with `tools=[]`.
- Use `sr tool update NAME` within the saved requirement. Use `sr tool rollback NAME --offline` for the previous copy.
  Use `sr uninstall NAME` to remove both. Stop on `SR5013`. Preserve unowned or modified files.
- In a native project, `sr install --locked` prepares the compiler, target libraries, sources and tools without installing personal names.
  Check `scope=workspace` on each tool record. Without `--locked`, resolution can write the project lock.

[Run a locked or disposable tool](tool-run.md) · [Fetch inputs](fetch.md)
