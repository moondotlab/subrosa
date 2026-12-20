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

## Which tests ran?

The build summary counts compiled and reused units. The test summary counts outcomes.
Subrosa can reuse the binary and still run a test again.

Use `sr test --locked -p greet --failed` to revisit failures and tests with no recorded outcome.
To compare saved passes with fresh runs, [verify test reuse](verify-test-reuse.md).

## Why did a test pass after another test?

`SR5072` means the test failed twice alone and passed after the named test. The failure still counts.
Look for shared state or an intermittent failure. Make each test create the state it needs.
