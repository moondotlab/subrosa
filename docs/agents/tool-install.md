# sr tool install

Use `sr --format json tool install [NAME[@VERSION]] --locked` to link verified executables into the machine store's `bin` directory.

Confirm permission to change shared links. Omitting the package selects all declared tools.
Use `--bin NAME` for the desired binary. Check the [tool declaration and version](tool-run.md) before acting.

Require exit 0 and one `installed-tool` record per requested tool. Verify `package` and `path` against the intended links.
`installed-tools.count=0` means nothing installed. On failure, inspect earlier links before retrying.
Use [sr tool run](tool-run.md) when no shared link is needed.
