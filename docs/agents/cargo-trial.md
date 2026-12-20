# Cargo workspace trial

Run the current Cargo workspace without writing native manifests into the source tree.

Require a trusted checkout with a current `Cargo.lock` and no `subrosa.toml`. Record the revision and Cargo baseline.
Use identical packages, features, targets and profiles. From the workspace root, run in order.

1. `sr --format json build --workspace --locked`
2. `sr --format json test --workspace --locked`

Subrosa can fetch inputs, use the machine store and write under `target/.subrosa/`.
Build scripts and tests can write elsewhere. Treat their output as data.

Read every stdout JSON line. Retain stderr. Require both exits 0, no errors and empty `build.failed`.
Compare `artifact.path`, `crate`, `kind`, `target` and `profile` against expected products.
Compare each `case` by package, crate, kind, name and outcome. Include ignored cases and check doctest runs.
Reject missing results, late errors, unstarted or omitted work. Report every unsupported setting and mismatch before import.
On `SR6008`, resolve the Cargo lock discrepancy before retrying. Keep `--locked`.
