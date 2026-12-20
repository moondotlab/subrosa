# sr preinstantiate

Preview a private helper crate for selected async methods. Use a private consuming package with Rust 1.88 or later.

Run `sr --format json preinstantiate CRATE_ROOT METHOD... [--output FILE]` in the native workspace.
Give the library or binary root source file. Name a direct dependency method as `dependency::Type::method/N`.
Count the receiver in `N` (0 through 12). For example, `util::Store::read/1` takes only `self`.

Require exit 0. Read one edit per line from stdout. Warnings go to stderr.
Review `path`, `base` (SHA-256 or null for a new file) and `content` for each manifest, source and helper file.

The preview leaves the project unchanged. `--output` saves the edits to a new file. On `SR1022`, check the selection and path conflicts.

Use [sr test](test.md) with `--edits FILE` to evaluate the proposal. Applying edits requires separate approval.
