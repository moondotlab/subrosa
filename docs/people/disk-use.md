# Inspect disk use

See what the shared store holds before you remove anything.

1. Run `sr store stats`. Confirm the store path. Physical bytes show disk use.
2. Compare pinned and reclaimable bytes. Choose what to remove.

| Goal | Command | Effect |
| --- | --- | --- |
| Clear one native workspace | `sr clean` | Removes its build state and `target/`. Shared outputs remain. |
| Reclaim space across workspaces | `sr store gc` | Removes unreferenced items and brings the shared store toward its budget. |

After shared cleanup, repeat `sr store stats`. Review any paths Subrosa could not remove.

Cleanup can require another download or build. [Check offline builds](build-offline.md) before you disconnect.
For an unused compiler, [review the toolchain removal plan](manage-rust.md).
