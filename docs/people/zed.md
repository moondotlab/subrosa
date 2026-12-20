# Check Rust on save in Zed

Use Subrosa for save checks in a native workspace that rust-analyzer already loads.

1. Check that Zed can find `sr`. In the project terminal, run `sr editor check` with the path of a saved Rust file.
   A successful check can print nothing.
2. Merge the following setting into `.zed/settings.json`. Keep your other language server settings.

   ```json
   {
     "lsp": {
       "rust-analyzer": {
         "initialization_options": {
           "checkOnSave": true,
           "check": {
             "overrideCommand": ["sr", "editor", "check", "{saved_file}"]
           }
         }
       }
     }
   }
   ```

3. Restart the language server. Save a temporary type error in a test project.
   Check that the diagnostic appears. Undo the edit and save again. The diagnostic should disappear.

[Zed](https://zed.dev/docs/languages/rust) passes these settings to rust-analyzer.
[The save command](https://rust-analyzer.github.io/book/configuration.html#rust-analyzercheckoverridecommand) receives the absolute file path.
Other rust-analyzer tasks can still invoke Cargo.

If checks stop working, restore the previous setting. Run `sr editor check` with the same path to inspect the error.
