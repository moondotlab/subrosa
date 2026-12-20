# Test a Rust documentation example

Check the generated API page and the example in a Rust doc comment.

1. Generate the API pages for your package. This example uses the `greet` library.

   ```sh
   sr doc --locked -p greet --no-deps
   ```

2. In a native workspace, open `target/doc/greet/index.html`. Check the example on the item's page.
3. Run the library's documentation tests.

   ```sh
   sr test --locked -p greet kind:doctest
   ```

An unchanged page can reuse earlier rustdoc output. The example has its own test result.
To rerun eligible examples and compare their saved passes, add `--verify-reuse` to the test command.
