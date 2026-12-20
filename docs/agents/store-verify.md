# sr store verify

Run `sr --format json store verify` to check the selected store's records, trees and files.

Confirm [which store](query-config.md) first. Require exit 0 and a `verify` record with `records`, `trees` and `files` counts.
A successful integrity check cannot establish workspace policy compliance.

The first mismatch stops verification with `SR5021`. Keep the named path, record and expected and observed digests when present.
Stop relying on the affected data. Obtain authorization before deletion or reacquisition. Verify again after repair.
