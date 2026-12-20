# Try Subrosa in a Cargo workspace

Build and test the workspace before you decide whether to migrate.

Start at the root of a trusted workspace with a current `Cargo.lock` and no `subrosa.toml`.
Subrosa reads the Cargo files and writes trial outputs under `target/.subrosa/`.
Build scripts and tests can write elsewhere.

1. Run both commands. Stop if either fails.

   ```sh
   sr build --workspace --locked
   sr test --workspace --locked
   ```

2. Check the warnings. Compare artifacts and individual test results with Cargo for the same packages, features and target.
   A successful build can still report settings that Subrosa did not import.

`--locked` prevents changes to `Cargo.lock`. If the lock needs an update, resolve it with Cargo first.

[Verify a reused test result](verify-test-reuse.md) or [plan a migration](migrate-cargo.md).
To remove the trial outputs, run `sr clean` before import. Cargo keeps its build outputs.
