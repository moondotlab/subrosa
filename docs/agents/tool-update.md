# sr tool update

Use `sr --format json tool update NAME --plan` for a personal package. Use [sr update --tool](update.md) for a workspace.

Check `tool-plan` for `scope=user`, `effect=update`, `package`, saved `requirement`, `bin` and `acquisition`.
`version=resolve` leaves the next version open. `SR4006` means no installation.
With approval, omit `--plan`. Require exit 0 and `installed-tool.effect=update`.
Compare the [receipt](tool-list.md) with the original. Keep the saved requirement and binary name.
After a version change, [rollback](tool-rollback.md) can restore the previous copy.
