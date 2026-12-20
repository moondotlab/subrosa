# sr build

Produce artifacts with `sr --format json build --locked` and the [shared options](build-inputs.md).

- `--kind KIND` selects a root crate kind. Defaults include libraries and binaries.
- `--deps` builds third-party units only. `--since REV` limits work to affected units. Use `REV...` for the merge base.
- Use `--message-format json` for tools that expect Cargo compiler messages.
- `--plan` lists units and actions without running them. `--explain` adds feature causes, requirements, keys and environment.
  Match `action.unit` to `unit.index`. Redact sensitive inputs. A plan gives no evidence of execution or reuse.

For execution, check `build` and each requested `artifact` by `crate`, `kind`, `profile`, `target` and `path`.
Verify the expected file before consuming it. On `SR4003`, check the package name.
For a miss, inspect [sr why rebuild](why-rebuild.md) before another operation replaces the record.
