# sr toolchain run

Run `sr --format json toolchain run TOOL -- ARGS...` in the project. Pass the tool's arguments after `--`.

Supported tools are `rustc`, `cargo`, `rustfmt`, `clippy-driver`, `cargo-clippy` and `rust-analyzer`.
The project selects the compiler. Missing components can require downloads.
Use `--offline` before `--` to prevent Subrosa downloads. The child can have its own side effects.

To inspect the compiler, run `sr --format json toolchain run rustc -- --version`.
Read each `stdout` and `stderr` record as child output. Expect `text` or `base64` for non-UTF-8 bytes.

Require process exit 0 and `exit.code=0`. On Unix, `exit.signal` can replace the code.
On `SR2005`, inspect the local toolchain and requested component. Preserve the shell default.
