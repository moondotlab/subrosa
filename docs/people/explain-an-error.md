# Understand an error

Look up an error code in the version of Subrosa that produced it.

Run `sr explain` with the code from the error message. For command options, use `sr help` with the command name.

## Fix a project tool lock

1. Run `sr explain SR6008`. A locked command stopped because it would need to change a lock.
2. Check the command with `sr help tool run`. Compare the [project tool](lock-a-tool.md) in `[tools]` with `subrosa.lock`.
3. Restore an accidental edit. For an intended change, run `sr lock` and review the diff.
4. Repeat the original command with `--locked`. Check that it uses the version you intended.

## Report a problem

Run `sr report SR6008` with your code. Omit the code if you have none.
Review the local report before you open the GitHub link. Opening it sends the report to GitHub.
Add the steps to reproduce the problem and the result you expected before you submit it.
