# Find out why a crate rebuilt

Identify the input that changed before you clean anything.

1. Run the build. Read its summary for the number of compiled and reused units.

   ```sh
   sr build --workspace --locked
   ```

2. If a crate compiled, ask why in the same worktree. Replace `welcome` with the crate name.

   ```sh
   sr why rebuild welcome
   ```

   After an edit to the program, you might see this result.

   ```text
   welcome, action 1: ran, because the file `cli/src/main.rs` changed
   ```

3. For a wait, run `sr query timings`. Read the critical path to see which steps held up the build.

Both queries read the latest recorded build in this workspace.
A fully reused build can leave the earlier record in place. Another terminal can replace it.
Use the command's own summary to decide what happened on that run.

## Why does a build script run again on macOS?

Run `sr why rebuild build-script-build`. Look for `missing process records` and a program or interpreter such as `/bin/sh`.
macOS can hide inputs from a protected child process. Subrosa can reuse the compiled script and still run it again.

## Before the next build

Run `sr build --locked --plan --explain` to inspect the planned inputs and features.
The plan cannot tell you which results Subrosa will reuse. Check for sensitive values before sharing the output.
