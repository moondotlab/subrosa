# Use the Subrosa editor (preview)

`sr lsp` serves Rust to your editor: syntax while you type, the compiler check of each save, and navigation, hover and
completion from the facts of the saved check. It is a preview. Expect gaps, and report them.

1. Install Subrosa 0.4.0 or later. [Install Subrosa](install.md) gives the steps. An earlier `sr` has no editor:
   run `sr self update`.
2. Give the compiler facts their component. Navigation, hover and completion need rustc 1.100 or later with
   `rustc-dev`.
   - For a toolchain of rustup, run `rustup component add rustc-dev` for the toolchain of the project.
   - For a toolchain that Subrosa installs, add `rustc-dev` to `components` in the `[toolchain]` table of
     `subrosa.toml`.

   Without it, syntax and the save check still work.
3. Set up your editor.

   | Editor | Setup |
   | --- | --- |
   | VS Code | Install the extension **Subrosa Rust (Preview)** of Rebased, Inc., ID `rebasedinc.subrosa-rust`. Disable the rust-analyzer extension for the workspace. |
   | Cursor | Install `rebasedinc.subrosa-rust` from the Open VSX extensions. Disable rust-analyzer for the workspace. |
   | Zed | Install the extension **Subrosa Rust (Preview)**. Set `"languages": {"Rust": {"language_servers": ["subrosa", "!rust-analyzer", "..."]}}`. |
   | IntelliJ IDEA without the Rust plugin | Install the LSP4IJ plugin. Add a language server from the template in `editors/jetbrains` of the Subrosa repository. |
   | Neovim 0.11 or later | Add `vim.lsp.config('sr', { cmd = { 'sr', 'lsp' }, filetypes = { 'rust' } })` and `vim.lsp.enable('sr')` to your configuration. |
   | Helix | In `languages.toml`, add a language server `sr` with `command = "sr"` and `args = ["lsp"]`, and select it for Rust. |
   | Vim 9 | Start `sr lsp` from an LSP plugin for Rust files, or use the plugin in the Subrosa repository at `editors/vim`. |

4. Open the project and save a Rust file once. The first saved check gives the facts. Then go to the definition of a
   name to confirm the setup.
   Each save runs the build scripts and procedural macros of the project, so open only a project that you trust.
   In an untrusted VS Code or Cursor workspace, the extension stays off.

If nothing answers, run `sr lsp --help` in the terminal of the editor. An error there names the cause.
The output channel or log of the language client shows each message of `sr`.

Your editor updates its extension. Run `sr self update` to update the server, which gives most of the improvements.

## Limits of the preview

- Navigation and hover come from the last saved check. After an edit outside one function body, they decline until the
  next save. A new item or import completes after its save.
- Type errors show on save, not while you type.
- Rename, auto-import, signature help and inlay hints are not available yet.
- Formatting declines when `rustfmt.toml` sets `max_width`.
- RustRover and the JetBrains Rust plugin are not supported. Their own analysis shows each finding and completion a
  second time.

Report problems in the [Subrosa issues](https://github.com/rebasedinc/subrosa/issues). Give the output of `sr --version`.
