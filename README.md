![Subrosa](assets/subrosa-banner.png)

# Build Rust. Share the work.

You open a worktree for review. Its `target/` is empty. You just built the same dependencies on `main`.

Subrosa is a build system, package manager, and test runner for Rust.
It uses stock `rustc`. Worktrees on one machine share results when the compiler, settings and inputs match.

[Install Subrosa](docs/guides/install.md) · [Try it with Cargo](#try-it-on-your-cargo-workspace) · [Guides](docs/guides/README.md) · [For agents](#for-coding-agents) · [Benchmarks](#benchmarks)

| ripgrep on Linux x64 | Cargo | Subrosa |
| --- | ---: | ---: |
| First worktree | 5.43 s | 5.28 s |
| Second worktree | 5.28 s | **69 ms** |
| First edit in the second worktree | 397 ms | 403 ms |
| Undo a later edit | 375 ms | **16 ms** |
| Five concurrent worktree builds | 21.88 s | 5.47 s |
| Disk space after those builds | 1,030 MiB | 377 MiB |

[Earlier study](benchmarks/README.md) · One run per tool per step. Cargo used separate targets.
Disk totals include package homes and Subrosa’s shared store.

## Try it on your Cargo workspace

Keep `Cargo.toml`, `Cargo.lock` and your existing CI. Subrosa writes trial outputs under `target/.subrosa/`.
Build scripts and tests can still write files.

1. Build from the root of a trusted Cargo workspace.

   ```sh
   sr build
   ```

2. Repeat in [a second worktree](docs/guides/parallel-work.md#a-second-worktree) or the same checkout.
3. Compare `compiled` and `reused` counts. Review warnings about unsupported settings.

[![Watch five Zed worktrees share work, verify uv test passes, and check ripgrep CI coverage.](assets/subrosa-demo.gif)](assets/subrosa-demo.mp4)

[Replay the demo](docs/guides/replay-the-demo.md) · [Compare Cargo commands](docs/guides/reference/cargo-commands.md)

<details>
<summary>Build Subrosa from source</summary>

1. Open a clean Subrosa checkout with its [pinned toolchain](rust-toolchain.toml).
2. Run `cargo xtask dist build`.
3. Extract the archive in `target/dist/release/` and put `sr` on your path.

</details>

## Inspect your build

| Question | What to try |
| --- | --- |
| Why did this crate rebuild? | [`sr why rebuild <crate>`](docs/guides/first-steps.md#explain-an-edit) |
| How much space can I reclaim? | [`sr store stats`](docs/guides/concepts/store.md#size) shows reclaimable bytes. |
| Can agents build together? | [Share CPU, memory and compilations](docs/guides/concepts/admission.md) across commands. |
| Can I verify a reused test pass? | [`sr test --verify-reuse`](docs/guides/concepts/reuse.md#when-a-test-can-reuse-a-pass) reruns eligible tests and compares outcomes. |

If a test reads a file Git ignores, changing that file can trigger a fresh test without recompilation.

## Compare with Cargo in CI

With a committed `Cargo.lock`, add [`sr ci --locked`](docs/guides/ci.md#try-ci-on-a-cargo-workspace) as an optional job alongside Cargo.
Compare test names, outcomes and skips with the same commit, compiler, features and target.

[Preview migration](docs/guides/migrate.md#preview-the-changes) in a private copy. After import, you can [export back to Cargo](docs/guides/export.md).
For [Bun’s 145 Rust packages](benchmarks/bun/README.md), export reproduced `Cargo.lock` byte for byte.

### For coding agents

Run `sr --format json ci --locked`. Compare `case` records in the JSON Lines output with Cargo’s results.
Report warnings. Stop on a nonzero exit.

[Agent workflow](docs/guides/agent-workflows.md) · [Migration skill](docs/guides/migrate.md#use-the-migration-skill) · [llms.txt](docs/guides/llms.txt)

## Benchmarks

[Release plan](benches/README.md) · 10 projects × 19 comparisons × 4 platforms = **760 pairs**.
Each pair runs both tools once on the same host. A clean Cargo run supplies the expected outputs and test results.

<details>
<summary>Results pending · Workloads and measurements</summary>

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

[Cargo compatibility](benchmarks/compatibility/README.md) · [Report an issue](https://github.com/rebasedinc/subrosa/issues) · [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [License](LICENSE)
