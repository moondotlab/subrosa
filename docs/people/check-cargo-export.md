# Check the Cargo export

Verify that Cargo can still build and test the workspace after import.

1. Run `sr export --check` at the workspace root. It compares the export with the Cargo files Git tracks.
   If you see `git tracks no file of the export`, Subrosa compared nothing.
2. If a file differs, inspect the change first. Save any edits you need before regenerating the file.
   Edit `subrosa.toml`, run `sr export` and repeat the check.
3. Run the original Cargo workflow. For a whole workspace with default features, use these commands.

   ```sh
   cargo metadata --locked --format-version 1
   cargo build --workspace --locked
   cargo test --workspace --locked
   ```

Compare the dependency sources, artifacts and individual test results with the original run.
A matching export alone confirms only the file contents.
