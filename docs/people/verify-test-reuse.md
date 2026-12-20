# Verify a reused test result

Compare saved test results with a fresh run before you import a Cargo project.

Use a trusted Cargo project with a committed `Cargo.lock` and no `subrosa.toml`.
Subrosa writes trial outputs under `target/.subrosa/`. Build scripts and tests can write elsewhere.

1. Run the tests twice from the same directory. Stop if either command fails.

   ```sh
   sr test --locked
   sr test --locked
   ```

2. Find `reused from this machine` beside the test count on the second run. The unit count describes build outputs.
   On `main` after 0.3.0, the summary also counts reused passes when a test fails.
3. Ask Subrosa to rerun each test whose result it would reuse.

   ```sh
   sr test --locked --verify-reuse
   ```

`Verified 2 reused passes · 0 differed` means both fresh results agreed with the saved passes.
Zero verified means Subrosa made no comparison. If a result differs, stop and keep the files that Subrosa names.

[Find out why a test ran again](explain-test-reuse.md) · [Change a test input without editing Rust](change-a-test-input.md)
