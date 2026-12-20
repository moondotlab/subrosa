# Build for another target

Choose the deployment target on the build command. Subrosa prepares the Rust libraries it needs.

1. Start in a trusted project. For the demo, enter `tests/fixtures/portable` in the Subrosa repository.
   Build for ARM64 Linux with a minimum glibc version of 2.17.

   ```sh
   sr build -r --target aarch64-unknown-linux-gnu.2.17
   ```

2. Find the executable under `target/aarch64-unknown-linux-gnu.2.17/release/`.
   Rust targets `aarch64-unknown-linux-gnu`. Subrosa checks the linked executable against the requested glibc version.

## Try two versions side by side

In the same fixture, build for a second glibc version without downloading anything.

```sh
sr build -r --target aarch64-unknown-linux-gnu.2.44 --locked --offline
```

Both release directories keep a `portable` executable. They share the Rust standard library.
A 2.44 build can require older symbols. Test the executable on the systems you deploy to.

## Choose another target

| Output | Command |
| --- | --- |
| Static Linux x64 executable | `sr build -r --target x86_64-unknown-linux-musl` |
| WASI module | `sr build --target wasm32-wasip1` |
| Windows x64 executable | `sr build -r --target x86_64-pc-windows-gnu` |

On `SR4031`, check the version suffix, linker override and [target requirements](target-support.md).
Use a plain triple for a custom linker. A plain triple does not enforce the glibc limit.
