# Compare Subrosa with Cargo

Run one comparison on one native host. Each pair runs Cargo once and Subrosa once.
The [project table](../xtask/src/bench.rs) pins the inputs. The [plan](../xtask/src/lab/plan.rs) selects each pair once.

## Select the work

1. Check the plan before you reserve machines. Review the disk, time, job and memory budgets for each host.

   ```sh
   cargo xtask lab run all all all --plan
   cargo xtask lab run zed,bevy cold,edits linux-x64,windows-x64 --plan
   cargo xtask lab run all resolve all --plan
   ```

2. Use a clean commit. Choose projects, comparisons and hosts in that order. Separate names with commas.

   ```sh
   cargo xtask lab run hd-lang deep macos-arm64
   cargo xtask lab run ripgrep build,leaf,deep linux-arm64
   ```

3. Use the reproduction command in the report for a single loss. Each selection gets its own default directory.

A full plan contains 760 pairs. Each of the four hosts runs 19 comparisons on ten projects.
The projects are Zed, Bevy, Tokio, ripgrep, rscrypto, hd-lang, Bun, uv, Oxc and Helix.
Use the lowercase names from the plan. Bun covers the Rust libraries only.
The plan lists the exact compiler, product, features, source paths, test selection, revision and lock digest for each project.

| Group | Comparisons | Starting state |
| --- | --- | --- |
| `cold` | `build`, `check`, `test`, `doc`, `release` | Private output directories and staged sources |
| `edits` | `leaf`, `deep`, `edit-check`, `edit-test` | A build, check or named test run before the edit |
| `trees` | `build`, `tree-2`, `tree-edit`, `tree-8` | A second checkout with private outputs, or eight concurrent cold builds |
| `resolve` | `lock`, `locked`, `update` | Disposable copies of the manifests and locks with local sources |
| `warm` | `warm-build`, `warm-check`, `warm-test`, `warm-doc` | The corresponding cold command with no change |

The `cold` and `trees` groups share `build`. The plan marks prerequisites with `"score": false` when you omit them.
For `deep` alone, the runner prepares the initial build and the leaf edit. Only the dependency edit contributes a pair.
Each concurrent checkout gets a distinct edit and one compiler job. The report records each exit and the last exit.

## Compare local development workflows

Choose one host and add `--local`. The following groups extend the same plan. They add no release pairs.

| Group | Timed work |
| --- | --- |
| `session` | Build, edit the leaf, edit a dependency, edit the leaf again, undo, redo, switch away and switch back. |
| `agents` | Build in checkout two, edit it, build a different edit in checkout three, then build eight cold checkouts concurrently. |
| `feedback` | Check a compiler error, check its correction, run Clippy, then run Clippy after an edit. |
| `workspace` | Run all workspace tests. Repeat with the same inputs. |
| `deps` | Resolve after adding a direct dependency on the locked version of `unicode-ident`. Resolve again after removal. |
| `native` | Build ripgrep with the bundled C library PCRE2. Rebuild after a leaf edit. Verify a search that requires PCRE2. |
| `team` | Build a release with a fresh private store and an existing signed directory store. Require a verified library hit. |

1. Inspect the comparisons, tool order, prerequisites and budgets.

   ```sh
   cargo xtask lab run ripgrep session,agents,warm-build macos-arm64 --local --against all --plan
   ```

2. Compare Cargo and Subrosa with Cargo plus sccache and Cargo plus Kache.

   ```sh
   cargo xtask lab run ripgrep session,agents,warm-build macos-arm64 --local --against sccache,kache
   ```

3. For a one-time comparison with MBX and Mitts, use `--against all` on the same command.
   Select all four tools together when you need the same Subrosa measurements.
   The driver records each executable digest and version. Each cold workflow gets its own cache, configuration and private services.
   The driver enables [incremental caching in sccache](https://github.com/mozilla/sccache/blob/main/docs/Rust.md) and executable caching in Kache.
   MBX uses a local cache. [Mitts](https://docs.rs/mitts/latest/mitts/) shares workspace crates between checkouts and fetches its own sources.

4. Select other workflows by name. Leave out compiler caches for dependency resolution.

   ```sh
   cargo xtask lab run ripgrep feedback,workspace,deps,native macos-arm64 --local
   cargo xtask lab run ripgrep fix-check macos-arm64 --local --plan
   ```

5. For `team`, set `SUBROSA_BENCH_TEAM` to `dir:/absolute/path`, one space and the public verifier.
   Use a [signed team store](../docs/guides/ci.md#share-a-protected-branchs-builds) with matching libraries.
   The lab only reads this directory. This measurement excludes cloud network latency.

Each elapsed time covers the command. The edits and Git switches finish before the command starts.
The session total sums the seven build commands after the first build. It excludes verification and preparation.
The error check records the first matching error line on standard error and the full command time.
The test inventory includes each package, harness, case and outcome.
The pinned ripgrep tests locate the executable with `CARGO_BIN_EXE_rg` on every tool. The test edit changes the input and expected filename.

Private sccache and Kache services run outside the measured client tree.
Their raw client readings omit the service. The comparisons omit CPU, memory and I/O for these tools.
Inspect `cache.json` for the service statistics after a command. Those totals can span several commands.
The disk scan includes the private cache and all checkouts that the workflow retains.

## Prepare a native host

1. Choose a quiet host with Python 3.11 or later, Git, the specified Rust toolchains and native libraries.
2. Use `linux-x64`, `linux-arm64`, `windows-x64` with MSVC, or `macos-arm64` on AC power.
3. Configure `~/dev-machines/dev-machine` and the [native lanes](../scripts/remote/lanes.sh) for remote runs.
4. Set `SUBROSA_BENCH_MAC` to a configured Mac target for a remote Mac.
   A single `macos-arm64` selection on that platform uses the local Mac.
   Add `--local` to include the current host in a multi-host run.
5. Check the maximum disk estimate against the machine volume. Use `SUBROSA_BENCH_MINUTES` to limit the host budget in minutes.
6. Run `cargo xtask lab run all all all` only after the selected hosts meet the plan.

Linux needs memory and I/O controller delegation. For local Linux runs, prefix the command with
`.github/run-with-memory --benchmark` and add `--local`.
The launcher reserves time for teardown. Check `~/dev-machines/dev-machine status subrosa` after cancellation.

The driver builds one release archive per host. To compare a local ancestor, set `SUBROSA_BENCH_CANDIDATE` to its full commit.
Set `SUBROSA_BENCH_ARCHIVE` to its archive with the adjacent `.revision` and `.sha256` files.
The driver checks both receipts and the version of the extracted executable.

`SUBROSA_BENCH_DIR` selects a local source cache. The default is `~/.cache/subrosa-bench`.
For hd-lang, put the Node.js version from its `.node-version` on `PATH`. The build script uses Node.js to prepare the host.
On Windows x64, Cargo and the clean reference use the same `rust-lld.exe` as Subrosa.
The project receipt records the Node.js version for hd-lang and the linker digest on Windows.
Bun requires `SUBROSA_BENCH_BUN` with the [pinned generated inputs](../benchmarks/bun/README.md), patched vendor sources and `inputs.json`.
The receipt contains `revision`, `codegen` and `digests` in generated-file order.
A missing input blocks the project. Each other project keeps its original scope.

## Read and resume a run

1. Use the default directory or set `SUBROSA_BENCH_BASELINES` to a private directory for one plan.
   The default is `~/.local/state/subrosa/qualification/lab-<driver commit>/<plan digest>`.
2. Share `<host>/report.html` for offline browsing and `metrics.csv` for analysis.
   Use `report.md` for ranked changes. Use `commands.csv` for failures and reproduction commands.
   Keep raw logs private. They can contain local paths and compiler messages.
3. Inspect `setup-ns.json` for fetch, import and policy costs. These costs stay outside the source-ready measurements.
4. Inspect `result.json` and the two `measurement.json` files for the commands, input receipts, rebuilds and raw counters.
5. Resume with the same selection, directory, executables, hardware and limits. A missing dependent can require untimed preparation.
6. Use a new directory after any input change. Keep incomplete records with the original run.

Time values use nanoseconds. Storage and memory use bytes. The clock spans the first launch through the last exit.
Each memory reading covers the simultaneous workload. The receipt names the counter and the sampling interval where applicable.
Linux uses cgroup I/O. Windows job transfers can include other I/O. macOS samples disk I/O and can miss short processes.
The disk sampler scans private homes, stores and outputs at one-second intervals. A short run can lack a peak sample.
An unavailable counter leaves a timing usable and coverage incomplete. A different valid resolution graph gets a separate result.

Changes use the selected baseline as the denominator. The release baseline is plain Cargo.
Differences up to 10% in either direction count as ties.
A slower edit can still miss parity. One pair gives no estimate of variation.
The report requires 760 verified pairs with complete counters for full coverage.

### Resource targets

For each verified pair, Subrosa aims to use at most 110% of the baseline for each resource.
The reports compare CPU time, peak memory, retained storage, sampled workspace peak, bytes read and bytes written separately.
The summary flags increases above 10%, increases from zero and missing readings, even when Subrosa finishes faster.
An increase from zero has only an absolute change. A missing reading leaves that target unavailable.
The existing time targets still apply. A resource miss does not block a release.

1. Compare the same host, project and command. Check the counter method and absolute change before investigating a percentage.
2. Separate the first repeat from later repeats. The first can save file timestamps that the filesystem can now distinguish.
3. Verify current inputs, policy and outputs on every repeat. Once the evidence stabilizes, expect no state replacement or artifact copy.
4. Keep the required evidence fixed and increase unrelated saved history. Check for extra reads, allocations and writes.
5. Use a separate trace to locate work in resolution, policy, planning, scheduling, execution, storage or publication.
6. Report costs that the trace cannot explain. Overlapping durations cannot establish CPU time.

## Prepare release evidence

1. Collect the release host directories for one candidate and one driver. The publisher rejects local studies.
2. Use the full candidate commit and the intended release version.

   ```sh
   cargo xtask lab report --release v0.3.0 --sha "$COMMIT" "$SUBROSA_BENCH_BASELINES"/*
   ```

3. Review `benchmarks/raw/v0.3/report.md` and `commands.csv`. Check `report.json` with the `subrosa-web` release importer.

## Separate controls and compatibility checks

These commands contribute no pairs to the release plan.

```sh
cargo xtask lab observer ripgrep
cargo xtask lab fresh-tests --against /path/to/previous/sr uv
cargo xtask lab deep hd-lang
cargo xtask lab study --count 10
cargo xtask oracle --corpus
cargo xtask oracle --worktree-paths --corpus --work DIR
cargo xtask oracle --plan-only --large
```

The four-edit hd-lang control accepts `--from hd_diag`. The registry study compares builds across worktrees.
The compatibility oracle uses its own project selection. For projects without an upstream lock, `locks/` supplies the pinned lock.
The path oracle checks shared outputs for paths from another worktree. The large plan oracle compares compilation plans without compiling.
