![Subrosa](assets/subrosa-banner.png)

# Build Rust. Share the work.

Subrosa is a build system, package manager, and test runner for Rust. It uses stock `rustc`.

Five worktrees can share a compiled dependency while keeping separate `target/` directories.
Subrosa checks the compiler, settings and inputs before reusing a result from the [machine store](docs/guides/concepts/store.md).

## Try it on your Cargo workspace

No migration required. Subrosa writes trial outputs under `target/.subrosa/`.
Build scripts and tests can still write files.

1. [Install `sr`](docs/guides/install.md).
2. Build from the root of a trusted Cargo workspace.

   ```sh
   sr build
   ```

3. Repeat in another worktree or the same checkout. Review compatibility warnings.

A [second `semver` worktree](docs/guides/parallel-work.md#a-second-worktree) reported `1 unit compiled · 2 units reused`.
Only the build script ran again.

[![Watch five Zed worktrees share work, verify uv test passes, and check ripgrep CI coverage.](assets/subrosa-demo.gif)](assets/subrosa-demo.mp4)

[Replay the demo](docs/guides/replay-the-demo.md) · [Compare Cargo commands](docs/guides/reference/cargo-commands.md) · [Guides](docs/guides/README.md)

| Question | Where to look |
| --- | --- |
| How much space can I reclaim? | [`sr store stats`](docs/guides/concepts/store.md#size) lists reclaimable bytes. |
| Why did a crate rebuild? | [`sr why rebuild <crate>`](docs/guides/first-steps.md#explain-an-edit) |
| Can agents build together? | [Subrosa schedules work](docs/guides/concepts/admission.md) within one CPU and memory budget. |
| Can I verify test results? | [`sr test --verify-reuse`](docs/guides/concepts/reuse.md#when-a-test-can-reuse-a-pass) reruns eligible tests and compares outcomes. |

## Compare with Cargo in CI

Keep Cargo required. With a committed `Cargo.lock`, add [`sr ci --locked`](docs/guides/ci.md#try-ci-on-a-cargo-workspace) as an optional job.
Compare test names, outcomes and skips with the same commit, compiler, features and target.

[Coding agents](docs/guides/agent-workflows.md) can run `sr --format json ci --locked`.
Read the `case` records in JSON Lines output. Stop on a nonzero exit.

In [Bun’s 145-package workspace](benchmarks/bun/README.md), Subrosa reproduced `Cargo.lock` byte for byte after [import](docs/guides/migrate.md#preview-the-changes) and [export](docs/guides/export.md).

[Did you use Subrosa again? What helped or stopped you?](https://github.com/rebasedinc/subrosa/discussions)

## Benchmarks

[Release plan](benches/README.md) · 10 projects × 19 comparisons × 4 platforms = **760 pairs**.
We check outputs and test results against a clean Cargo run.

<details>
<summary>Results pending</summary>

| Workload | Verified pairs | Elapsed time | CPU time | Peak memory | Retained disk space |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cold builds, checks, tests, docs and release builds | —/200 | — | — | — | — |
| Application edits, dependency edits, checks and tests after edits | —/160 | — | — | — | — |
| Second worktree, first edit there, eight concurrent builds with distinct edits | —/120 | — | — | — | — |
| Dependency resolution with and without a lockfile, then a package update | —/120 | — | — | — | — |
| Warm builds, checks, tests and docs without edits | —/160 | — | — | — | — |

Each row will show the geometric mean of Subrosa/Cargo ratios across projects and platforms.
Cargo is 1×. Lower is better. We will list the largest gains and slowdowns by project, platform and command.

</details>

[Cargo compatibility](benchmarks/compatibility/README.md) · [Agent index](docs/guides/llms.txt) · [Report an issue](https://github.com/rebasedinc/subrosa/issues) · [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [License](LICENSE)
