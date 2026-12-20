# sr update

Change selected versions with `sr --format json update PACKAGE...`. Without names, every locked package can move.

- `--list` operates alone. Read `inventory` with `format="updates"`, `file` and `document` for locked packages and RustSec advisories.
- `--advisory ID` operates alone. It requests the smallest permitted fix for that advisory.
- `--precise VERSION_OR_REVISION` requires one package. Use an exact version or a 40-digit hexadecimal Git revision.
  This can bypass publication age checks. Require explicit review.

`SR0006` identifies incompatible selections. `SR6012` means no matching package record.
Apply the [lock checks](lock.md). Confirm the requested change and review transitive moves.
Repeat the [audit](audit.md) and affected checks after an update.

Use `sr update --tool NAME` for one tool solution. Check that unrelated versions stay fixed.
Compare lock contents. An unchanged update can report `Wrote` without replacing the file.
Require a single tool name. Omit `--list` and `--advisory`. Preserve the root declaration and inspect `[tool.NAME]` in `subrosa.lock`.
