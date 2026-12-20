# sr self rollback

Restore the previous Subrosa executable. This operation changes the installation shared by callers of that path.

Confirm the intended executable and permission to replace it. Run `sr --format json self rollback`.
Require exit 0 and a `rolled-back` record. Keep `path` and `previous`.
Run `sr --format json --version` and compare with the recorded version and revision before the update.
If no previous executable exists, stop and report the diagnostic.
