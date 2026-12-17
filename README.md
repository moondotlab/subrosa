![Subrosa](assets/subrosa-banner.png)

**Subrosa is a build system, package manager, and test runner for Rust. Its command is `sr`.**

Run `sr` in an existing Cargo project. Worktrees, editors, and coding agents share verified build outputs and test passes.
Their commands share one CPU and memory budget.

On three hosts, five concurrent ripgrep builds used 63% to 64% less disk space with Subrosa than with Cargo.
Elapsed time fell by 72% to 75%. CPU time fell by 80% to 82%. [v0.2 measurements](benchmarks/raw/v0.2/README.md)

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

We compared Subrosa [`1599e04`](https://github.com/rebasedinc/subrosa/commit/1599e04704efbe613f89452ab94663b4d42a67a9) with Cargo on macOS Arm64, Linux x64, Linux Arm64 and Windows x64.
Each verified comparison measures each tool once. Oxc and hd-lang used Cargo 1.100.1. Tokio and ripgrep used Cargo 1.102.0-nightly.

For each platform, we divided Cargo's elapsed time by Subrosa's elapsed time. Each ratio shows the geometric mean across all four platforms.
A value above 1× means Subrosa took less time on average. For incomplete rows, the count after the dash shows how many platforms passed verification.
Windows reached its time limit before the first hd-lang measurement. The Mac hd-lang documentation check failed. Fresh locks produced different graphs.

The totals count individual comparisons. Differences within 10% of Cargo's time count as ties.

| Group | Workflow | Tokio | ripgrep | Oxc | hd-lang |
| --- | --- | ---: | ---: | ---: | ---: |
| Cold | Build | 0.87× | 1.03× | 0.98× | — (3/4) |
| | Check | 0.92× | 0.99× | 0.79× | — (3/4) |
| | Test | 0.91× | 0.93× | 0.98× | — (2/4) |
| | Documentation | 0.74× | 1.02× | 0.75× | — (0/4) |
| | Release build | 0.91× | 1.00× | 0.94× | — (1/4) |
| Edits | Application edit | 0.83× | 1.31× | 1.19× | — (3/4) |
| | Dependency edit | 0.80× | 1.21× | 1.44× | — (3/4) |
| | Check after an edit | 0.84× | 1.25× | 0.78× | — (3/4) |
| | Test after an edit | 0.94× | 1.22× | 0.99× | — (2/4) |
| Worktrees | Second worktree | 15.67× | 24.33× | 18.92× | — (3/4) |
| | First edit in the second worktree | 0.65× | 1.20× | 0.75× | — (3/4) |
| | Eight concurrent worktrees | 1.18× | 1.42× | 1.97× | — (0/4) |
| Lock | Create a lock | — (0/4) | — (0/4) | — (0/4) | — (0/4) |
| | Check the existing lock | 2.74× | 3.29× | 4.76× | — (0/4) |
| | Update one package | 1.11× | 0.75× | 0.72× | — (0/4) |
| Warm | Build | 0.84× | 3.79× | 1.43× | — (3/4) |
| | Check | 0.71× | 4.83× | 1.07× | — (3/4) |
| | Test | 0.86× | 2.10× | 0.70× | — (2/4) |
| | Documentation | 0.76× | 4.78× | 0.89× | — (0/4) |
| **All** | **Verified pairs** | 72/76 | 72/76 | 72/76 | 34/76 |
| | **Faster / tie / slower** | 20 / 19 / 33 | 42 / 25 / 5 | 28 / 18 / 26 | 7 / 11 / 16 |

[Results for each platform](benchmarks/studies/2026-12-16/report.json) · [Coverage and inputs](benchmarks/studies/2026-12-16/README.md) · [Methods and reproduction](benches/README.md) · [Earlier v0.2 results](benchmarks/raw/v0.2/README.md)

## Compatibility

In a December study, a development build resolved 99.99% of the crates.io roots that Cargo resolved. The study used one release of each of 391,462 crates.
The graphs matched exactly for 80.08% of the roots that both tools resolved.
On Linux x64, a development build matched Cargo's build result for 854 of 867 judged crates from the top 1,000 (98.50%).
[Resolution study](benchmarks/resolution/README.md) · [Build study](benchmarks/compatibility/README.md) · [Support and limits](docs/guides/reference/support.md)

Subrosa is in beta. To report a problem, run `sr report` and open the link that it prints. After a failure, give its code, such as `sr report SR5076`.

[Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [Apache-2.0](LICENSE)

<sub>Rebased, Inc. develops Subrosa.</sub>
