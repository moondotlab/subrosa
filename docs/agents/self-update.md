# sr self update

Run `sr --format json self update [VERSION]` to replace the running installation. Omit `VERSION` for the latest release.

Require permission to replace `sr`. Record `sr --format json --version` first.
Require exit 0 and an `updated` record. Keep `path`, `source`, `sha256`, `version`, `revision` and `previous`.
A null `previous` means no replacement. Stop on verification failure (`SR7016`). Check the new executable's version and revision before continuing.
