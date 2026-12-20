# Subrosa and Cargo

Subrosa saved the most time when we ran a command again without editing a file.
It finished faster in all 48 repeat runs. With empty outputs, the tools usually tied.

## When was Subrosa faster?

| Task | Faster | Tie | Slower |
| --- | ---: | ---: | ---: |
| No edits | 48 | 0 | 0 |
| Edit code | 24 | 16 | 8 |
| Cold start | 2 | 48 | 10 |
| Check or update lock | 16 | 1 | 7 |
| **Total** | **90** | **65** | **25** |

A cold start uses empty output directories. Edits change application code or a dependency.
We compared Tokio, ripgrep, and Oxc on macOS Arm64, Linux x64, Linux Arm64, and Windows x64.
Each tool ran once per task. We counted times within 10% of Cargo’s elapsed time as ties.
We excluded 12 of 192 comparisons because creating a new lock produced different dependency graphs.

[Compare projects](comparisons.md) · [Compare platforms](studies/2026-12-17/README.md#results) · [See individual Mac timings](studies/2026-12-17/README.md#macos-arm64)

## Eight Tokio builds at once

We started eight builds together on an Apple M1 Pro. Each worktree had empty outputs and one job.
Elapsed time ends when the last build finishes. CPU time adds up work across all eight builds.

[![Eight Tokio builds. Elapsed time was 20.0 seconds for Cargo and 13.4 for Subrosa. CPU time was 123.2 seconds for Cargo and 15.6 for Subrosa.](../assets/tokio-parallel.png)](studies/2026-12-16/README.md#eight-builds-at-once)

Subrosa took 33% less time to finish all eight builds. It used 87% less CPU time than Cargo.
The [worktree study](studies/2026-12-16/README.md#tokio-worktrees) measured each tool once. It also reports memory and disk use.

## More results

- [Build compatibility](compatibility/README.md) and [dependency resolution](resolution/README.md)
- [Migrating Bun](bun/README.md) and [release sizes](release/README.md)
- [December 17 study](studies/2026-12-17/README.md) and [December 16 study](studies/2026-12-16/README.md)
- [v0.2 candidate](raw/v0.2/README.md) and [v0.1 results](raw/v0.1/README.md)
- [December 10 study](https://github.com/rebasedinc/subrosa/blob/11879e0b3a9fdd23a98dfd6499f42f088ec228d8/benchmarks/raw/2026-12-10/report.md) · [Additional comparisons](https://github.com/rebasedinc/subrosa/blob/11879e0b3a9fdd23a98dfd6499f42f088ec228d8/benchmarks/additional/README.md)
