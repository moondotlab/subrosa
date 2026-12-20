# sr init

Initialize source files with `sr --format json init [--lib] [--name NAME] [PATH]`.

Defaults are the current directory, its name and a binary template. `--lib` requests a library.
Check the parent workspace before adding a member. Preserve existing source.
Subrosa writes `subrosa.toml` and can create a missing source template. The parent manifest and lock can change.

Require exit 0. Read `name` and `created` from the `new` record. Check the file changes, including any parent edits.
On `SR1022`, inspect the existing manifest. For `Cargo.toml`, offer a Cargo trial. Do not overwrite the manifest.
