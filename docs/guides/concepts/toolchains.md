# Toolchains

The lock names the Rust release of the project. Subrosa runs that release on each machine and leaves the default of
your shell unchanged.

## How Subrosa finds Rust

1. A machine setting can name a local compiler with `toolchains.<name>`.
2. Otherwise, Subrosa checks rustup for the locked release and the components that the project needs.
3. If rustup has no match, Subrosa installs the release in the store and verifies its checksums.

Subrosa never writes into rustup. In a Cargo trial, it reads `rust-toolchain.toml`. Without one, it uses the stable
release of rustup when that release meets `rust-version`.

`sr query toolchain` shows the release of a native project and where it comes from:

```console
$ sr query toolchain
origin       local stable
release      1.100.1
host         aarch64-apple-darwin
```

## Pin and update

Select the channel, extra components, and target standard libraries in the root manifest:

```toml
[toolchain]
channel = "stable"
components = ["rustfmt"]
std = ["wasm32-unknown-unknown"]
```

Commit `subrosa.lock` so that every developer and CI job uses the same release.
Run `sr toolchain update --plan` to check the next stable or beta release.
Run `sr toolchain update` to change only Rust. Use `sr toolchain pin` to change an exact version or a dated nightly.
The general `sr update` command can also change packages.

## Next

- [Use the workspace compiler in your terminal and editor](../workspace-rust.md)
- [Inspect and manage Rust installations](../install.md#inspect-rust-installations)
- [Output and diagnostics](output.md)
