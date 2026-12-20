# Lock a project tool

Give developers and CI the same host tool. Start in a trusted Subrosa workspace with the 0.4.0 candidate.

1. Run `sr add --tool ripgrep` from any member. For a library, use `sr add serde`.
2. Check `[tools]` in the root `subrosa.toml` and `[tool.ripgrep]` in `subrosa.lock`. Commit both files.
3. Run `sr tool run ripgrep --locked -- --version`. Subrosa runs the locked `rg` even if another copy is on `PATH`.

If the package has several binaries, use `sr add --tool NAME --bin BINARY` to save the choice.
Use `sr update --tool ripgrep` or `sr remove --tool ripgrep` to change only that tool.

## Link a tool version to a library

Set `wasm-bindgen-cli = { version-from = "wasm-bindgen" }` under `[tools]`.
Run `sr lock`. The lock must select exactly one version of `wasm-bindgen`.

## Use a local tool

For a package with `tools/report/Cargo.toml`, set `report = { path = "tools/report" }` under `[tools]`.
Run `sr lock`, then `sr tool run report --locked -- hello`.
Commit the source too. A local source edit can keep the same version.

Subrosa 0.3.0 can resolve undeclared tools even with `--locked`. Check the declaration before using that release.
See [personal tools and target support](tools-and-targets.md).
