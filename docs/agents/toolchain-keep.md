# sr toolchain keep

Use a managed `id` from `sr --format json toolchain list --offline`. Confirm permission to change machine retention.

Run `sr --format json toolchain keep ID` to keep the installation, its manifest and components during store cleanup.
Add `--release` to clear manual retention. A repeat keeps the installation.
The user default stays protected until another installation becomes the default.

Require exit 0. Inspect `rust-removal.items` for the requested path and reason.
Confirm `rust-installation.retained` with another listing. On `SR0004`, refresh the managed IDs. Borrowed paths have no managed ID.
