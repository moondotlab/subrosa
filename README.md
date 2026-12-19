![Subrosa](assets/subrosa-banner.png)

**Subrosa (`sr`) builds Rust projects, manages dependencies, and runs tests.**
Run `sr test` in a Cargo project. Subrosa can reuse a passing test result even after `sr clean`.
A second Git worktree on the same machine can reuse crates you compiled in the first.

Subrosa is in beta. Cargo and Subrosa can [select different versions](#compatibility) when they create a lockfile.

[Install](#install) · [Try it](#reuse-a-test-result-after-sr-clean) · [Benchmarks](#benchmarks) · [53-second demo](assets/subrosa-demo.mp4) · [subrosa.sh](https://subrosa.sh)

## Install

The installer verifies the signed checksum of the [release archive](https://github.com/rebasedinc/subrosa/releases/latest).
It needs neither Cargo nor a GitHub account.

**macOS on Apple Silicon and Linux on x64 or Arm64** need `curl`, `tar`, and OpenSSH with `ssh-keygen`.

```sh
curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh
```

**Windows x64** needs PowerShell, Windows `tar.exe`, and OpenSSH from Windows or Git for Windows.

```powershell
irm https://github.com/rebasedinc/subrosa/releases/latest/download/install.ps1 | iex
```

The installer puts `sr` in `~/.local/bin` (`%USERPROFILE%\.local\bin` on Windows).
Follow any printed instructions for `PATH`. Run `sr --version` to check the installation.

## Reuse a test result after `sr clean`

Start outside any workspace with Rust and Cargo on your `PATH`.
Builds need Xcode Command Line Tools on macOS, a C linker on Linux, or Visual Studio Build Tools on Windows.

1. Create a library with one test. Run the test before and after you clean the project.

   ```sh
   cargo new --lib --vcs none reuse_demo
   cd reuse_demo
   sr test
   sr clean
   sr test
   ```

   Subrosa 0.3.0 printed these summaries on an Apple Silicon Mac. Times and counts can vary.

   ```text
   test         passed    966ms  2 units compiled · 1 test passed
   test         passed     39ms  2 units reused · 1 test passed (1 reused from this machine)
   ```

   In this Cargo project, `sr clean` removes the local outputs under `target/.subrosa/`. The shared store keeps the results.
   The second run reused two build outputs. The count in parentheses shows that it also reused the test result.

2. Rerun the test and compare the result with the recorded pass.

   ```sh
   sr test --verify-reuse
   ```

   ```text
   Verified 1 reused pass · 0 differed
   ```

Subrosa checks the inputs of each eligible test separately from its binary.
For example, a change to a data file that the test reads can trigger a new run without recompilation.

## Try it on your Cargo project

Choose a workspace you trust. Build scripts and tests can write files outside the output directory.
With `Cargo.toml` and no `subrosa.toml`, Subrosa reads the Cargo files without rewriting them.
The first run can download missing crates or a Rust toolchain.

1. Run `sr build --locked` and `sr test --locked` at the workspace root.
   `sr test` runs tests and doctests. The `--locked` option requires a current `Cargo.lock`. Omit it for a project without a lockfile.
2. If your repository tracks `Cargo.lock`, compare the build summary with a second worktree at the same commit.

   ```sh
   git worktree add --detach ../second HEAD
   cd ../second
   sr build --locked
   ```

Subrosa uses the standard `rustc`. It checks the compiler, backend, settings, and observed inputs before reuse.
A build script that reads the worktree path can run again.
The store uses file clones or hard links when the file system supports them.

Your editor, terminal, and coding agents share one CPU and memory budget.
When two `sr` commands need the same compilation, one can supply the result to both.

| Task | Command |
| --- | --- |
| Check licenses and advisories without running project code | `sr audit` |
| Check only registry advisories for a Cargo lockfile | `sr audit --file Cargo.lock` |
| Find out why a crate compiled again | `sr why rebuild <crate>` |
| Read test results and reuse decisions as JSON records | `sr --format json test` |

[![Five Zed worktrees build, check, and test. Subrosa verifies 63 test passes in uv and three CI shards in ripgrep.](assets/subrosa-demo.gif)](assets/subrosa-demo.mp4)

[Watch the Subrosa 0.1.0 demo](assets/subrosa-demo.mp4) · [Read the terminal output](assets/subrosa-demo.txt)

### Add an optional CI job

Keep your Cargo job required while you compare results.
With `Cargo.lock` in Git, add this [Subrosa Action](https://github.com/marketplace/actions/subrosa-action) step after `actions/checkout` in a separate job.

```yaml
- uses: rebasedinc/subrosa-action@v0.3.0
  with:
    run: ci --locked
```

`sr ci --locked` checks and tests every Cargo workspace member.
Set `run` to `ci --locked --verify-reuse` to rerun each test whose pass Subrosa would reuse.

### Move a workspace to Subrosa

1. Record your Cargo build and test results.
2. Run `sr import --check` in a clean worktree. Subrosa builds a private copy and reports settings that need review.
3. Review the report. Run `sr import` to write `subrosa.toml` and `subrosa.lock`. This step can rewrite Cargo files.
4. Run the same builds and tests with Subrosa. Compare the results before you commit the changes.

After import, edit `subrosa.toml`. Run `sr export` to regenerate the Cargo files. Review any warnings before you return to Cargo.
In the [Bun migration](benchmarks/bun/README.md), the exported `Cargo.lock` matched the original byte for byte.

To let an agent handle these steps, install the [migration skill](skills/subrosa-migrate/SKILL.md) before import.

| Agent | Run in the repository root | Select in the agent |
| --- | --- | --- |
| Codex | `sr skill install` | `$subrosa-migrate` |
| Claude Code | `sr skill install --agent claude-code` | `/subrosa-migrate` |

The installer registers the skill in `AGENTS.md` or `CLAUDE.md`.
Ask the agent to migrate the entire repository and check the export with Cargo.
[Watch the ast-grep migration](assets/ast-grep-migration.mp4)

### Share work with your team

- Declare Rust tools in `subrosa.toml`. Commit `subrosa.lock` to give developers and CI the same tool versions.
- Split checks across CI jobs. Use `sr ci verify` to find work that the jobs missed.
- Sign eligible release libraries in a protected CI job. Other machines verify the signature and the files before reuse.

## Compatibility

If Cargo must choose your dependency versions, commit the `Cargo.lock` it creates and use `--locked`.
By default, Subrosa waits seven days before it selects a new registry release.
The age rule exempts exact version requirements and versions already in the lockfile.

Two studies compared a development build of Subrosa with Cargo.

- The [resolution study](benchmarks/resolution/README.md) covered one release of each of 391,462 crates.
  Subrosa resolved 99.99% of the crates that Cargo resolved.
  Where both tools succeeded, the versions, features, and dependency bindings matched exactly in 80.08% of cases.
- The [Linux x64 build study](benchmarks/compatibility/README.md) compared the 1,000 most downloaded crates.
  After excluding Cargo failures and missing prerequisites, Subrosa matched Cargo on 854 of 867 crates (98.50%).

## Benchmarks

Subrosa took over 10% less time than Cargo in all 48 comparisons that repeated a command without edits.
With empty output directories, Subrosa finished faster twice, tied 48 times, and took longer 10 times.
After edits, it finished faster 24 times, tied 16 times, and took longer 8 times.

We compared [Subrosa `5c2eb32`](https://github.com/rebasedinc/subrosa/commit/5c2eb32818a056500e054433e73a16695352e792) with Cargo on December 17, 2026.
Oxc used Cargo 1.100.1. Tokio and ripgrep used Cargo 1.102.0-nightly.
We ran each tool once per comparison. Differences within 10% of Cargo's elapsed time count as ties.
We excluded 12 new lockfiles because the tools selected different dependencies.

We divided Cargo's time by Subrosa's time on macOS Arm64, Linux x64, Linux Arm64, and Windows x64.
Each cell shows the geometric mean of the four ratios. **Above 1× means Subrosa took less time.**
A dash marks different dependency graphs. Cold runs start with empty output directories. Warm runs repeat a command without edits.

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

[Mac timings](#macos-arm64) · [Results by platform](benchmarks/raw/v0.3/report.json) · [Coverage and inputs](benchmarks/studies/2026-12-17/README.md) · [Reproduction](benches/README.md#select-stable-releases) · [Earlier worktree results](benchmarks/studies/2026-12-16/README.md)

### macOS Arm64

On an Apple M1 Pro with 16 GiB of memory, each tool could use eight jobs.
Subrosa finished faster in 25 comparisons, tied in 17, and took longer in 3.

<details>
<summary>Show Cargo and Subrosa times in milliseconds</summary>

Each cell shows **Cargo / Subrosa** elapsed time in milliseconds. We rounded the times to one decimal place.
The three new lockfiles produced different dependency graphs.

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

</details>

## Help and contributions

Run `sr help <command>` for options or `sr explain <code>` for a diagnostic.
To report a problem, run `sr report` and open the link it prints.
Include the code if you have one, as in `sr report SR5076`.

[Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [Apache-2.0](LICENSE)

<sub>Rebased, Inc. develops Subrosa.</sub>
