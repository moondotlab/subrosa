# Rust builds across worktrees on December 16, 2026

This study compares [Subrosa `1599e04`](https://github.com/rebasedinc/subrosa/commit/1599e04704efbe613f89452ab94663b4d42a67a9) with Cargo on four native hosts.
The study ran on December 15 and 16, 2026 UTC. Each verified pair measures each tool once.
Of 304 planned pairs, 250 passed comparison. Of those, 116 have all resource readings.
The ten-project release plan requires 760 pairs with all readings for full coverage.

## Tokio worktrees

We built the same Tokio commit in two worktrees on an Apple M1 Pro.
Each tool had its own outputs. We timed the second build, then edited a source file in that worktree and built again.

| Task | Cargo | Subrosa |
| --- | ---: | ---: |
| Build in a second worktree | 5.19 s | 0.22 s |
| Rebuild after the first edit | 0.35 s | 0.55 s |

### Eight builds at once

We started eight Tokio builds together, each in a separate worktree with empty outputs and one job.
Elapsed time ends when the last build finishes. CPU time adds up work across all eight builds.

| Measurement | Cargo | Subrosa |
| --- | ---: | ---: |
| Elapsed time | 20.0 s | 13.4 s |
| CPU time | 123.2 s | 15.6 s |
| Peak memory | 3,216 MiB | 573 MiB |
| Disk space after the builds | 1,189 MiB | 346 MiB |

These are single observations. See the [measurement methods](../../../benches/README.md) and [machine settings](#inputs).

## Read the results

<details>
<summary>Download the original measurements</summary>

[Elapsed time](../../raw/2026-12-16/timings.csv) · [Resource measurements](../../raw/2026-12-16/metrics.csv) · [Test conditions and status](../../raw/2026-12-16/commands.csv) · [Report data](report.json)

The CSV files record time in nanoseconds and storage in bytes. Blank times mark missing or incomparable results.
The report lists Cargo first and Subrosa second. It uses seconds and MiB.

</details>

A difference within 10% of Cargo's elapsed time counts as a tie.
For a comparison across hosts, divide Cargo's time by Subrosa's time on each host.
Take the geometric mean of the four ratios.
Each platform has equal weight. A missing platform leaves the mean unavailable. Each verified pair still counts toward the platform totals.

A short command can finish before the first storage or memory sample. Missing counters do not invalidate verified elapsed times.
A different graph excludes a fresh resolution from all timing claims. The inventory retains the outcome.
The resolution, compatibility and distribution sections in the JSON retain the earlier studies. They add no timing pairs here.

## Coverage

| Platform | Verified | All counters | Different graphs | No timing | Faster | Tie | Slower |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| macOS Arm64 | 67/76 | 31 | 3 | 6 | 26 | 25 | 16 |
| Linux x64 | 66/76 | 29 | 3 | 7 | 21 | 20 | 25 |
| Linux Arm64 | 63/76 | 27 | 3 | 10 | 26 | 16 | 21 |
| Windows x64 | 54/76 | 29 | 3 | 19 | 24 | 12 | 18 |

Each host had 60 minutes for timed commands and verification. Only hd-lang could use up to 60 additional minutes on the Mac.
Setup had a separate limit. When a host reached its limit, the driver recorded unfinished work and could mark later workflows as `setup`.
The Mac stopped measurements before the two-hour limit. Cleanup and reporting took the recorded time five seconds past that limit.
No missing result counts as a tie.

On macOS, hd-lang documentation failed verification. All three outputs had 2,819 HTML files.
The two Cargo builds differed on seven constant pages and one generated source path.
After the approved check of two shared pages, Subrosa differed on 770 more pages where both Cargo builds agreed.
The stored hashes cannot identify the differing bytes. The warm documentation comparison requires a verified first build.
Neither result contributes a time.

| Platform | Project | Workflows without a verified time, excluding different graphs |
| --- | --- | --- |
| macOS Arm64 | hd-lang | doc, warm-doc, tree-8, lock, locked, update |
| Linux x64 | hd-lang | doc, warm-doc, release, tree-8, lock, locked, update |
| Linux Arm64 | hd-lang | test, warm-test, edit-test, doc, warm-doc, release, tree-8, lock, locked, update |
| Windows x64 | hd-lang | All 19 |

## Inputs

The Mac used an Apple M1 Pro. Linux x64 used a `c8i.2xlarge` instance. Linux Arm64 used a `c8g.2xlarge` instance.
Windows x64 used a `m8i.4xlarge` instance. Both tools used the same compiler, job count and input lock within each locked pair.
The default was eight jobs per command and two for hd-lang. Eight concurrent worktrees used one job each.
The jobs column in the measurements gives the project default. The time for eight worktrees ends when the last client exits.
The Mac file event service used about one core at preflight. One observation gives no estimate of variation.

| Project | Release | Toolchain | Lock change |
| --- | --- | --- | --- |
| oxc | [0.163.0](https://github.com/oxc-project/oxc/tree/fb1f146b8c52beeda053eca28fc0cf0fb48b7c9d) | 1.100.1 | `cookie` 0.18.1 to 0.18.3 |
| ripgrep | [16.0.0](https://github.com/BurntSushi/ripgrep/tree/669cb4c755db20b26c3af3d923c042ae224c7496) | nightly-2026-12-05 | `serde_json` 1.0.154 to 1.0.157 |
| tokio | [1.54.2](https://github.com/tokio-rs/tokio/tree/6eb667dfcfb290b906e40949bb2eccf27a6212fc) | nightly-2026-12-05 | None |
| hd-lang | [0.0.11](https://github.com/HerringtonDarkholme/hd-lang/tree/39820db59ba62977047d6b2c97bc7801abb224c8) | 1.100.1 | `serde_json` 1.0.154 to 1.0.157 |

<details>
<summary>Lockfile SHA-256 digests</summary>

**oxc**

- Upstream `4153524b902b87e104d3591ac35d66000125330538cc9aae00f2ad9349c99ae8`
- Benchmark `0590c9212c8ce56cbba3a972dc8577313ec8967c1a038e42f7ca7a9a180cf95d`

**ripgrep**

- Upstream `4216c9689e2f80812a51abde30731dbbf5f36d404fda3945bb50f10973336361`
- Benchmark `c3820624f7e8529f472fe650727f198cc740b56a6198c9498f08855b6280baf2`

**tokio**

- Upstream `3a08281c974ee51a496f7470e68db2598d762d5198cd544926ebb9f20bfe42d3`
- Benchmark `3a08281c974ee51a496f7470e68db2598d762d5198cd544926ebb9f20bfe42d3`

**hd-lang**

- Upstream `2ea2f66005ff960501d553f0fbc3b733b7a7a951d397a554ab07c3437826da81`
- Benchmark `ef8b09dc0b7185fce1a8d70666e7c9a6ef46d70dceb0aa82e45582130d7d4106`

</details>

Both Oxc copies permit Zlib for `zlib-rs` 0.6.7 in addition to the upstream permission for `foldhash`.
Tokio retained its Unicode-3.0 permission for `unicode-ident` and its exception for `RUSTSEC-2026-0441` on `pin-utils`.
The native reviews expire on January 15, 2027. An isolated signer attested to the pinned RustSec archive for Oxc for 23 hours.

Only fresh Oxc resolution had publication age exceptions for `itertools`, `oxc-css-parser`, `oxc-htmlish-parser` and `oxc-markdown-parser`.
They expire on December 22, 2026. The locked workflows retained the seven-day rule.

## Benchmark drivers

The Mac retained 37 verified pairs across corrections to the benchmark driver. Each host kept its original Subrosa executable.
The combined study keeps each driver ID in the measurements. It contains no duplicate verified pair.
The single-driver release command cannot recreate this combined study.

| Driver | Verified pairs | Scope |
| --- | ---: | --- |
| `0863aea934be946431f8c59d9f699c8a6bc8a7ed` | 3 | Mac Oxc checks |
| `d52cb1b3844965fba2742590a980e77ab1c3de38` | 31 | Mac ripgrep and Tokio after the library consumer correction |
| `11a7489533edb9e23e00943431f9ad9fa1f57748` | 3 | Mac ripgrep tests with the upstream executable lookup |
| `d006928c8f45f52b357b2e65c01a81ddda0c326b` | 213 | Remaining Mac measurements and all guest measurements |

The driver validates multi-crate rustdoc's variable crate name separately on `help.html` and `settings.html`.
It compares every other public HTML byte. The graph check accepts an exact union of target conditions within the same dependency kind.
The checks retain both original graphs.
