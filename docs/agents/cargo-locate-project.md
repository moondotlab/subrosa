# sr cargo locate-project

Run `sr cargo locate-project` from a member or supply `--manifest-path PATH`. See [Cargo options](cargo.md).
Add `--workspace` for the root manifest.

Read `root` from the JSON object. `--message-format json` is the default. `--message-format plain` prints the path alone.
Check that the reported `Cargo.toml` exists before passing it to an external tool. An invalid format gives `SR0004`.
