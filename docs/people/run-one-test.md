# Run one failing test

Check a fix without waiting for the whole workspace.

1. Choose the package and test. Here, `handles_name` is a test in the `greet` package.

   ```sh
   sr test --locked -p greet handles_name
   ```

2. Check the selected count. A name fragment can match several tests. Use `test:handles_name` for that exact name.
   If you get `SR5047`, check the spelling or run `sr test --locked -p greet` to widen the selection.
3. After the fix, repeat the original command. Then run the package's tests.

## Which tests ran?

The build summary counts compiled and reused units. The test summary counts outcomes.
A reused binary can still run a test again.

Use `sr test --locked -p greet --failed` to revisit failures and tests with no recorded outcome.
To compare saved passes with fresh runs, [verify test reuse](verify-test-reuse.md).

## Why did a test pass after another test?

`SR5072` means the test failed twice alone and passed after the named test. The failure still counts.
Check for shared state or an intermittent failure. Make each test set up the state it needs.
