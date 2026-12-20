# Lock a project tool

Give developers and CI the same Rust tool without a global installation.

1. Declare the tool in the root `subrosa.toml`. This example uses a trusted binary package with `tools/report/Cargo.toml`.

   ```toml
   [tools]
   report = { path = "tools/report" }
   ```

2. Run `sr lock`. Review `[tool.report]` and its packages in `subrosa.lock`.
   Check the name carefully. Subrosa can look up an undeclared name separately, even with `--locked`.
3. Pass arguments after `--`. Check the tool's output and exit status.

   ```sh
   sr tool run report --locked -- hello
   ```

Commit both files and the local tool source. The lock records the version. Git records edits to the local source.

## Use a published tool

Set its version requirement under `[tools]`. Run `sr lock` to record the exact version and its dependencies.
Use `version-from` when the tool must match one locked library exactly.

For tools that ship with Rust, see [Manage Rust toolchains](manage-rust.md).
