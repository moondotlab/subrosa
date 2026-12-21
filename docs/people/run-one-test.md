# Run one failing test

Try a fix without waiting for the whole workspace.

1. Select a test, such as `handles_name` in the `greet` package.

   ```sh
   sr test --locked -p greet handles_name
   ```

2. Confirm how many tests Subrosa selected. A name fragment can match several tests.
   For an exact match, use `test:handles_name`.
   If you get `SR5047`, check the spelling or run `sr test --locked -p greet` to widen the selection.
3. After the fix, repeat the original command. Then run the package's tests.

## Does the test start another program?

A fixture is a workspace binary that a test runs.
For example, `handles_name` can start the `server` binary of the `tools` package.

1. Read the path with `std::env::var_os("TEST_SERVER")` in the test.
2. Give Subrosa the variable, package and binary in the same command.

   ```sh
   sr test --locked -p greet handles_name --fixture TEST_SERVER=tools/server
   ```

Subrosa can compile the test and the fixture together. The test waits for the program to link.
The fixture uses default features even when you select other features for the test.
Repeat `--fixture` for each program.

## Which tests ran?

The build summary counts compiled and reused units. The test summary counts outcomes.
Subrosa can reuse the binary and still run a test again.

Use `sr test --locked -p greet --failed` to revisit failures and tests with no recorded outcome.
To compare saved passes with fresh runs, [verify test reuse](verify-test-reuse.md).

## Why did a test pass after another test?

`SR5072` means the test failed twice alone and passed after the named test. The failure still counts.
Look for shared state or an intermittent failure. Make each test create the state it needs.
