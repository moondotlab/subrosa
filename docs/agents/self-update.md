# sr self update

Run `sr --format json self update [VERSION]` to replace the running installation. Omit `VERSION` for the latest release.

Require permission to replace `sr`. Record `sr --format json --version` first.
Require exit 0 and an `updated` record. Keep `path`, `source`, `sha256`, `version`, `revision` and `previous`.
A null `previous` means no replacement.

If verification fails (`SR7016`), stop. Before you continue, confirm the new executable's version and revision.
