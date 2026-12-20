# Check target support

Check which targets we compiled, linked and ran before you deploy.

We cross-compiled the [portable build examples](build-for-a-target.md) and related fixtures on Apple Silicon.
The Linux checks also built and ran both GNU versions on each architecture.

| Fixture | What we verified |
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

## Build requirements

Linux GNU x64 and ARM64 accept glibc versions 2.17 through 2.44. A linker override conflicts with a version suffix.
The pure Rust fixture needs no cross-GCC or Docker. Native dependencies can require target headers, libraries and C or C++ tools.
With managed Rust, Windows GNU uses the MinGW libraries from the selected Rust distribution.
Use a local NDK with `ANDROID_NDK_HOME` for Android ARM64. For MSVC, supply `VCToolsInstallDir`, `WindowsSdkDir` and `WindowsSDKVersion`.
Subrosa does not download or accept licenses for those SDKs.
