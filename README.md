![Subrosa](assets/subrosa-banner.png)

**Subrosa (`sr`) is a Rust build tool that shares work across terminals, Git worktrees, and projects.**
Run `sr test` in a Cargo checkout. A second worktree can reuse the compiled binary and a passing test result.
If you edit a data file that the test reads, Subrosa can rerun the test without calling `rustc`.

Subrosa's [dependency resolver](#compatibility) applies your project policy before it selects versions.
When several crates depend on the same package, Subrosa looks for one version that satisfies their requirements.

[Install](#install) · [Try it](#try-it-in-a-cargo-workspace) · [For agents](#work-with-coding-agents) · [Migrate](#move-a-workspace-to-subrosa) · [Toolchains](#manage-rust-and-project-tools) · [CI](#run-the-same-checks-in-ci) · [Benchmarks](#benchmarks) · [53-second demo](assets/subrosa-demo.mp4) · [subrosa.sh](https://subrosa.sh)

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
Follow any printed instructions for `PATH`. Check the installation with `sr --version`.
Subrosa is in beta. These examples use [Subrosa 0.3.0](https://github.com/rebasedinc/subrosa/releases/tag/subrosa-v0.3.0).

Subrosa can use Rust from rustup or download the compiler the project needs. The first run can require network access.
Builds need Xcode Command Line Tools on macOS, a C linker on Linux, or Visual Studio Build Tools on Windows.

## Try it in a Cargo workspace

Run these commands at the root of a trusted Cargo workspace. Use `--locked` with a current `Cargo.lock`. Omit it if the project has no lockfile.

```sh
sr build --locked
sr test --locked
sr test --locked
```

Compare the two test summaries. `sr test` runs tests and doctests. It checks the inputs of each eligible test separately from its binary.
Without `subrosa.toml`, Subrosa reads the Cargo files without rewriting them. Build scripts and tests can still write files.

### Reuse a test result after `sr clean`

Start outside any workspace with Cargo on your `PATH`. The last command reruns eligible tests to verify the recorded passes.

```sh
cargo new --lib --vcs none reuse_demo
cd reuse_demo
sr test
sr clean
sr test
sr test --verify-reuse
```

Subrosa 0.3.0 printed these lines on an Apple Silicon Mac. Times and counts can vary.

```text
test         passed    1.36s  2 units compiled · 1 test passed
test         passed     76ms  2 units reused · 1 test passed (1 reused from this machine)
Verified 1 reused pass · 0 differed
```

In a Cargo trial, `sr clean` removes local outputs under `target/.subrosa/`. The shared store keeps the results.
**2 units reused** means Subrosa skipped two compilations. **1 reused from this machine** means it also skipped the test.
Subrosa can miss [inputs that bypass its tracer](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/reference/support.md#limits).
To run every selected test again, set `reuse = false` under `[test]` in the root `subrosa.toml`.

To start a new project, run `sr new hello`. Enter `hello` and run `sr run`.
The program prints `Hello, world!`. Commit `subrosa.toml` and `subrosa.lock` with the source.

## Share work across terminals and worktrees

Run `sr check`, `sr test`, and `sr build` in separate terminals. The commands share a CPU and memory budget.
One compilation can serve several commands. While one action waits for the result, independent actions can run.

Use `sr why reuse` to see which inputs changed in the last test run.
On Linux a process can read the entire environment directly. A new SSH session can therefore invalidate a pass.
If your tests and their child processes can run without the session variables, remove them before launch.

```sh
sr test --unset-env SSH_CLIENT --unset-env SSH_CONNECTION --unset-env XDG_SESSION_ID
```

The same options work with `sr ci` and `sr test --verify-reuse`.
To keep the policy after import, add `unset-env = ["SSH_CLIENT", "SSH_CONNECTION", "XDG_SESSION_ID"]` under `[test]` in the root `subrosa.toml`.
The options add to this list. The build keeps its inputs. The project and runner can still set their own values.
Cargo does not apply this policy after `sr export`.

Even unrelated workspaces can share a dependency if the compiler, backend, target, profile, features, and observed inputs match.
A build script that reads the checkout path can run again. A check can stop after producing metadata. A build still needs compiled code to link.

<details>
<summary>Try a second Git worktree</summary>

1. Start with a clean checkout and a committed `Cargo.lock`.
2. Build the same commit in two worktrees.

   ```sh
   sr build --locked
   git worktree add --detach ../second HEAD
   cd ../second
   sr build --locked
   ```

3. Check the second summary for reused units. Run `sr why rebuild <crate>` for a crate that compiled again.

Each worktree has its own outputs. The store uses file clones or hard links when the file system supports them.
In one [Tokio comparison](benchmarks/studies/2026-12-16/timings.csv) on macOS Arm64, the second checkout took 5.194 seconds with Cargo and 0.220 with Subrosa.
The first edit took 0.353 seconds with Cargo and 0.550 with Subrosa. Each tool ran once.

</details>

| What do you need? | Command |
| --- | --- |
| Check a package before linking | `sr check -p <package>` |
| Build the executable you will run | `sr build -p <package>` |
| Run failures and tests with no recorded outcome | `sr test --failed` |
| Generate documentation with rustdoc | `sr doc` |
| Run each benchmark alone under the Subrosa scheduler | `sr bench` |
| Explain a rebuild | `sr why rebuild <crate>` |
| See which actions ran or waited | `sr query timings` |
| Inspect shared and reclaimable disk space | `sr store stats` |

To [check on save](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/editors.md), set rust-analyzer's `check.overrideCommand` to `["sr", "editor", "check", "{saved_file}"]`.
Subrosa checks the package that owns the file. Installing `sr` leaves your editor settings unchanged.

## Work with coding agents

For concurrent edits, give each agent a separate worktree at the same commit.
Three agents can try different fixes for the same failing test. Use the same compiler, lockfile, and store to share unchanged dependencies.

In [`reuse_demo`](#reuse-a-test-result-after-sr-clean), these commands select the same test. The second prints JSON for an agent.

```sh
sr test -p reuse_demo test:tests::it_works
sr --format json test -p reuse_demo test:tests::it_works
```

1. Read one JSON object per line. In `build`, compare `compiled` and `reused`.
2. Find the `case` for `tests::it_works`. Check that `outcome` is `passed`. A non-null `reused` field identifies a recorded pass.
3. Read `tests` for failed, ignored, filtered, and unstarted cases. Check the process exit status even if a case passed.

For an environment change, match `case.reuse.environment_group` to an `id` in `tests.environment_changes`.
Each group lists the added, removed, and changed names. `sr --format json why reuse test:NAME` includes the group under `environment`.
Subrosa omits these fields without evidence. The local store keeps names and fingerprints. A reader can check guesses about values.

After [import](#move-a-workspace-to-subrosa), give agents these instructions for everyday changes.

> Run `sr query evidence` to find existing compiler facts and missing checks. This command compiles nothing.
> Run `sr check --since main...` for changes since the merge base with `main`. Run the affected tests.
> Report the command, exit status, named failures, and reuse counts. Run `sr ci --locked` on the combined change.

[Agent instructions for your project](skills/subrosa-migrate/assets/agents-section.md) · [JSON records and candidate edits](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/agent-workflows.md)

[![Five Zed worktrees build, check, and test. Subrosa verifies 63 test passes in uv and three CI shards in ripgrep.](assets/subrosa-demo.gif)](assets/subrosa-demo.mp4)

[Watch the Subrosa 0.1.0 demo](assets/subrosa-demo.mp4) · [Read the terminal output](assets/subrosa-demo.txt)

## Move a workspace to Subrosa

Import when you want `subrosa.toml` to control the project.
`sr import` translates manifests. The [migration skill](skills/subrosa-migrate/SKILL.md) also guides an agent through the comparison with Cargo.

### With an agent

Install the skill at the repository root. The installer registers it in `AGENTS.md` or `CLAUDE.md`.

| Agent | Install | Invoke |
| --- | --- | --- |
| Codex | `sr skill install` | `$subrosa-migrate` |
| Claude Code | `sr skill install --agent claude-code` | `/subrosa-migrate` |

> Migrate every Cargo workspace in this repository. Record the Cargo builds, shipped artifacts, and named test outcomes first.
> Run a locked trial. Report unsupported settings before changing manifests.
> After import, repeat the same checks and verify the Cargo export. Keep any workflow that still needs Cargo.

### By hand

1. Record each Cargo build, target, feature selection, and named test outcome. Include doctests and skipped tests.
2. Run `sr import --check` in a clean worktree. Subrosa builds a private copy and reports settings that need review.
3. Resolve the differences. Run `sr import` to write `subrosa.toml` and `subrosa.lock`. This step can rewrite Cargo files.
4. Run `sr build --workspace --locked` and `sr test --workspace --locked`. Match the original targets and features. Compare artifacts and individual tests.
5. Run `sr export --check` and repeat the original Cargo workflow. Review the changes before committing.

For later changes, edit `subrosa.toml` and run `sr export` to regenerate the Cargo files.
In the [Bun migration](benchmarks/bun/README.md), the exported `Cargo.lock` matched the original byte for byte.

[Watch the ast-grep migration](assets/ast-grep-migration.mp4)

## Manage Rust and project tools

Run `sr toolchain list --offline` inside the project to see which compiler it selects.
Subrosa manages its downloads in the shared store. It leaves rustup installations and the shell default unchanged.

| Task | Command |
| --- | --- |
| Install the project's compiler and components | `sr toolchain install` |
| Add a target's standard library | `sr toolchain install --target wasm32-unknown-unknown` |
| Check the compiler the project uses | `sr toolchain run rustc -- --version` |
| Preview a stable or beta update without changing package versions | `sr toolchain update --plan` |
| Preview a specific release | `sr toolchain pin 1.100.1 --plan` |
| See how much space unused managed installations occupy | `sr toolchain remove --unused --plan` |

Even a preview can require Rust distribution metadata. Omit `--plan` to apply the change.
Review compiler changes in `subrosa.toml` and `subrosa.lock` together. Run `sr fetch` before you work offline.

<details>
<summary>Pin a Rust tool to the version of a library</summary>

To [match a tool to its library](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/manifest.md#project-tools), add this table to the root `subrosa.toml`. The lock must contain exactly one version of `wasm-bindgen`.

```toml
[tools]
wasm-bindgen-cli = { version-from = "wasm-bindgen" }
```

Run `sr lock` and commit `subrosa.lock`. Developers and CI can now run the same tool.

```sh
sr tool run wasm-bindgen-cli --locked --bin wasm-bindgen -- --version
```

</details>

## Check dependencies before they build

Run `sr audit` to check licenses, sources, and advisories without executing project code.
Use `sr audit --file Cargo.lock` for registry advisories alone. It skips workspace policy and yanked versions.

To enforce the checks, add `supply-chain` to the existing `required` list in the root `subrosa.toml`.
This example keeps the default checks. The full lock includes optional dependencies and packages for other targets.

```toml
[policy]
required = ["check", "test", "supply-chain"]

[policy.supply-chain]
scope = "full-lock"
```

Subrosa checks the policy before `sr build`, `sr check`, or `sr test` can run or reuse work.
Review [license and source rules](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/supply-chain/policy.md) and [refresh the advisory data](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/supply-chain/advisories.md).
Use `max-snapshot-age` in `[policy.supply-chain]` to limit the age of refreshed data.

<details>
<summary>Find duplicate dependencies, unused features, and unreachable public items</summary>

| Question | How to check |
| --- | --- |
| Why does the lock contain a package? | `sr why package <package>` shows the dependency path and version choice. |
| What enabled a feature? | `sr why feature <package>/<feature>` traces each request. |
| Which dependencies or private features have no use? | Run `sr check --all-contexts`. Inspect gaps in coverage with `sr query invariants`. |
| Which public items can no other crate reach? | Set `unreachable_pub = "warn"` under `[lints]` and run `sr check --all-contexts`. |

By default, `duplicates = "deny-public"` rejects duplicate versions or sources behind public dependencies and warns about private duplicates.
Use `duplicates = "deny"` under `[policy]` to reject both.

</details>

## Run the same checks in CI

Run `sr ci --locked` locally. In a Cargo trial, it checks and tests every workspace member.
In a native project, it runs the required checks and verifies tracked Cargo exports.

Keep the Cargo job required while you compare results.
Add this [Subrosa Action](https://github.com/marketplace/actions/subrosa-action) step after `actions/checkout` in a separate job.

```yaml
- uses: rebasedinc/subrosa-action@v0.3.0
  with:
    run: ci --locked
```

By default, the action restores a copy of the store from the GitHub Actions cache.
Pushes to the default branch save the store. Set `run` to `ci --locked --verify-reuse` to check recorded passes against fresh runs.

For reuse across machines, teams can [sign eligible release libraries](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/ci.md#share-a-protected-branchs-builds) in a protected job.
Other machines verify the signature and files before reuse.

<details>
<summary>Split a large check across jobs and verify the results</summary>

A shard is one job's share of a native CI plan. Subrosa keeps each test binary together.

1. Commit the native project and lockfile. Write the plan outside the checkout.
2. Read `shards` from the plan. Start only that many jobs, each with the same commit, compiler, and plan.
3. Collect each job's record. Require passing jobs and run `sr ci verify` to detect missing assignments.

This local example requests up to two shards. If the plan needs only one, partition `2/2` reports `no work`.

```sh
d=$(mktemp -d)
sr --format json ci --plan --shards 2 > "$d/plan"
sr ci --partition 1/2 --plan-file "$d/plan" --record "$d/1"
sr ci --partition 2/2 --plan-file "$d/plan" --record "$d/2"
sr ci verify "$d/plan" "$d/1" "$d/2"
```

In the [ripgrep demo](assets/subrosa-demo.txt#L91-L127), two records covered 25 of 37 assignments. The third completed the plan.
Compare elapsed time and [billed minutes](https://docs.github.com/en/billing/reference/actions-runner-pricing) separately.
GitHub rounds each job up to a whole minute. More shards can finish sooner and cost more.

</details>

## Compatibility

To keep Cargo's dependency selections during a trial, commit `Cargo.lock` and use `--locked`.
For a new lockfile, Subrosa applies your rules for duplicate versions and the minimum age of registry releases.
By default, Subrosa waits seven days before it selects a new registry release.
The age rule exempts exact project requirements and versions already in the lockfile.

Two studies compared a development build of Subrosa with Cargo.

- The [resolution study](benchmarks/resolution/README.md) covered one release of each of 391,462 crates.
  Subrosa resolved 99.99% of the crates that Cargo resolved.
  Where both tools succeeded, the versions, features, and dependency bindings matched exactly in 80.08% of cases.
  The graphs differed in 77,177 cases. In 68,443 of those, Subrosa kept the same package names and selected fewer versions.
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

In an [earlier study](benchmarks/studies/2026-12-16/README.md), we built Tokio in eight checkouts at once on an Apple M1 Pro.
Each checkout started with empty outputs and used one job. We measured elapsed time until the last build finished.

| [Eight concurrent builds](benchmarks/studies/2026-12-16/metrics.csv) | Cargo | Subrosa |
| --- | ---: | ---: |
| Elapsed time | 19.995 s | 13.449 s |
| CPU time | 123.194 s | 15.573 s |
| Peak memory | 3,216 MiB | 573 MiB |
| Retained disk space | 1,189 MiB | 346 MiB |

<details>
<summary>Compare December 17 results by project and workflow</summary>

For each workflow, we divided Cargo's time by Subrosa's time on macOS Arm64, Linux x64, Linux Arm64, and Windows x64.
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

</details>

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
