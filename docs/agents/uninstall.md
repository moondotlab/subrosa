# sr uninstall

Preview `sr --format json uninstall NAME --plan` with the personal package name. Applying the plan removes both active and previous copies.

Check `tool-plan.scope=user`, `effect=uninstall`, `bin` and `path`. Stop on `SR4006` if the installation is absent.
With approval, omit `--plan`. Require exit 0 and `installed-tool.effect=uninstall`.
Confirm absence with [sr tool list](tool-list.md). Use [sr remove --tool](remove.md) for project declarations.
