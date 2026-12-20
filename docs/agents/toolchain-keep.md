# sr toolchain keep

Use a managed `id` from `sr --format json toolchain list --offline`. Confirm permission to change machine retention.

Run `sr --format json toolchain keep ID` to retain the installation, its manifest and components during store collection.
Add `--release` to clear manual retention. Repeating this command leaves the installation in place.
The user default stays protected until another installation becomes the default.

Require exit 0. Inspect `rust-removal.items` for the requested path and reason.
Confirm `rust-installation.retained` with another listing. On `SR0004`, refresh the managed IDs. Borrowed paths have no managed ID.
