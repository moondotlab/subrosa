# Check the Cargo export

Confirm that Cargo can build and test the imported workspace.

1. Run `sr export --check` at the workspace root. Subrosa compares the export with the Cargo files that Git tracks.
   If you see `git tracks no file of the export`, Subrosa compared nothing.
2. If a file differs, review it and save any edits you need.
   Edit `subrosa.toml`. Run `sr export` and repeat the check.
3. Run the original Cargo workflow. For a whole workspace with default features, use these commands.

   ```sh
   cargo metadata --locked --format-version 1
   cargo build --workspace --locked
   cargo test --workspace --locked
   ```

Compare the dependency sources, artifacts and individual test results with the original run.
A matching export confirms only the file contents.
