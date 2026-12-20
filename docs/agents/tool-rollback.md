# sr tool rollback

Preview `sr --format json tool rollback NAME --offline --plan` for an installed personal package.

Check `tool-plan.scope=user`, `effect=rollback` and the previous version. Stop on `SR4006` if no previous copy exists.
With approval, omit `--plan`. Require exit 0 and `installed-tool.effect=rollback`.
Match the [active receipt](tool-list.md) to the preview, including the digest.
