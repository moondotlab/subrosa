# Build tests once for another runner

Use a test bundle when the runner can execute the tests but lacks a Rust compiler.

1. Build the bundle on a trusted host. This step runs no tests.

   ```sh
   sr test --workspace --locked --bundle ../tests.tar
   ```

2. Check for `SR5055`. The bundle leaves out doctests and UI tests that compile code during the run.
   If Subrosa lists any, run `sr test --workspace --locked kind:doctest kind:ui` on the build host.

3. Give the runner the same checkout, Subrosa release and trusted bundle. Use a host that matches the bundle target.

   ```sh
   sr test --run-bundle ../tests.tar --partition 1/1 --record ../tests.jsonl
   sr ci verify --native ../tests.tar ../tests.jsonl
   ```

Require both commands to pass. Verification covers only the bundle. Check the omitted tests separately.

For two runners, add `--shards 2` when building. If Subrosa plans two shards, use `1/2` and `2/2` with separate records.
Keep `--run-bundle` on both runners. [Verify both records together](split-ci.md) against the bundle.
