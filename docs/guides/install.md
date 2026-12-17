# Install

Install the native `sr` executable for your host. The installer needs neither Cargo nor a GitHub account.

The [download page](https://subrosa.sh/download) shows the published version and its installation command.

`sr` runs on Apple Silicon Macs, Linux x64 and ARM64, and Windows x64. On macOS and Linux, the installer needs
`curl`, `tar`, and OpenSSH with signature support. On Windows, it uses PowerShell, Windows `tar.exe`, and OpenSSH
from Windows or Git for Windows. Builds need Xcode Command Line Tools on macOS, a C linker on Linux, or Visual
Studio Build Tools on Windows.

## Install the latest release

On macOS or Linux:

```sh
curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://github.com/rebasedinc/subrosa/releases/latest/download/install.ps1 | iex
```

The installer puts `sr` in `~/.local/bin` (`%USERPROFILE%\.local\bin` on Windows). For a new installation, it prints
the version, revision, and path. If the directory is missing from `PATH`, the installer prints the line to add.

Check the result:

```sh
sr --version
```

The installer stops on Intel Macs, Windows on Arm, and other hosts without a release.

To install the bundled migration skill, run `sr skill install` in your project.
The command registers the skill in the project's agent instructions. [Use the migration skill](migrate.md#use-the-migration-skill)

To install in another directory, set `SUBROSA_INSTALL`. If `sr` is already installed, the installer updates it and
keeps the old executable as `sr-previous`.

## Build Subrosa from source

1. Open a clean Subrosa checkout with the toolchain in `rust-toolchain.toml`.
2. Build the archive for your host from the repository root.

   ```sh
   cargo xtask dist build
   ```

3. Extract the archive from `target/dist/release/`.
4. Put `sr` on your `PATH`. On Windows, use `sr.exe`.

## Inspect Rust installations

The `sr toolchain` commands in this guide require a build newer than the 0.2.0 tag.
Run `sr toolchain --help` to check your executable.

Run `sr toolchain list --offline` from any directory. The command installs nothing.
Run it inside a project to see which compiler the project selects and why.

Subrosa reads a *borrowed* installation from rustup or a machine setting.
Its owner controls the files. Subrosa stores a *managed* installation in the shared store.
The host runs the compiler. Each target has an installed Rust standard library.

This excerpt shows a borrowed installation on an Apple Silicon Mac.
Subrosa cannot track every use of an external tool.

```text
  host       aarch64-apple-darwin
  components cargo clippy llvm-tools rust-analyzer rust-docs rust-src rustc rustfmt
  last use   unknown · 0 B reclaimable
```

For scripts, run `sr toolchain list --format json`. Read one `rust-installation` record per line.
Check `origin`, `selected`, `workspaces` and `retained` before removal. A null `last_use` means unknown.
The `reclaimable` field counts bytes that this installation alone can release.
Stop on a nonzero exit status. Read the diagnostic before you change the project.

## Use the project compiler

[Match your terminal and editor](workspace-rust.md) when you switch between workspaces.

Subrosa can install Rust without rustup. The first installation needs access to the Rust distribution or a local mirror.
In a native project, run `sr lock` first if the project has no lock.

1. Run `sr toolchain install` in the project. The command uses the compiler and components of the project.
2. Run `sr toolchain run rustc -- -vV`. Compare the release and commit with `subrosa.lock`.
3. Run other tools through the same command. Put their arguments after `--`.

```sh
sr toolchain run cargo -- --version
sr toolchain run rustfmt -- --version
sr toolchain run cargo-clippy -- --version
sr toolchain run rust-analyzer -- --version
```

For an editor, set the server command to `sr toolchain run rust-analyzer` and the working directory to the project root.
The child process gets the selected compiler on its search path. Your shell keeps its settings.

If a borrowed release lacks the formatter, run `sr toolchain install --component rustfmt`.
Run `sr toolchain run rustfmt -- src/lib.rs` to use the managed copy.
For a target library, run `sr toolchain install --target wasm32-unknown-unknown`.
Include the target in the project's `[toolchain]` settings if every checkout needs it.

## Change Rust without updating packages

1. Run `sr toolchain update --plan` in the native project. Check the old and new releases.
2. Run `sr toolchain update` to update stable or beta. The command preserves the locked package records.
3. To change an exact release or dated nightly, run `sr toolchain pin 1.99.1` or `sr toolchain pin nightly-2026-10-15`.
4. Review `subrosa.toml` and `subrosa.lock` together. Restore both files to return to the previous selection.

If the distribution lacks a required component, the project keeps the previous compiler.
Choose another release that supplies the component. A script can compare `previous` and `release` in the `rust-change` record.

## Keep or remove Rust installations

1. Copy the managed installation ID from `sr toolchain list`. Replace `ID` below with that value.
2. Run `sr toolchain keep ID` to protect an installation for offline use. Run `sr toolchain keep ID --release` to end protection.
3. Run `sr toolchain remove ID --plan` for one installation or `sr toolchain remove --unused --plan` for unused installations.
4. Check the workspace paths and the bytes that removal can free. Remove `--plan` to apply the change.

To remove one optional component, run `sr toolchain remove ID --component rust-src`.
For one target library, run `sr toolchain remove ID --target wasm32-unknown-unknown`.
Subrosa keeps the host compiler and its standard library for both commands.

The `rust-removal` record gives each decision in `items`. The total in `bytes` counts shared files once.
Active operations can prevent removal. Check the plan again after they finish.
To install a removed release again, run `sr toolchain install` in the project that locks it.

## Install one version

Give the version to the installer. Add the revision as a second argument to require that exact build.

```sh
curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh -s -- 0.1.0
```

```powershell
& ([scriptblock]::Create((irm https://github.com/rebasedinc/subrosa/releases/latest/download/install.ps1))) 0.1.0
```

## What the installer checks

The installer replaces `sr` only after these checks pass.

1. The SHA-256 of the archive has the signature of the release key.
2. If you gave a version, the archive states that version.
3. If you gave a revision, the archive states that revision.

The fingerprint of the release key is `SHA256:tJ8Cd3aEWFm3WQuXiLyqhyb9VSo1W2c5AzXv+ZvXOXA`.

## Check an archive by hand

Each [release](https://github.com/rebasedinc/subrosa/releases) lists each archive with its `.sha256` and
`.sha256.sig` files. On macOS or Linux, run this in an empty directory. Set `archive` to the file for your host.

```sh
archive=subrosa-aarch64-apple-darwin.tar.gz
(
  set -eu
  base=https://github.com/rebasedinc/subrosa/releases/latest/download
  for file in "$archive" "$archive.sha256.sig"; do
    curl -fsSLO --max-time 120 "$base/$file"
  done
  if command -v sha256sum >/dev/null; then
    sha256sum "$archive" > checksum
  else
    shasum -a 256 "$archive" > checksum
  fi
  printf '%s\n' 'loadingalias ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIBTKsMmaEC5lI60gBO1YhukiNOVX1DSBS3F6ryas5qhf' > signers
  ssh-keygen -Y verify -f signers -I loadingalias -n loadingalias/subrosa:cargo-xtask-dist-build \
    -s "$archive.sha256.sig" < checksum
)
```

The signature check ends with the fingerprint above. Each public release also has SLSA provenance.
Log in to GitHub CLI. Set `tag` to the release tag of the archive you downloaded.

```sh
commit=$(gh api "repos/rebasedinc/subrosa/commits/$tag" --jq .sha)
gh attestation verify "$archive" --repo rebasedinc/subrosa \
  --signer-workflow rebasedinc/subrosa/.github/workflows/release.yml \
  --source-ref "refs/tags/$tag" --source-digest "$commit"
```

Stop if either verification command fails. Check that the archive, tag and source revision belong to the same release.
The attestation ties the archive to the release workflow and revision. It does not list every dependency that the linker included.
If the release includes a [receipt bundle](supply-chain/releases.md#verify-a-subrosa-release), check the signed inputs for your platform.
For a separate check of embedded Rust dependencies, see [Check a binary](supply-chain/releases.md#check-a-binary).
A binary audit reports SR6021 when an executable lacks that inventory. An archive attestation cannot supply the missing inventory.

## Update and roll back

```sh
sr self update          # install the latest release
sr self update 0.1.0    # select a published version
sr self rollback        # restore the previous executable
```

The update makes the same checks as the installer. It keeps the replaced executable as `sr-previous`. If a check
fails, `sr` replaces nothing and reports `SR7016`. If the new `sr` does not start, run `sr-previous self rollback`.

To update with no network, put the archive for your host and its `.sha256.sig` file in one directory. In that
directory, run `sr --set releases="$PWD" self update`.

## Remove

Delete `sr`, its backup, and the install lock while no `sr` runs:

```sh
rm -f ~/.local/bin/sr ~/.local/bin/sr-previous ~/.local/bin/.sr-install.lock
```

```powershell
$bin = Join-Path $env:USERPROFILE '.local\bin'
'sr.exe','sr-previous.exe','.sr-install.lock' | ForEach-Object { [IO.File]::Delete((Join-Path $bin $_)) }
```

This keeps the store and the machine configuration. Before you remove `sr`, run `sr query config` to see where the
store is.

## Next

- [Try it on a Cargo project](first-steps.md)
- [Support and limits](reference/support.md)
