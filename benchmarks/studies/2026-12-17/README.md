# Subrosa and Cargo on December 17, 2026

We compared Subrosa [`5c2eb32`](https://github.com/rebasedinc/subrosa/commit/5c2eb32818a056500e054433e73a16695352e792) with Cargo on three projects and four platforms.
The benchmark driver and the executable used the same commit.
The study covers 16 workflows per project. It excludes the three extra worktree workflows from the [December 16 study](../2026-12-16/README.md).

## Results

180 of the 192 planned pairs passed verification. Subrosa finished faster in 90 comparisons, tied in 65 and took longer in 25.
We excluded 12 fresh locks because the tools selected different dependency graphs.

| Platform | Verified | All counters | Different graphs | Faster | Tie | Slower |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| macOS Arm64 | 45/48 | 16 | 3 | 25 | 17 | 3 |
| Linux x64 | 45/48 | 16 | 3 | 23 | 19 | 3 |
| Linux Arm64 | 45/48 | 18 | 3 | 23 | 18 | 4 |
| Windows x64 | 45/48 | 20 | 3 | 19 | 11 | 15 |
| **All** | 180/192 | 70 | 12 | 90 | 65 | 25 |

Each verified pair measures each tool once. The timer covers the command. It excludes setup and output verification.
A difference within 10% of Cargo’s elapsed time counts as a tie.
The [Mac table](../../../README.md#macos-arm64) shows the individual times in milliseconds.

The [main table](../../../README.md#benchmarks) divides Cargo’s time by Subrosa’s time on each platform.
It shows the geometric mean only when all four pairs pass verification.

70 verified pairs have all resource readings.
A short command can finish before the first memory or storage sample. A missing counter leaves the elapsed time usable.
One observation per pair gives no estimate of variation.

## Read the records

- [Elapsed time](timings.csv) gives one row per planned pair. The times use nanoseconds. Incomparable or missing times stay blank.
- [Measurements](metrics.csv) give the counters, their collection methods, compiler versions and revisions for each verified pair.
- [Command inventory](commands.csv) lists the workflow, status and reproduction command for each pair.
- [Report data](../../raw/v0.3/report.json) lists Cargo first and Subrosa second. It uses seconds for time and MiB for memory and disk space.

The version and tag fields in `report.json` identify the planned v0.3 release. The executable reported `0.2.0` at the measured commit.
The resolution, compatibility and distribution sections retain their own earlier revisions. They supply no timings for this study.
The full release plan covers 760 pairs. This study covers a subset.

## Inputs

| Project | Release | Rust toolchain | Benchmark lock |
| --- | --- | --- | --- |
| Oxc | [0.163.0](https://github.com/oxc-project/oxc/tree/fb1f146b8c52beeda053eca28fc0cf0fb48b7c9d) | `1.100.1` | `cookie` 0.18.1 to 0.18.3 |
| ripgrep | [16.0.0](https://github.com/BurntSushi/ripgrep/tree/669cb4c755db20b26c3af3d923c042ae224c7496) | `nightly-2026-12-05` | `serde_json` 1.0.154 to 1.0.157 |
| Tokio | [1.54.2](https://github.com/tokio-rs/tokio/tree/6eb667dfcfb290b906e40949bb2eccf27a6212fc) | `nightly-2026-12-05` | Upstream lock |

Each tool could use up to eight jobs. The Mac used an Apple M1 Pro with 16 GiB of memory.
Linux x64 and Windows x64 used `c8i.2xlarge` instances. Linux Arm64 used `c8g.2xlarge` instances.
The temporary instances had eight logical CPUs and 16 GiB of memory each.
Other processes ran on the Mac during setup. Short timings can vary with host activity.

The [project table](../../../xtask/src/bench.rs) pins the source revisions and lock digests.
Both tools started each locked comparison with the same lock.
The [reproduction guide](../../../benches/README.md#select-stable-releases) lists the upstream digests and the exact workflow selection.

Each platform used one Subrosa executable across all of its measurements.

| Platform | Executable SHA-256 |
| --- | --- |
| macOS Arm64 | `50566a11193e08573a3618992d6068ea7e2bb9f6a731778b32a868f48b0a654b` |
| Linux x64 | `72d279aeaed279343244dd3742e0e87af6f97c234268b334ea28ae90a872abd3` |
| Linux Arm64 | `3ad04c33af97ef9f2d807f21a6476549610d87201c07b8765ac7abeb6ad19841` |
| Windows x64 | `6f9bf5e0c8dfaf4b8a594246654666648f706646c2bfaa16378d3eb4bd5d20c6` |

## Policy inputs

The study reused the benchmark reviews for these releases.
Tokio retained its Unicode-3.0 permission for `unicode-ident` and its exception for `RUSTSEC-2026-0441` on `pin-utils`.
Both Oxc copies allowed Zlib for `zlib-rs` 0.6.7 in addition to `foldhash`.
Those reviews expire on January 15, 2027.

Only fresh Oxc resolution used publication age exceptions for `itertools`, `oxc-css-parser`, `oxc-htmlish-parser` and `oxc-markdown-parser`.
Those exceptions expire on December 22, 2026. Locked workflows retained the seven-day rule.
Use [reviewed policies](../../../benches/README.md#use-reviewed-policies) for the corresponding benchmark inputs.

## Verification

The hosts ran the benchmarks directly. The driver checked the candidate archive and executable on each host.
The first Tokio export stopped before timing because the imported exceptions lacked review details.
The study uses the runs with the approved details.

The initial Linux installations of Rust 1.100.1 lacked Clippy. `SR2005` blocked the initial check and its two dependent workflows.
After installing Clippy, we repeated only `check` and its dependent workflows, `warm-check` and `edit-check`, on Linux.
The table counts the verified result once for each platform, project and workflow.

Windows completed every Oxc measurement before the host reached its time limit during the first Tokio verification.
The timeout message split one Oxc graph record. We reassembled its original bytes and verified the graph against Cargo’s graph.
The driver validated all 16 Oxc records.
A separate Windows host ran only the 16 Tokio workflows. Each verified timing appears once.
