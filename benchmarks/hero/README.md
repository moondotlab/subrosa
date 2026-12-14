# Earlier homepage benchmark study

The [December 10 driver](https://github.com/rebasedinc/subrosa/blob/11879e0b3a9fdd23a98dfd6499f42f088ec228d8/benchmarks/hero/README.md) defines the commands and tools behind these records.
The [native release plan](../../benches/README.md) excludes these observations.

## Earlier competitor comparison

These December 10 runs used a development build, mbx 1.32.0, and Mitts 0.5.10. [v0.1 performance](../comparisons.md)
Each card record gives the individual samples, output checks, tool order, and executable digests.
A failing output check excludes that setup from the comparison. [Card records](2026-12-10/hero.jsonl)

The table gives whole milliseconds for subrosa and the fastest comparison setup that passed every output check. Each setup ran once.

| Platform | Second worktree | Five concurrent builds |
| --- | --- | --- |
| macOS Arm64 | 125 / 530 (Mitts) | 7,964 / 11,372 (Mitts) |
| Linux x64 | 41 / 52 (Mitts) | 8,993 / 15,289 (mbx) |
| Linux Arm64 | 43 / 51 (Mitts) | 10,048 / 18,503 (Mitts) |
| Windows x64 | 556 / 3,524 (Mitts) | 20,206 / 30,733 (Mitts) |

The Windows ripgrep worktree passed its output checks. Its driver suppressed the Cargo project flags.
The time for that worktree cannot establish a speedup with matching compiler settings. [Comparison scope](https://github.com/rebasedinc/subrosa/blob/11879e0b3a9fdd23a98dfd6499f42f088ec228d8/benchmarks/raw/2026-12-10/additional/follow-up.md)

The separate ripgrep controls pair one tool with subrosa on the same host.
Compare the two timings within that pair. [Worktree controls](2026-12-10/worktree-controls.jsonl)

The mbx release sources identify the exact dependency lock and license.
[1.32.0 lock](https://github.com/jdx/mr-boxington/blob/97d83bf6bee6ea1b9d8d594c4c5c1acbe013ce27/Cargo.lock) · [1.32.0 license](https://github.com/jdx/mr-boxington/blob/97d83bf6bee6ea1b9d8d594c4c5c1acbe013ce27/LICENSE).
The earlier macOS check and build runs used mbx 1.31.0.
[1.31.0 lock](https://github.com/jdx/mr-boxington/blob/5248965f61bfb414a3faae30e547bcef45ea9d44/Cargo.lock) · [1.31.0 license](https://github.com/jdx/mr-boxington/blob/5248965f61bfb414a3faae30e547bcef45ea9d44/LICENSE).

## Worktrees

Each tool built ripgrep in two worktrees. The second worktree started with empty outputs.
The search result had to change after the edit.

## Parallel

Five concurrent builds of Tokio used distinct changes. Each build had to report only its own warning.

## Tests

The study checked rustls with the ring provider. It added one integration test after the first run.

## Correctness

Six cases changed an undeclared input of a build script or a procedural macro.
Each new result had to match the changed input.

## CI

The separate Bevy study counted GitHub runner time across two shards for each setup.
