# Find out why a test ran again

Inspect the last recorded test run before another terminal replaces it.

1. In the same workspace, run `sr why reuse`. Look for a group of tests with the same changed inputs.
2. For one test, run `sr why reuse test:NAME`. Replace `NAME` with the exact test name.
   Read `Previous` to see why the test ran. Read `Result` to see if Subrosa can reuse the result.
3. For environment changes, look for added, removed or changed variable names. Subrosa never prints their values here.

On Linux, tests can read the whole environment. A new SSH session can change it even when the code stays the same.

An untraced test still runs. Subrosa can skip tracing after a clock or host entropy read if the inputs still match.
It also skips tracing when two consecutive traced runs pass without a saved result for the same launch.
The causes can differ. A new SSH session alone does not cancel this second rule.
Use `sr test --verify-reuse` to trace these tests again.

## Check child processes and nested builds

Wait for each child process before the test returns.
If you stop a child, wait for it to exit. A nested build that writes outside the test's private directory also prevents reuse.

## Keep CI run identifiers out of tests

When the inherited inputs are known, pass the same list to each run. For example, a suite that
only needs the search path and home directory can use this command in a Cargo or native project.

```sh
sr test --locked --inherit-env PATH --inherit-env HOME
```

This removes other inherited values from the test process itself, including `GITHUB_RUN_ID`.
The build keeps its inputs. Project and runner settings can still add variables.
Keep each required test input on the list so that changes to it invalidate saved passes.
Use the same options with `--verify-reuse` to check the results. The list also works with `sr ci`.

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

The same `--unset-env` options work with `sr ci`. Builds keep their inputs.
The project and runner can still set these variables. After export, Cargo ignores this setting.
