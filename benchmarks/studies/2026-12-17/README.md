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
The [Mac table](#macos-arm64) shows the individual times in milliseconds.

The [workflow table](#workflow-comparisons) divides Cargo’s time by Subrosa’s time on each platform.
It shows the geometric mean only when all four pairs pass verification.

70 verified pairs have all resource readings.
A short command can finish before the first memory or storage sample. A missing counter leaves the elapsed time usable.
One observation per pair gives no estimate of variation.

## Workflow comparisons

For each workflow, we divided Cargo's time by Subrosa's time on macOS Arm64, Linux x64, Linux Arm64, and Windows x64.
Each cell shows the geometric mean of the four ratios. **Above 1× means Subrosa took less time.**
A dash marks different dependency graphs. Cold runs start with empty output directories. Warm runs repeat a command without edits.

| Group | Workflow | Tokio | ripgrep | Oxc |
| --- | --- | ---: | ---: | ---: |
| Cold | Build | 0.92× | 1.00× | 1.02× |
|  | Check | 0.95× | 1.02× | 0.91× |
|  | Test | 0.96× | 1.00× | 0.97× |
|  | Documentation | 0.95× | 1.04× | 0.97× |
|  | Release build | 0.96× | 0.99× | 0.99× |
| Edits | Application edit | 1.08× | 1.30× | 1.22× |
|  | Dependency edit | 0.84× | 1.17× | 0.92× |
|  | Check after an edit | 1.23× | 1.26× | 1.70× |
|  | Test after an edit | 1.19× | 1.19× | 1.07× |
| Lock | Create a lock | — (0/4) | — (0/4) | — (0/4) |
|  | Check the existing lock | 5.46× | 3.47× | 4.09× |
|  | Update one package | 1.07× | 0.81× | 0.64× |
| Warm | Build | 3.87× | 5.90× | 7.43× |
|  | Check | 3.59× | 5.56× | 6.02× |
|  | Test | 4.04× | 3.00× | 3.10× |
|  | Documentation | 5.31× | 5.51× | 5.96× |
| **All** | **Verified pairs** | 60/64 | 60/64 | 60/64 |
|  | **Faster / tie / slower** | 29 / 21 / 10 | 31 / 26 / 3 | 30 / 18 / 12 |

## macOS Arm64

On an Apple M1 Pro with 16 GiB of memory, each tool could use eight jobs.
Subrosa finished faster in 25 comparisons, tied in 17, and took longer in 3.

Each cell shows **Cargo / Subrosa** elapsed time in milliseconds. We rounded the times to one decimal place.
The three new lockfiles produced different dependency graphs.

| Group | Workflow | Tokio | ripgrep | Oxc |
| --- | --- | ---: | ---: | ---: |
| Cold | Build | 4,347.1 / 4,544.2 | 4,426.0 / 4,608.3 | 14,889.3 / 16,527.4 |
|  | Check | 3,661.6 / 3,793.5 | 2,449.7 / 2,460.2 | 12,301.9 / 14,237.9 |
|  | Test | 6,466.4 / 6,957.6 | 5,399.1 / 5,506.7 | 13,772.6 / 14,561.4 |
|  | Documentation | 3,846.8 / 4,021.2 | 2,571.4 / 2,519.0 | 12,950.8 / 14,181.7 |
|  | Release build | 4,429.4 / 4,639.5 | 9,749.0 / 10,070.2 | 25,017.7 / 24,182.4 |
| Edits | Application edit | 258.2 / 208.1 | 588.0 / 552.1 | 363.2 / 184.5 |
|  | Dependency edit | 961.8 / 1,170.3 | 614.5 / 621.4 | 4,123.8 / 4,448.3 |
|  | Check after an edit | 227.3 / 167.3 | 254.3 / 167.5 | 317.9 / 167.8 |
|  | Test after an edit | 628.5 / 502.2 | 1,061.3 / 784.3 | 1,663.7 / 1,526.5 |
| Lock | Create a lock | — | — | — |
|  | Check the existing lock | 134.9 / 11.3 | 93.9 / 10.6 | 505.2 / 80.1 |
|  | Update one package | 232.7 / 138.2 | 88.4 / 74.2 | 517.8 / 345.3 |
| Warm | Build | 130.6 / 46.1 | 121.2 / 11.4 | 289.5 / 56.7 |
|  | Check | 130.6 / 45.1 | 122.2 / 11.3 | 304.4 / 58.0 |
|  | Test | 287.0 / 33.2 | 376.7 / 38.1 | 278.5 / 89.2 |
|  | Documentation | 136.5 / 13.3 | 124.7 / 11.6 | 290.4 / 60.4 |
| **All** | **Faster / tie / slower** | 9 / 5 / 1 | 8 / 7 / 0 | 8 / 5 / 2 |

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
