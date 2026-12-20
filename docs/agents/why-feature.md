# sr why feature

Run `sr --format json why feature PACKAGE/FEATURE` to explain feature selection in a build plan.

A bare feature name can match multiple packages. Match the [build scope](build-inputs.md) with `-p`, `--workspace`, `--kind`, `--target`, `--profile` or `--release`.
Include the same `--features`, `--all-features`, `--no-default-features` and `--isolated` settings.

Require exit 0. Keep `why.unit`, `feature` and ordered `steps` for each match.
`SR4003` can mean no unit in this plan has that feature. Check scope before drawing conclusions about other builds.
