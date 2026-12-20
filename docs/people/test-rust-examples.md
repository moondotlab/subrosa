# Test a Rust documentation example

Review the generated API page and run the example from a Rust doc comment.

1. Generate the API pages for your package, here the `greet` library.

   ```sh
   sr doc --locked -p greet --no-deps
   ```

2. In a native workspace, open `target/doc/greet/index.html`. Review the example on the item's page.
3. Run the library's documentation tests.

   ```sh
   sr test --locked -p greet kind:doctest
   ```

An unchanged page can reuse earlier rustdoc output. The example has its own test result.
To rerun eligible examples and compare their saved passes, add `--verify-reuse` to the test command.
