# sr clean

Remove workspace build state with `sr --format json clean`. Confirm the workspace and deletion scope first.

| Workspace | Effect |
| --- | --- |
| Cargo trial without `subrosa.toml` | Remove trial outputs. Preserve Cargo build outputs. |
| Native Subrosa workspace | Remove build state, incremental slots and `target/`. |

Shared store outputs remain. Require exit 0. Check `clean.root` and record `removed` bytes and `slots`.
Report any paths in `left`. Do not delete them manually.
