# Understand an error

Look up an error code in the version of Subrosa that produced it.

Run `sr explain` with the code from the error message. For command options, use `sr help` with the command name.

## Fix a project tool lock

1. Run `sr explain SR6008`. The locked command stopped because it needed to change a lock.
2. Check the command with `sr help tool run`. Compare the [project tool](lock-a-tool.md) in `[tools]` with `subrosa.lock`.
3. Restore an accidental edit. For an intended change, run `sr lock` and review the diff.
4. Repeat the original command with `--locked`. Check that it uses the version you intended.

## Report a problem

1. Run `sr report SR6008` with your error code. If you have no code, omit it.
2. Review the local report. Opening the link sends the report to GitHub.
3. Before you submit the report, add the steps to reproduce the problem and the result you expected.
