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

3. Use the reproduction command in the report for a single loss. Select a new output directory for a different plan.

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
Bun requires `SUBROSA_BENCH_BUN` with the [pinned generated inputs](../benchmarks/bun/README.md), patched vendor sources and `inputs.json`.
The receipt contains `revision`, `codegen` and `digests` in generated-file order.
A missing input blocks the project. Each other project keeps its original scope.

## Read and resume a run

1. Set `SUBROSA_BENCH_BASELINES` to a private directory before the first run.
   The default is `~/.local/state/subrosa/qualification/lab-<driver commit>`.
2. Open `<host>/report.md` for coverage and ranked changes. Use `commands.csv` for failures and reproduction commands.
3. Inspect `setup-ns.json` for fetch, import and policy costs. These costs stay outside the source-ready measurements.
4. Inspect `result.json` and the two `measurement.json` files for the commands, input receipts, rebuilds and raw counters.
5. Resume with the same selection, directory, executables, hardware and limits. A missing dependent can require untimed preparation.
6. Use a new directory after any input change. Keep incomplete records with the original run.

Time values use nanoseconds. Storage and memory use bytes. The clock spans the first launch through the last exit.
Each memory reading covers the simultaneous workload. The receipt names the counter and the sampling interval where applicable.
Linux uses cgroup I/O. Windows job transfers can include other I/O. macOS samples disk I/O and can miss short processes.
The disk sampler scans private homes, stores and outputs at one-second intervals. A short run can lack a peak sample.
An unavailable counter leaves a timing usable and coverage incomplete. A different valid resolution graph gets a separate result.

Changes use Cargo as the denominator. Differences up to 10% in either direction count as ties.
A slower edit can still miss parity. One pair gives no estimate of variation.
The report requires 760 verified pairs with complete counters for full coverage.

## Prepare release evidence

1. Collect the host directories for one candidate and one driver.
2. Use the full candidate commit and the intended release version.

   ```sh
   python3 .github/benchmark-report.py --release v0.3.0 --sha "$COMMIT" "$SUBROSA_BENCH_BASELINES"/*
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
