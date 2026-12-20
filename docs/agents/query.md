# sr query

Inspect a native project with `sr --format json query [--view VIEW]`. A Cargo-only checkout gives `SR1010`.

| View | Result |
| --- | --- |
| `declared` (default) | Read `view`, then package and dependency domain records. `--crate NAME` selects crate records. |
| `contexts` | Read each `context` for the package, policy, mode, target and requested features. These are requests for checks. |
| `resolved` | Resolution can write locks. Review changes before reading the resolved `view`, toolchain, members and dependencies. |
| `skeleton` | Write inputs for `sr build --deps` under `--out DIR`. Use an empty directory. Subrosa overwrites matching paths. |

- For declared facts and contexts, `-p NAME` or `--package NAME` limits packages. `--target TRIPLE` limits applicable dependencies or contexts.
- Only `declared` accepts `--crate` and `--field FIELD`. Use `--field deps` for dependencies. `--explain` adds a `run` record to declared output.
- `skeleton` requires `--out` (`SR0003`) and rejects filters and `--explain`. On `SR0020`, check for partial output.

Require exit 0 and the requested records or files. A missing package can leave only the `view` record.
On `SR0004`, check the view, field and filter combination.
