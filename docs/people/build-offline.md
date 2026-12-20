# Prepare an offline build

Check that a machine has the inputs for the build you plan to run.

1. Start in a native project with a current lock. While connected, fetch the sources and toolchain into the store.

   ```sh
   sr fetch --locked
   ```

2. Run the intended build before you disconnect. Keep the same targets, packages and features.

   ```sh
   sr build --locked --offline
   ```

3. Check for a successful build. On `SR7007`, obtain the named input while connected and repeat the offline build.

With 0.4.0, the fetch also includes locked tool sources. Test the [tool](lock-a-tool.md) before disconnecting.
Use `sr tool run ripgrep --locked --offline -- --version` if you declared ripgrep.

`--offline` controls Subrosa's network use. Build scripts and programs can have their own network requirements.

## Carry sources with the project

Reserve the vendor directory for Subrosa. It can replace existing Cargo or Subrosa vendor files.
Run `sr vendor --locked` to copy locked sources into the project. Review the directory and root `[vendor]` setting together.

The destination still needs a compiler and system tools.
A required audit can also need the registry index and an advisory snapshot.
Run the offline build there, even if the fetch succeeded.

[Require an audit](require-an-audit.md) · [Inspect disk use](disk-use.md)
