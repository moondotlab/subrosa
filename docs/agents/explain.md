# sr explain

Run `sr --format json explain CODE` with a diagnostic code such as `SR6008`. No project is necessary.

Require exit 0 and one `code` record. Match `code`, then read `summary` and `explanation`.
Use the original diagnostic for the affected input. The explanation is common to all occurrences of the code.
On `SR0007`, check the spelling and the version that emitted the diagnostic.
