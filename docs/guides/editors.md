# Editors

Connect rust-analyzer to Subrosa, and format on save.

## Connect rust-analyzer

To start the language server from the project's Rust installation, [select the workspace compiler](workspace-rust.md).
The settings below control project discovery, checks and formatting after the server starts.

1. Put `sr` on the path of the editor process.
2. Configure project discovery, checks on save, and format on save. VS Code accepts these settings in
   `.vscode/settings.json`.

   ```json
   {
     "rust-analyzer.workspace.discoverConfig": {
       "command": ["sr", "editor", "project", "{arg}"],
       "filesToWatch": ["subrosa.toml", "subrosa.lock"],
       "progressLabel": "subrosa"
     },
     "rust-analyzer.check.overrideCommand": ["sr", "editor", "check", "{saved_file}"],
     "rust-analyzer.rustfmt.overrideCommand": ["sr", "fmt", "--stdin", "."]
   }
   ```

3. Open a member source file. Use **Go to Definition** on a function from another member.
4. Save a type error in that file. Check that the editor marks the line with the compiler diagnostic.

The discovery command supplies crate roots, dependency names, and build-script settings.
On save, rust-analyzer passes the file path to `sr editor check`. Subrosa checks the package that owns the file.
On macOS, **Go to Definition** follows a dependency alias or opens a generated function in the build script's `OUT_DIR`.
A type error in generated code points to the generated file. Change the generator or its input to correct the error.

## Format on save

`rust-analyzer.rustfmt.overrideCommand` makes rust-analyzer format through `sr fmt`. rust-analyzer runs the command in
the directory of the file, and `sr fmt --stdin .` formats the text as `sr fmt` formats that file. Turn on
`editor.formatOnSave` in the editor.

```console
$ printf 'fn main(){println!("hi");}\n' | sr fmt --stdin .
fn main() {
    println!("hi");
}
```

## Inspect a diagnostic

1. Open the package directory.
2. Run `sr editor check .` to read the compiler diagnostics on standard output.

## Check an unsaved buffer

1. Pass a JSON request with the file path and the signed 32-bit document version to `sr editor check`.
2. Write the exact buffer bytes to standard input, then close it.

   ```sh
   sr editor check '{"path":"src/main.rs","version":7}' < buffer.rs
   ```

3. Read one JSON object per line until the command exits.
4. Discard an incomplete reply. Require the final `editor-check` record.
5. Compare the absolute path, version and BLAKE3 digest in each buffer record with the current buffer.
   The digest starts with `b3:`. Discard the reply if any value differs.
6. Apply all edits in one `suggestions` group together. Each range counts bytes from zero and excludes its end.

A `rustc` record holds a compiler message and its machine-applicable suggestions. A `diagnostic` record holds a Subrosa diagnostic.
The final record gives `passed`. A failed check can still supply diagnostics and fixes.
If `SR5032` reports a change to a saved input, check the current buffer again.

Each versioned request has 15 minutes for input, checking and delivery.
Use `--timeout-ms` with 1 through 900000 milliseconds. Discard the output if the request expires.

To keep a shared compile running when one client leaves, set `SUBROSA_COORDINATOR=1` for each client.
This example gives one client five seconds to check the same buffer.
The output shows the final record for `fn main() {}` with a trailing newline. The absolute path depends on the project.

```console
$ SUBROSA_COORDINATOR=1 sr editor check --timeout-ms 5000 '{"path":"src/main.rs","version":7}' < buffer.rs
{"type":"editor-check","path":"/project/src/main.rs","version":7,"digest":"b3:2d1ebfa706ba230165250f744796a92accba5e1b6fa357983b65319da33f8e93","passed":true}
```

If the coordinator cannot accept the request, Subrosa warns with `SR5004` and checks the draft directly.
The original deadline still applies. A direct check can restart a compile after another client leaves.
For a timeout, check that the editor closes standard input and reads the reply.
A coordinated check can use up to 1 GiB of temporary disk space for the reply.
For a storage error, check free space and the file size limit.

Use only the groups in `suggestions` for automatic edits. A compiler message can still show a change that needs review.
For example, replacing `a < b || a > b` with `a != b` changes the result when either value is NaN.
Subrosa marks this proposal `MaybeIncorrect`. `sr fix` explains the risk with [SR1031](reference/codes.md#sr1031-no-fix-for-a-finding).

The command checks the buffer in a private copy and keeps the saved file. When the check cannot keep the saved
workspace intact, it gives `SR5038` and no Rust diagnostic or fix. A generator that writes the saved file gives it, and
so does build-time code that reads a native fact of an unchanged input, such as its file ID. On Linux and Windows, an
action that must run build-time code or use the `rustflags` of the project gives it too. Write generated sources under
`OUT_DIR`. After `SR5038`, save the document and run `sr check`.

## Next

- [Agents](agent-workflows.md)
- [Other tools](reference/tools.md)
