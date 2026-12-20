# Publish a crate

[Inspect the archive](inspect-a-release.md) first. A published version keeps the same bytes permanently.

1. Confirm the registry and every package in the release. Subrosa can publish workspace dependencies before the package you select.
   Configure credentials in the release job. Keep tokens out of command lines.
2. Run `sr publish -p greet --registry local` with your package and registry names.
3. Check each package for `Published` followed by `Indexed`, or `Present` for a matching version already in the index.
   Confirm the version and checksum before releasing a dependent package.

## If the version is missing or different

- `SR7011` means the outcome is unknown. Check the index. Retry the unchanged release once the registry responds.
  Subrosa checks the index before sending.
- `SR7012` can appear after a successful upload. Wait for the index before continuing.
- `SR7009` means the version has different bytes. Inspect the existing release before choosing a new version.

## Withdraw a version

A [yank](https://doc.rust-lang.org/cargo/commands/cargo-yank.html) keeps the archive available to existing locks and excludes it from new resolutions.

1. Confirm the registry, package and version. Run `sr yank greet@0.1.0 --registry local` with those values.
2. Check the index for the yanked version. To reverse a mistaken yank, repeat the command with `--undo` and confirm the change.
