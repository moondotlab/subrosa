# sr store stats

Run `sr --format json store stats` to inspect the shared machine store.

Require exit 0. Match `store.path` against the [effective configuration](query-config.md).
Read each `class` by `name` and `items`. Compare `logical`, `physical`, `pinned` and `reclaimable` in bytes.
Use physical bytes for disk use. Reclaimable bytes estimate possible cleanup.

Keep `store.logical`, `physical`, `size`, `working`, `free` and `waiting`. Report `left` paths and `SR5022` warnings.
Confirm the intended scope before [local cleanup](clean.md) or [shared cleanup](store-gc.md).
