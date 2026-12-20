# sr completions

Run `sr --format json completions SHELL`. Choose `bash`, `zsh`, `fish` or `powershell`. Other values give `SR0004`.

Require exit 0 and a `completions` record. Match `shell` and read `script`.
Omit `--format json` for the script alone. The command leaves shell startup files unchanged.
