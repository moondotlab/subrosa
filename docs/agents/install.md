# Install sr

Install the latest stable release only with permission to change the selected executable.

macOS Arm64 or Linux x64 or Arm64 requires `curl`, `tar`, `ssh-keygen` and either `sha256sum` or `shasum`.

```sh
curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh
```

Windows x64 requires PowerShell, Windows `tar.exe` and either OpenSSH or Git for Windows.

```powershell
irm https://github.com/rebasedinc/subrosa/releases/latest/download/install.ps1 | iex
```

The default destination is `~/.local/bin/sr` or `%USERPROFILE%\.local\bin\sr.exe`. `SUBROSA_INSTALL` overrides the directory.
The installer verifies the signed archive checksum before replacing the executable. A replacement can retain `sr-previous`.

Require installer success. Check `PATH` precedence. Run `sr --format json --version`.
Match the `version` record's `version` and `revision` to the requested release. Stop on mismatch, even if installation succeeded.
