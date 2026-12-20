# Install Subrosa

You can install `sr`, the Subrosa command for Rust projects, before you install Rust.

## macOS or Linux

Use Apple Silicon on macOS or x64 or Arm64 on Linux.
The installer needs `curl`, `tar`, `ssh-keygen` and either `sha256sum` or `shasum`.

```sh
curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh
```

## Windows

Use PowerShell on Windows x64 with `tar.exe` and either OpenSSH or Git for Windows.

```powershell
irm https://github.com/rebasedinc/subrosa/releases/latest/download/install.ps1 | iex
```

## Check the installation

The installer verifies the archive against its signed checksum.
It puts `sr` in `~/.local/bin` on macOS and Linux or `%USERPROFILE%\.local\bin` on Windows.

1. Follow any printed instructions for `PATH`. If you changed it, open a new terminal.
2. Run `sr --version`. Compare the version and revision with the release.
3. [Try a Cargo workspace](try-cargo.md) or [start a new project](start-a-project.md).

To update Subrosa, run `sr self update`. To restore the previous executable, run `sr self rollback`.
[Rust toolchains](manage-rust.md) have a separate update command.
