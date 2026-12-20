# Tools and deployment targets in Subrosa 0.4.0

Use the 0.4.0 candidate for these examples. The 0.3.0 release does not include the new commands.

## Install a tool for yourself

Use `sr install ripgrep` from any directory. It prints the version, the executable name `rg` and its path.
The personal installation uses your configuration and its own solution. It leaves shell profiles and the current project alone.

| Task | Command |
| --- | --- |
| Show installed names and paths | `sr tool list` |
| Update within the original requirement | `sr tool update ripgrep` |
| Restore the previous copy offline | `sr tool rollback ripgrep --offline` |
| Remove both copies | `sr uninstall ripgrep` |
| Run once outside a checkout without installing a name | `sr tool run ripgrep@16.0.0 -- --version` |
| Select a fallback compiler outside a project | `sr toolchain default stable` |
| Check for a new release of that channel | `sr toolchain update --user --plan` |

Subrosa keeps the exact compiler release until you update it. An explicit compiler mapping or a project pin takes precedence.
The child process receives the selection. Other shells keep their compilers.

## Share a tool with a team

Run `sr add --tool ripgrep` in a trusted Subrosa workspace. Run `sr tool run ripgrep -- --version`.
Commit the [declaration and lock](lock-a-tool.md) together.

Builds and tool runs prepare their own inputs. Use `sr install --locked` to prepare the checkout ahead of time.
This command creates no personal links. A Cargo trial leaves the Cargo files intact.

## Migrate a script or plan a tool run

Replace `sr tool install ripgrep` and a lookup of `rg` on `PATH` with `sr tool run ripgrep --locked --` followed by the arguments.
The legacy install command copies files to the store's `bin` directory. It refuses name collisions and files without receipts.
Inspect any old links before you remove them. A personal install keeps a separate, writable copy outside the build cache.

Use `sr tool run ripgrep --locked --plan --format json` to inspect the scope, package, version, binary and acquisition policy.
A `tool-plan` record describes intent. The real run checks the lock and executable again.
Stop on `SR6008` for a declaration mismatch, `SR5013` for a changed installation or `SR5080` for a rejected signed result.
Use `sr fetch --locked` before `sr tool run ripgrep --locked --offline -- --version`.
Offline mode prevents Subrosa from fetching inputs. The program that you start can still use the network.

With a trusted team store, eligible native Apple Silicon tools can reuse signed builds from an explicit producer.
A missing result permits a source build. An invalid signature or digest stops the operation.

## Build for another target

From the root of the Subrosa repository, build the fixture twice.

```sh
cd tests/fixtures/portable
sr build -r --target aarch64-unknown-linux-gnu.2.17
sr build -r --target aarch64-unknown-linux-gnu.2.44 --locked --offline
```

Both executables remain under `target/<requested-target>/release/portable`.
Rust uses the same target library for both builds. The suffix limits the glibc symbols that the linker can select.
Subrosa checks the ELF machine, loader, dependencies and required symbol versions before it publishes the executable.
Use a plain triple with your own linker and sysroot. An override with a glibc suffix fails with `SR4031`.

Use `sr build -r --target x86_64-unknown-linux-musl` for a static Linux executable.
Use `sr build --target wasm32-wasip1` for a WASI module.
Use `sr build -r --target x86_64-pc-windows-gnu` for Windows.
With managed Rust, Subrosa gets the MinGW libraries from the pinned Rust distribution and uses its linker.

## What we verified

The first builds used an Apple Silicon host. The Linux gates also build and run both GNU versions on their own architectures.

| Fixture | Evidence for the 0.4.0 candidate |
| --- | --- |
| Linux GNU x64 and ARM64 with glibc 2.17 and 2.44 | Linked and inspected both endpoints. Ran both versions on each architecture. Neither runtime used the exact endpoint version. |
| Linux musl x64 and ARM64 | Inspected both static executables and ran each on its own architecture. |
| `wasm32-wasip1` | Linked and ran with Wasmtime. |
| macOS Apple Silicon, Intel and `universal2-apple-darwin` | Linked and inspected both slices. Ran both the separate and combined executables natively and through Rosetta. |
| ARM64 Linux with a host macro, build script or freestanding C object | Linked and inspected the executables. The C fixture needs Clang. |
| iOS ARM64 device and Intel and ARM64 simulators | Inspected the static archives, deployment commands and exported C function. No device run. |
| Android ARM64 API 21 | Linked with the local NDK r30. Inspected the shared library, imports and JNI export. No device run. |
| NetBSD x64 | Linked and inspected with an explicit Zig 0.17.1 linker. No runtime test. |
| Windows GNU and gnullvm x64 | Linked on macOS, inspected PE imports and ran both executables on Windows Server 2025. |
| Windows gnullvm ARM64 | Linked on macOS and inspected the PE machine and imports. No ARM64 runtime test. |
| Windows MSVC x64 | Linked, inspected and ran on Windows Server 2025. The Mac lacked the SDK for a cross-link. |
| FreeBSD x64 | Type-checked. The linker lacked the target libraries. |

The Linux GNU suffix accepts 2.17 through 2.44 on these two architectures. A linked file alone cannot establish runtime compatibility.
The pure Rust fixture needs no cross-GCC or Docker. Native dependencies can require target headers, libraries and C or C++ tools.
Use a local NDK with `ANDROID_NDK_HOME` for Android ARM64. For MSVC, supply `VCToolsInstallDir`, `WindowsSdkDir` and `WindowsSDKVersion`.
Subrosa does not download or accept licenses for those SDKs.
