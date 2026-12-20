# sr store gc

Reclaim shared space with `sr --format json store gc` only after checking [the store path and usage](store-stats.md).

Confirm deletion authority for the whole store. Other workspaces can need the inputs again.
The default sweep removes unreferenced items and evicts older items toward the budget.
`--ci` retains outputs and records. It removes blobs and sources by age and budget.

Require exit 0. Report `gc.items` and byte counts `before`, `after`, `removed` and `waiting`.
Report `left` paths and `SR5022` separately. Do not delete those paths manually.
Check store usage again. Recheck any required [offline build](fetch.md).
