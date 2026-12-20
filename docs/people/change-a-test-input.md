# Change a test input without editing Rust

See why Subrosa reruns one test and reuses the other result.

Use Subrosa and Cargo in a new directory outside any workspace.

1. Create a disposable library.

   ```sh
   cargo new --lib --vcs none reuse_demo
   cd reuse_demo
   cargo generate-lockfile --offline
   ```

2. Replace `src/lib.rs` in the new library with this code.

   ```rust
   pub fn version(text: &str) -> Option<u32> {
       text.trim().parse().ok()
   }

   #[test]
   fn rejects_letters() {
       assert_eq!(version("dev"), None);
   }

   #[test]
   fn runtime_file() {
       let input = std::fs::read_to_string("version.txt").unwrap();
       assert_eq!(version(&input), Some(456));
   }
   ```

3. Create `version.txt` beside `Cargo.toml` with the text `456`. Run `sr test --locked` twice.
   Look for `2 reused from this machine` on the second run. If both tests ran again, this trial shows no reuse.
4. Change only `version.txt` to `457`. Run `sr test --locked` again.
   Expect `runtime_file` to fail. Only that test read the file.
5. Restore `456`. Run `sr test --locked`. Expect two passes, one reused.
6. [Verify the saved results](verify-test-reuse.md). Expect two verified passes and no differences.
