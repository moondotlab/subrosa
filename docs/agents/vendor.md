# sr vendor

Copy locked sources into a native project with `sr --format json vendor --locked`.

Confirm permission to change the root manifest and replace a vendor directory.
The default path is `vendor/`. An existing `[vendor] dir` selects a directory below the root.
Subrosa can replace Cargo or Subrosa vendor data and remove sources absent from all locks.
`--locked` protects locks only.

Require exit 0. A new declaration emits `vendor.file` and `dir`. An unchanged repeat can emit nothing.
Review the directory and manifest together. Preserve unrelated files.

On `SR4009`, inspect ownership, free space and permissions.
On `SR4001` for a missing archive, restore the locked source before the next build.

Test the [offline build](fetch.md) with the intended compiler. A required [audit](audit.md) can still need registry metadata.
On `SR7007`, supply the named input through an approved source. Keep the required policy.
