# Find out why a test ran again

Inspect the last recorded test run before another terminal replaces it.

1. In the same workspace, run `sr why reuse`. Look for a group of tests with the same changed inputs.
2. For one test, run `sr why reuse test:NAME`. Replace `NAME` with the exact test name.
   Read `Previous` for the reason it ran. Check `Result` for reuse eligibility.
3. If the environment changed, check the added, removed and changed names. Subrosa never prints their values here.

On Linux, tests can read the whole environment. A new SSH session can change it even when the code stays the same.

## Keep a session change out of a test

Remove a variable only if the test and its child processes can run without it.
For example, run this command in each SSH session from the same Cargo workspace.

```sh
sr test --locked --unset-env SSH_CLIENT --unset-env SSH_CONNECTION --unset-env XDG_SESSION_ID
```

Add `--verify-reuse` to the same command to [check the saved passes](verify-test-reuse.md).
For a permanent setting, add the list to the root `subrosa.toml` after import.

```toml
[test]
unset-env = ["SSH_CLIENT", "SSH_CONNECTION", "XDG_SESSION_ID"]
```

The same `--unset-env` options work with `sr ci`. Builds keep their inputs. The project and runner can still set these variables. Cargo ignores this setting after export.
