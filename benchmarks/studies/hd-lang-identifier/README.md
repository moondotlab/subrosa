# Keep the caller when the build identifier changes

After a [source change](../../../docs/guides/concepts/reuse.md#find-a-build-identifier-that-delays-linking), stock rustc kept the large caller across two hd-lang edits.
It replaced one 1,000-byte object per edit.
Both Cargo and Subrosa can build this source. Subrosa never applies this change to a project.

## Inputs

Each [sample](samples.csv) used hd-lang `19b08b83`, Subrosa `c87a28c` and Rust 1.100.1.
The Mac ran macOS 27.2.1 on a 16 GB M1 Pro with two build jobs.
Both builds used the project defaults, LLVM and the Xcode linker.
The original driver passes a string constant to `hd_cache::toolchain_key`.
The second driver passes the same text from a private static byte array in a separate module.
The build script hashes the source, so the two versions have different identifiers.

1. Start each version in a separate store. Build the default members, run the Clippy check and run the selected test.
2. In `hd_command/src/lib.rs`, insert `let p0_leaf_bfb67a58 = message;` before the error print. Change its prefix to `error bfb67a58`.
3. Keep that edit. In `hd_syntax/src/highlight.rs`, start the keyword arm with `let p0_deep_bfb67a58 = self;`. Return `"keyword-bfb67a58"`.

Each edit ran the Clippy check, the build, `hd fix`, `hd doc` and the selected test once.
The test was `hd_command`'s library test `limit_tests::a_leading_format_flag_moves_after_the_command`.

## Results

| Edit | Original driver objects kept | With static | Bytes changed in the static | Sampled instructions, original driver | Sampled instructions, driver with static |
| --- | ---: | ---: | ---: | ---: | ---: |
| Error prefix | 152 of 153 | 153 of 154 | 14 | 52.69 billion | 8.65 billion |
| Keyword class | 152 of 153 | 153 of 154 | 15 | 52.76 billion | 8.75 billion |

For each edit, the new identifier, diagnostics, pages and selected test matched a clean Cargo build of that source.
The next unchanged Subrosa build reused all 165 actions. The saved executables kept their original behavior.

The original compiler invocation replaced a 6,656,664-byte object on each edit.
With the static, rustc kept the large object with the same file identity, timestamps and bytes.
The extra object increased the total size of the driver objects from 42,947,504 to 42,948,480 bytes before the edits.
All 493,952 bytes of its machine instructions matched the original version. Four references now point to the separate data.
A separate Rust 1.100.1 case changed one of two equal strings.
The caller kept the right values for both. Rustc regenerated the caller when the length changed.
An ordinary byte reader and a constant block both got new instructions. A reserved identifier still caused E0080.

Three inserted lines changed `line!()` and a tracked caller from 28 to 31.
Another function kept the same instructions but moved from line 32 to 35 in the debug table.
The compiler replaced both objects.

Process samples cover the driver compiler through its last observation. They can miss work before exit.
Other builds ran during the static comparison. Both complete workflows took longer under that load.
The samples establish object reuse. They cannot establish a wall-time gain or a comparison between build tools.

## Backend and linker checks

A separate three-crate project set its identifier through a build script.
It used the stock Cranelift component of nightly 2026-07-01 with Xcode and stock Rust 1.100.1 with LLVM and LLD.
Both configurations passed the value, length and line checks. Both rejected the reserved identifier.

On Cranelift, Subrosa `c87a28c` passed its private loader settings to the linker.
Rustc reported two warnings. An unchanged build replayed them in 829,804 bytes of JSON.
With the settings limited to the compiler, the same build emitted 313 bytes. Both builds reused all five actions.
The new build still reported requested linker output and a missing library.
These byte counts include local paths.
