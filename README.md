![Subrosa](assets/subrosa-banner.png)

# Build Rust. Share the work.

Subrosa is a build system, package manager, and test runner for Rust. It uses stock `rustc`.

You and your coding agents can build in separate worktrees on one machine.
When inputs match, Subrosa can reuse previous results or [share a compilation in progress](docs/guides/concepts/admission.md#how-it-works).

[Install Subrosa](docs/guides/install.md) · [Guides](docs/guides/README.md) · [For agents](#for-coding-agents) · [Benchmarks](#benchmarks)

## Try it on your Cargo workspace

**No migration required.** Subrosa reads your Cargo files and writes trial outputs under `target/.subrosa/`.
Build scripts and tests can write other files.

1. Open the root of a Cargo workspace you trust.
2. Build twice without edits.

   ```sh
   sr build
   sr build
   ```

3. Look for `reused` in the second summary. Use [`sr why rebuild <crate>`](docs/guides/first-steps.md#explain-an-edit) to see what changed.

Run `sr test` twice to see which tests can reuse a pass.
Even a change to a file Git ignores can trigger a fresh test without recompilation.
[Verify reused passes](docs/guides/concepts/reuse.md#when-a-test-can-reuse-a-pass) with `sr test --verify-reuse`.

[![Watch five Zed worktrees share work, verify uv test passes, and check ripgrep CI coverage.](assets/subrosa-demo.gif)](assets/subrosa-demo.mp4)

[Replay the demo](docs/guides/replay-the-demo.md) · [Try a second worktree](docs/guides/parallel-work.md#a-second-worktree)

**CI** · With a committed `Cargo.lock`, run [`sr ci --locked`](docs/guides/ci.md#try-ci-on-a-cargo-workspace) to check and test every workspace member.

**Migration** · [Preview the import](docs/guides/migrate.md#preview-the-changes) in a private copy. You can [export back to Cargo](docs/guides/export.md).
For [Bun’s 145 Rust packages](benchmarks/bun/README.md), export reproduced `Cargo.lock` byte for byte.

<details>
<summary>Build Subrosa from source</summary>

1. Open a clean Subrosa checkout with its [pinned toolchain](rust-toolchain.toml).
2. Run `cargo xtask dist build`.
3. Extract the archive in `target/dist/release/` and put `sr` on your path.

</details>

## For coding agents

Run `sr --format json test`. Read one JSON object per line. Check each `case` outcome and stop on a nonzero exit.

[Agent workflow](docs/guides/agent-workflows.md) · [Migration skill](docs/guides/migrate.md#use-the-migration-skill) · [llms.txt](docs/guides/llms.txt)

## Benchmarks

The [release plan](benches/README.md) covers **760 pairs** across 10 projects, 19 comparisons and 4 platforms.
Cargo and Subrosa each run once per pair on the same host. The suite checks build outputs and test results against a clean Cargo run.

| Workload | What we measure | Verified pairs | Elapsed time | CPU time | Peak memory |
| --- | --- | ---: | ---: | ---: | ---: |
| Cold | Build, check, test, docs, release build | —/200 | — | — | — |
| Edits | Rebuild after local and dependency edits, check, test | —/160 | — | — | — |
| Worktrees | Second checkout, its first edit, eight concurrent builds with distinct edits | —/120 | — | — | — |
| Resolution | Create a lockfile, resolve with it, update one dependency | —/120 | — | — | — |
| Warm | Repeat build, check, test and docs without edits | —/160 | — | — | — |

**Results pending.** Each row will show the geometric mean of Subrosa/Cargo ratios across projects and platforms.
Cargo is 1×. Lower is better. We will name the project, platform and command for the largest gains and slowdowns.

[Earlier results](benchmarks/README.md) · [Cargo compatibility](benchmarks/compatibility/README.md) · [Report an issue](https://github.com/rebasedinc/subrosa/issues)

---

[Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [License](LICENSE)
