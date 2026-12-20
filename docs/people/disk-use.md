# Inspect disk use

See what the machine store holds before removing anything.

1. Run `sr store stats`. Check the store path. Use physical bytes to judge disk use.
2. Compare pinned and reclaimable bytes. Choose the cleanup scope.

| Goal | Command | Effect |
| --- | --- | --- |
| Clear one native workspace | `sr clean` | Removes its build state and `target/`. Shared outputs remain. |
| Reclaim space across workspaces | `sr store gc` | Removes unreferenced items and brings the shared store toward its budget. |

After shared cleanup, run `sr store stats` again. Check any paths that Subrosa could not remove.

Cleanup can require another download or build. [Check offline builds](build-offline.md) before disconnecting.
For an unused compiler, [review the toolchain removal plan](manage-rust.md).
