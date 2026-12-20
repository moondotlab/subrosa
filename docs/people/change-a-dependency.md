# Change a dependency

Add a dependency to one package and review the exact version before building.

1. In a native workspace, select the package that uses the dependency. Replace `welcome` with your package name.

   ```sh
   sr add cfg-if@1 -p welcome
   ```

2. Review the package's `subrosa.toml` and the workspace's `subrosa.lock`.
   The manifest sets the allowed versions. The lock records the selected version.

   ```toml
   [deps]
   cfg-if = "1"
   ```

3. Use the dependency in your code. Run `sr check --locked -p welcome`.

Use `--test` for `[test-deps]` or `--build` for `[build-deps]`. Use the same option when removing the dependency.

## Later changes

| Goal | Command |
| --- | --- |
| Preview a manual manifest edit without writing the lock | `sr why lock` |
| Apply the edit to the lock | `sr lock` |
| Update the locked version within its requirement | `sr update cfg-if` |
| Remove the dependency and its feature references | `sr remove cfg-if -p welcome` |

Review each change. Without a package name, `sr update` can update every package.

[Trace a dependency](trace-a-dependency.md) · [Check for unused dependencies](unused-dependencies.md)
