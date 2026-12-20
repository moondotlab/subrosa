# sr why lock

Preview resolution with `sr --format json why lock` before writing a native lock.

Resolution can require source data but leaves the manifest and lock unchanged.
For each `draft`, read `file` and `changed` for input differences. Inspect proposed [moves](lock.md).
An empty `changed` array means the lock inputs match. A new requirement can select the same version.

Require exit 0 and account for each lock. On `SR6010`, inspect the conflicting requirements and filters before proceeding.
