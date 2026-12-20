# sr new

Create a package in a new directory with `sr --format json new [--lib] [--name NAME] PATH`.

Require an absent destination. The directory name supplies the default package name.
Check for a parent Subrosa workspace. Creation can also change its membership and lock.
Expect `subrosa.toml` and either `src/main.rs` or, with `--lib`, `src/lib.rs`.

Require exit 0 and a `new` record with the expected `name`. Inspect any `edit` and `resolve` records.
On `SR1022`, inspect the path. Preserve existing files. Use `sr init` only for an existing source directory without a manifest.
