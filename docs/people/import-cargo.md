# Import a workspace by hand

Move a Cargo workspace to Subrosa and keep a way back to the original project.

Start on a clean branch with a trusted workspace and a tracked `Cargo.lock`.
Use the same features, profiles and targets throughout.

1. Record the original artifacts and named test results. Include ignored tests and doctests.

   ```sh
   cargo build --workspace --locked
   cargo test --workspace --locked
   ```

2. Run `sr import --check`. Subrosa builds a private copy. Build scripts still run.
   Resolve unsupported settings and [compare the trial](try-cargo.md) with Cargo.
3. Run `sr import` when you accept the differences. It can rewrite Cargo files.
   Inspect the new `subrosa.toml` files and `subrosa.lock`. Review tracked changes with `git diff`.
4. Check the imported workspace.

   ```sh
   sr build --workspace --locked
   sr check --workspace --locked
   sr test --workspace --locked
   ```

5. Compare artifacts and each named result. [Verify the Cargo export](check-cargo-export.md) before merging.

Keep the migration in a separate commit. To undo it, revert that commit and repeat the original Cargo checks.

## Why does a patch look unused?

`SR6013` means no matching dependency selected the patch. Check the package, registry and version in the workspace that declares it.
An independent workspace such as `fuzz/` uses its own patches. It need not use the root patch.
