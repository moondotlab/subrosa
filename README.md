![Subrosa](assets/subrosa-banner.png)

**Subrosa is a build system, package manager, and test runner for Rust. Its command is `sr`.**

Run `sr` in an existing Cargo project. Worktrees, editors, and coding agents share verified build outputs and test passes.
Their commands share one CPU and memory budget.

Subrosa took over 10% less time than Cargo in all 48 verified repeats without edits.
With empty output directories, Subrosa finished faster in 2 comparisons, tied in 48 and took longer in 10.
[Mac timings](#macos-arm64) · [Measurements and limits](benchmarks/studies/2026-12-17/README.md)

[Install](#install) · [Try it](#try-it-on-your-cargo-project) · [Benchmarks](#benchmarks) · [Guides](docs/guides/README.md) · [subrosa.sh](https://subrosa.sh)

[![Five Zed worktrees build, check, and test. Subrosa verifies 63 uv test passes and three ripgrep CI shards.](assets/subrosa-demo.gif)](assets/subrosa-demo.mp4)

[Watch the 53-second demo](assets/subrosa-demo.mp4) · [Run the same commands](docs/guides/replay-the-demo.md)

## Highlights

- **Try a Cargo project.** Subrosa reads your Cargo manifests and `Cargo.lock`. It puts its own outputs under `target/.subrosa/`.
- **Reuse across worktrees.** A second worktree reuses each output whose inputs match. The store uses clones or hard links when the file system supports them.
- **One budget for concurrent work.** Builds from terminals, editors, and agents reserve CPU and memory from one budget. When two commands need the same eligible action, one run can supply both.
- **The stock Rust compiler.** Subrosa runs the stock `rustc`. Before it reuses an output, it checks the compiler, backend, settings, and observed inputs.
- **Reused test passes.** `sr test` runs tests and doctests. An eligible passing test can reuse its result while its observed inputs match. [Limits](docs/guides/concepts/reuse.md)
- **CI coverage.** `sr ci --locked` checks and tests each workspace member. A native project can split its checks across jobs. `sr ci verify` finds each missing assignment.
- **Signed team builds.** A protected CI job signs eligible release libraries. Other machines verify the signature and the files before they reuse them.
- **A cooldown for new dependencies.** By default, Subrosa does not select a registry release that is younger than seven days. [Exceptions](docs/guides/supply-chain/policy.md#set-a-cooldown)
- **The same tools for each developer.** Declare Rust tools in `subrosa.toml`. With `subrosa.lock` committed, developers and CI run the same tool versions.
- **JSON output for coding agents.** `sr --format json test` writes each result as a JSON record. `sr why rebuild <crate>` explains why a crate compiled again.
- **A way back to Cargo.** `sr export` writes Cargo manifests again. In the Bun study, the exported `Cargo.lock` matched the original byte for byte.

## Install

On macOS or Linux:

```sh
curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://github.com/rebasedinc/subrosa/releases/latest/download/install.ps1 | iex
```

The installer verifies the release signature and puts `sr` in `~/.local/bin`. It needs neither Cargo nor a GitHub account.
Releases cover Apple Silicon Macs, Linux x64 and Arm64, and Windows x64. [Host prerequisites](docs/guides/install.md) · [Build from source](docs/guides/install.md#build-subrosa-from-source)

## Try it on your Cargo project

Open a Cargo workspace that you trust. A trial runs its build scripts and tests.

```sh
sr build    # compile and print a summary
sr build    # the summary counts the reused build units
sr test     # run tests and doctests
sr test     # reuse eligible passes
```

Then build a second worktree of the same commit. Subrosa reuses each output whose inputs match.

```sh
git worktree add ../second
cd ../second && sr build
```

Build scripts and tests can still write files outside `target/.subrosa/`. [First build and test](docs/guides/first-steps.md) · [Reuse and its limits](docs/guides/concepts/reuse.md) · [Command mapping](docs/guides/reference/cargo-commands.md)

### Add an optional CI job

With `Cargo.lock` committed, `sr ci --locked` checks and tests each workspace member. Keep your Cargo job required. Add Subrosa as an optional job.

```yaml
- uses: rebasedinc/subrosa-action@v0.1.0
  with:
    version: 0.2.0
    run: ci --locked
```

Put the step after `actions/checkout`. For a required job, `sr ci --locked --verify-reuse` runs each reused test pass again. [CI guide](docs/guides/ci.md#try-ci-on-a-cargo-workspace) · [Subrosa Action](https://github.com/marketplace/actions/subrosa-action)

### Move a workspace to Subrosa

1. Run `sr skill install` in the root of your Cargo repository.
2. Select `/subrosa-migrate` in Claude Code or `$subrosa-migrate` in Codex.
   If Claude Code does not list the skill, run `sr skill install --agent claude-code`.
3. Ask the agent to `migrate this entire repository from Cargo to Subrosa`.

The agent records the Cargo results first. It then verifies the native build and tests. Last, it checks the exported project with Cargo.
[Watch the agent migrate ast-grep](assets/ast-grep-migration.mp4) · [Migration guide](docs/guides/migrate.md)

Without an agent, run `sr import --check` to preview the import. Then run `sr import` in a clean worktree.
To return to Cargo, run `sr export` and review its warnings. [Export limits](docs/guides/export.md)

## Benchmarks

We compared Subrosa [`5c2eb32`](https://github.com/rebasedinc/subrosa/commit/5c2eb32818a056500e054433e73a16695352e792) with Cargo on macOS Arm64, Linux x64, Linux Arm64 and Windows x64.
Oxc used Cargo 1.100.1. Tokio and ripgrep used Cargo 1.102.0-nightly.
Each verified pair measures one run of each tool.

We divided Cargo’s elapsed time by Subrosa’s time on each platform.
Each cell shows the geometric mean of the four ratios. A ratio above 1× means Subrosa took less time on average.
A dash marks different dependency graphs. The count shows how many platforms supplied comparable timings.

Cold commands start with empty output directories. Warm commands repeat the preceding command without edits.
The totals count individual pairs. Differences within 10% of Cargo’s elapsed time count as ties.
We excluded 12 fresh locks because the tools selected different dependency graphs.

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

[Results by platform](benchmarks/studies/2026-12-17/report.json) · [Coverage and inputs](benchmarks/studies/2026-12-17/README.md) · [Reproduction](benches/README.md#select-stable-releases) · [Earlier worktree results](benchmarks/studies/2026-12-16/README.md)

### macOS Arm64

On an Apple M1 Pro with 16 GiB of memory, each tool could use eight jobs.
Subrosa finished faster in 25 comparisons, tied in 17 and took longer in 3.
Each cell shows **Cargo / Subrosa** elapsed time in milliseconds. We rounded the times to one decimal place.
The three fresh locks produced different dependency graphs.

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

## Compatibility

In a December study, a development build resolved 99.99% of the crates.io roots that Cargo resolved. The study used one release of each of 391,462 crates.
The graphs matched exactly for 80.08% of the roots that both tools resolved.
On Linux x64, a development build matched Cargo's build result for 854 of 867 judged crates from the top 1,000 (98.50%).
[Resolution study](benchmarks/resolution/README.md) · [Build study](benchmarks/compatibility/README.md) · [Support and limits](docs/guides/reference/support.md)

Subrosa is in beta. To report a problem, run `sr report` and open the link that it prints. After a failure, give its code, such as `sr report SR5076`.

[Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [Apache-2.0](LICENSE)

<sub>Rebased, Inc. develops Subrosa.</sub>
