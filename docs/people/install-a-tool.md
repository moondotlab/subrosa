# Install a tool for yourself

Install a command for use across projects.

To share a version with your team, [lock a project tool](lock-a-tool.md).

1. Run `sr install ripgrep` from any directory. Subrosa uses your settings and leaves the checkout alone.
2. Check the version, executable name (`rg`) and path. Run the printed path with `--version`.
   If that directory is on `PATH`, use `rg --version`. Subrosa leaves your shell profile unchanged.

Repeating the same request keeps the installed version. The executable survives build cache cleanup.

| Task | Command |
| --- | --- |
| Find installed executables | `sr tool list` |
| Update within the original version requirement | `sr tool update ripgrep` |
| Restore the previous copy | `sr tool rollback ripgrep --offline` |
| Remove both copies | `sr uninstall ripgrep` |

## Run a tool once

Outside a project, run `sr tool run ripgrep@16.0.0 -- --version`.
Subrosa can cache the build. It adds no command to your personal tools.
