# Use the same Rust in your terminal and editor

Run the compiler and rust-analyzer for the workspace you have open, even when another project uses a different Rust release.

## Before you start

Use a build of Subrosa that includes `sr toolchain`. The 0.2.0 release predates this command.
Run `sr toolchain --help` and check for `list` and `run`. A source build can print the same version as the release.

Open the root of a Cargo project or a native Subrosa project.
The first run can fetch missing tools. A build needs the [host build tools](install.md).
Use an editor that accepts a server command, arguments, and a working directory.
The examples use two workspaces on an Apple Silicon Mac. Your versions and compiler commits can differ.

## Check the open workspace

1. Run `sr toolchain list --offline`. Find the entry with a `selected` line.
   The command inspects the machine without installing Rust.
   This excerpt shows a local compiler that the machine configuration selects.

   ```console
   $ sr toolchain list --offline
     selected   machine configuration
     host       aarch64-apple-darwin
   ```

2. Ask the selected compiler for its version. If the inventory has no selection, this command can install a missing compiler.

   ```console
   $ sr toolchain run rustc -- --version
   rustc 1.100.1 (20ddd0171 2026-11-25)
   ```

3. Check the language server that the editor will start.

   ```console
   $ sr toolchain run rust-analyzer -- --version
   rust-analyzer 1.100.1 (20ddd0171 2026-11-25)
   ```

4. Configure the language server in your editor.

   | Setting | Value |
   | --- | --- |
   | Executable | `sr` |
   | Arguments, in order | `toolchain`, `run`, `rust-analyzer` |
   | Working directory | The workspace root |

5. Restart the server after a toolchain change.

The editor starts `sr toolchain run rust-analyzer` without `--version`.
For native project discovery and checks on save, follow the [editor setup](editors.md).

## Switch to another workspace

1. Open a terminal in the second workspace. This example uses `nightly-2026-12-05`.
2. Check the compiler again.

   ```console
   $ sr toolchain run rustc -- --version
   rustc 1.102.0-nightly (61893d563 2026-12-04)
   ```

3. Check the server version in this workspace.

   ```console
   $ sr toolchain run rust-analyzer -- --version
   rust-analyzer 1.102.0-nightly (61893d563 2026-12-04)
   ```

The compiler and server now report the second workspace's release.
The date in parentheses identifies the compiler commit. It can differ from the nightly date.
Subrosa sets the search path for the child process. Your shell keeps its default.
A plain `cargo` or `rustc` still follows your shell settings.

## Check formatting before a commit

1. Open the workspace that contains the file. Replace `src/main.rs` with your file path.
2. Pass the formatter arguments after `--`.

   ```console
   $ sr toolchain run rustfmt -- --check src/main.rs
   ```

The formatter prints nothing and exits with code zero when the file matches its rules.
If a borrowed compiler lacks rustfmt, Subrosa can install a matching copy in the store.
If the release lacks the component, keep the current selection and [check the available releases](install.md#change-rust-without-updating-packages).

## For coding agents

Run `sr toolchain list --offline --format json`. Read one `rust-installation` object per line.
Use the entry with a non-null `selected` field. Report its `release`, `host`, `origin`, and selection reason.
Stop on a nonzero exit. If no entry has a selection, report that result before you run a tool.

## Next

- [How Subrosa selects Rust](concepts/toolchains.md)
- [Change Rust without updating packages](install.md#change-rust-without-updating-packages)
- [Keep a compiler for offline use](install.md#keep-or-remove-rust-installations)
