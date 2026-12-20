# sr test --locked --verify-reuse

Compare eligible passes with fresh outcomes. Verification can reuse binaries.

1. For a [Cargo trial](cargo-trial.md), require a trusted checkout with a matching committed `Cargo.lock` and no `subrosa.toml`.
   Keep the directory, inputs, toolchain and [build options](build-inputs.md) fixed.
2. Run `sr --format json test --locked` twice, then `sr --format json test --locked --verify-reuse`.
   Use the same selection each time. Stop on a failure, a selection change or incomplete [test records](test.md).
3. Report `tests.verified` and `tests.differed` from the final invocation. A fresh case alone does not establish a comparison.

- On `SR5076` or positive `differed`, stop. Keep both fresh outputs named by the diagnostic. Investigate before trusting the prior pass.
- Only exit 0 with `verified > 0` and `differed = 0` shows agreement for those cases.
- Zero verified means no comparison. Check that the first two runs completed the same cases and the second reused a pass.
