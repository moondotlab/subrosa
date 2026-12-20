![Subrosa](assets/subrosa-banner.png)

**Subrosa (`sr`) is a Rust build tool for developers and coding agents.**
Share compiled crates and passing test results across terminals, Git worktrees, and projects.
Change a file that only one test reads. Subrosa can rerun that test without recompiling.

In [one Tokio comparison on an Apple M1 Pro](#macos-arm64), eight concurrent builds used **87% less CPU time** and finished **33% sooner** than with Cargo.

Try `sr test --locked` in a trusted Cargo workspace. Keep your `Cargo.toml` and `Cargo.lock`.

[Install](#install) · [Try it](#try-it-in-a-cargo-workspace) · [For agents](#work-with-coding-agents) · [Migrate](#move-a-workspace-to-subrosa) · [CI](#run-the-same-checks-in-ci) · [Benchmarks](#benchmarks) · [Guides](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/README.md) · [subrosa.sh](https://subrosa.sh)

## Install

Subrosa is in beta. These examples use [0.3.0](https://github.com/rebasedinc/subrosa/releases/tag/subrosa-v0.3.0).
The installer verifies the [release archive](https://github.com/rebasedinc/subrosa/releases/latest) against a signed checksum. You can install without Cargo.

**macOS on Apple silicon and Linux on x64 or Arm64** need `curl`, `tar`, and OpenSSH with `ssh-keygen`.

```sh
curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh
```

**Windows x64** needs PowerShell, Windows `tar.exe`, and OpenSSH from Windows or Git for Windows.

```powershell
irm https://github.com/rebasedinc/subrosa/releases/latest/download/install.ps1 | iex
```

The installer puts `sr` in `~/.local/bin` (`%USERPROFILE%\.local\bin` on Windows).
Follow the instructions for `PATH` and check `sr --version`.

Subrosa can use rustup or [download the compiler](#manage-rust-and-project-tools) your project needs. The first run can require network access.
Builds need Xcode Command Line Tools on macOS, a C linker on Linux, or Visual Studio Build Tools on Windows.

## Try it in a Cargo workspace

Start at the root of a trusted Cargo workspace with a current `Cargo.lock` and no `subrosa.toml`.
Omit `--locked` if you have no lockfile.

```sh
sr test --locked
sr test --locked
sr test --locked --verify-reuse
```

1. Check the first run for test failures and unsupported Cargo settings.
2. Read the second summary. For example, `2 units reused` means Subrosa skipped two compilations.
   After the test count, `2 reused from this machine` means it also skipped two tests.
3. Check the last run. Subrosa reruns eligible tests. `Verified 2 reused passes · 0 differed` means both results matched.

Subrosa reads your Cargo files and puts trial outputs under `target/.subrosa/`.
Build scripts and tests can still write files.
Some [inputs escape detection](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/reference/support.md#limits). Tests without a reusable pass run again.

[![Subrosa verifies 63 passes in uv-pep440. A change to a Rust assertion makes one test fail. Restoring the assertion makes all 63 pass.](assets/subrosa-test-reuse.gif)](assets/subrosa-test-reuse.mp4)

[Watch the 24-second demo](assets/subrosa-test-reuse.mp4) · [Read the commands and output](assets/subrosa-demo.txt#L46-L89)

Subrosa 0.1.0 on Apple silicon with a warm store. We shortened the waits.

### Reuse a test result after `sr clean`

<details>
<summary>Try a two-test example. Make one test fail without changing any Rust code.</summary>

1. Start outside any workspace. Use Cargo to create a library with its default test.

   ```sh
   cargo new --lib --vcs none reuse_demo
   cd reuse_demo
   cargo generate-lockfile --offline
   ```

2. Append this test to `src/lib.rs`. Save `456` in `version.txt` beside `Cargo.toml`.

   ```rust
   #[test]
   fn version_file() -> std::io::Result<()> {
       let text = std::fs::read_to_string("version.txt")?;
       assert_eq!(text.trim(), "456");
       Ok(())
   }
   ```

3. Run the tests, remove local outputs, and check what the shared store kept.

   ```sh
   sr test --locked
   sr clean
   sr test --locked
   sr test --locked --verify-reuse
   ```

   Subrosa 0.3.0 printed these lines on an Apple silicon Mac. Times can vary.

   ```text
   test         passed    5.82s  2 units compiled · 2 tests passed
   test         passed    124ms  2 units reused · 2 tests passed (2 reused from this machine)
   Verified 2 reused passes · 0 differed
   ```

4. Change `456` to `457` in `version.txt`. Run `sr --format json test --locked`.
   Expect a nonzero exit. Check for `"compiled":0`, a reused pass for `tests::it_works`, and a failure for `version_file`.
5. Restore `456` and run `sr test --locked`. Both tests should pass.

</details>

**Starting a new project?** Run `sr new hello`, enter `hello`, and run `sr run`.
Expect `Hello, world!`. Commit `subrosa.toml` and `subrosa.lock` with the source.

## Work with coding agents

Paste this prompt into your agent in a trusted Cargo workspace with a current `Cargo.lock`.

```text
Read project instructions.
Check sr --version.
Read sr help test.
Leave Cargo files unchanged.
Do not run sr import.

Run this command twice.
sr --format json test --locked

Add --verify-reuse on run 3.

Report all three exit codes.
Compare test names and results.
Flag warnings and omissions.
Count reused build units.
Count reused test passes.
Report verification errors.
```

Read one JSON object per line. Check each exit status, even when a test passes.

| Record | What to check |
| --- | --- |
| `diagnostic` | Report the severity and code. Flag unsupported Cargo settings before migration. |
| `build` | `compiled` and `reused` count build units. |
| `case` | Match the package, crate, kind, and test name. Check `outcome`. A non-null `reused` identifies a recorded pass. |
| `tests` | Check `failed`, `ignored`, `filtered`, and `unstarted`. Compare `verified` and `differed` with the passes you expected to verify. |

For [the two-test example](#reuse-a-test-result-after-sr-clean), `sr test -p reuse_demo test:tests::it_works` selects one test.
Use `sr --format json test -p reuse_demo test:tests::it_works` to see one pass and one filtered test.

After [migration](#move-a-workspace-to-subrosa), start with `sr query evidence`. It shows available compiler facts and missing checks without compiling.
Use `sr check --since main...` for changes since the merge base with `main`. Test the affected packages. Run `sr ci --locked` on the combined change.

[Project instructions for agents](skills/subrosa-migrate/assets/agents-section.md) · [JSON records and candidate edits](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/agent-workflows.md)

## Share work across terminals and worktrees

To try three fixes at once, give each agent a separate Git worktree at the same commit.
Keep the compiler, lockfile, and store the same. Run `sr check`, `sr test`, or `sr build` in each terminal.

Subrosa shares a CPU and memory budget across commands. One compilation can serve several commands.
A command can wait for that result while independent work continues. Each worktree has its own outputs.

![Worktree A compiles and links an executable. Worktree B checks the inputs and reuses it. The last row shows separate source tools.](assets/subrosa-architecture.svg)

The top two rows show `sr build` in 0.3.0. The source tools in the last row are under development on `main`.

Unrelated projects can [share a dependency](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/concepts/reuse.md) when the compiler, backend, target, profile, features, and observed inputs match.
A build script that reads the checkout path can run again. A check can stop after producing metadata. A build still needs code to link.
To rerun every selected test after migration, set `reuse = false` under `[test]` in the root `subrosa.toml`.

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

The store uses file clones or hard links when the file system supports them.

</details>

<details>
<summary>Choose a command and set up your editor</summary>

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

</details>

[Five Zed worktrees, uv, and ripgrep · 53 seconds](assets/subrosa-demo.mp4) · [GIF](assets/subrosa-demo.gif) · [Transcript](assets/subrosa-demo.txt)

<details>
<summary>Diagnose changes to the test environment on main (after 0.3.0)</summary>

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

For an environment change, match `case.reuse.environment_group` to an `id` in `tests.environment_changes`.
Each group lists the added, removed, and changed names. `sr --format json why reuse test:NAME` includes the group under `environment`.
Subrosa omits these fields without evidence. The local store keeps names and fingerprints. A reader can check guesses about values.

</details>

## Move a workspace to Subrosa

Import when you want `subrosa.toml` to control the project.
`sr import` translates manifests. The [migration skill](skills/subrosa-migrate/SKILL.md) also guides an agent through the comparison with Cargo.

### With an agent

Install the skill at the repository root. The installer registers it in `AGENTS.md` or `CLAUDE.md`.

| Agent | Install | Invoke |
| --- | --- | --- |
| Codex | `sr skill install` | `$subrosa-migrate` |
| Claude Code | `sr skill install --agent claude-code` | `/subrosa-migrate` |

Invoke the skill with this request.

```text
Migrate all Cargo workspaces.
Record builds, artifacts, and
named test outcomes in Cargo.
Run a locked trial.
Flag unsupported settings
before changing manifests.
Repeat the checks after import.
Verify the Cargo export.
Keep jobs that need Cargo.
```

### By hand

<details>
<summary>Compare Cargo and Subrosa before you commit</summary>

1. Record each Cargo build, target, feature selection, and named test outcome. Include doctests and skipped tests.
2. Run `sr import --check` in a clean worktree. Subrosa builds a private copy and reports settings that need review.
3. Resolve the differences. Run `sr import` to write `subrosa.toml` and `subrosa.lock`. This step can rewrite Cargo files.
4. Run `sr build --workspace --locked` and `sr test --workspace --locked`. Match the original targets and features. Compare artifacts and individual tests.
5. Run `sr export --check` and repeat the original Cargo workflow. Review the changes before committing.

For later changes, edit `subrosa.toml` and run `sr export` to regenerate the Cargo files.

</details>

In the [Bun migration](benchmarks/bun/README.md), the exported `Cargo.lock` matched the original byte for byte.
[Watch the ast-grep migration](assets/ast-grep-migration.mp4)

## Compatibility

Keep `Cargo.lock` and use `--locked` to retain Cargo's dependency selections during a trial.

**Subrosa's resolver looks for one version that satisfies several crates.**
When it creates a lockfile, it applies your policy for duplicate versions and the minimum age of registry releases.
By default, Subrosa waits seven days before selecting a new registry release. It exempts exact project requirements and versions already in the lockfile.

In [a study of 391,462 crates](benchmarks/resolution/README.md), Subrosa resolved 99.99% of the crates Cargo resolved.
When both tools succeeded, versions, features, and dependency bindings matched in 80.08% of cases.
Of the 77,177 graphs that differed, **68,443 kept the same package names with fewer versions** under Subrosa.

The [Linux x64 build study](benchmarks/compatibility/README.md) covered the 1,000 most downloaded crates.
After excluding Cargo failures and missing prerequisites, Subrosa matched Cargo on 854 of 867 crates (98.50%).
Both studies used development builds.

## Manage Rust and project tools

Run `sr toolchain list --offline` to see the selected compiler.
Subrosa [finds or installs Rust](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/concepts/toolchains.md) without changing your rustup installations or shell default.

<details>
<summary>Install, update, pin, or remove a compiler</summary>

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

</details>

[Pin a tool to its library](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/manifest.md#project-tools) in the root `subrosa.toml`.
For example, set `wasm-bindgen-cli = { version-from = "wasm-bindgen" }` under `[tools]`.
Run `sr lock` and commit `subrosa.lock`. The lock must contain exactly one version of `wasm-bindgen`.
Developers and CI can now run the same tool with `sr tool run wasm-bindgen-cli --locked --bin wasm-bindgen -- --version`.

## Check dependencies before they build

Run `sr audit` to check licenses, sources, and advisories without executing project code.
Use `sr audit --file Cargo.lock` for registry advisories alone. It skips workspace policy and yanked versions.

<details>
<summary>Enforce policy before a build, check, or test</summary>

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

</details>

<details>
<summary>Find duplicate dependencies, unused features, and unreachable public items</summary>

- Trace a dependency and its version with `sr why package <package>`.
- Find what enabled a feature with `sr why feature <package>/<feature>`.
- Find unused dependencies and private features with `sr check --all-contexts`. Check coverage with `sr query invariants`.
- Find public items that other crates cannot reach. Set `unreachable_pub = "warn"` under `[lints]` and run `sr check --all-contexts`.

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

A [shard](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/ci.md#shards) is one job's share of a CI plan. Subrosa keeps each test binary together.
Run `sr ci verify` with the plan and the job records to detect missing work.
In the [ripgrep demo](assets/subrosa-demo.txt#L91-L127), two records covered 25 of 37 assignments. The third completed the plan.
More shards can finish sooner and cost more. GitHub [rounds each job up](https://docs.github.com/en/billing/reference/actions-runner-pricing) to a whole minute.

## Benchmarks

**Warm** runs repeat a command without edits. Subrosa took over 10% less time than Cargo in all 48 warm comparisons.
**Cold** runs start with empty outputs. Subrosa finished within 10% of Cargo's time in 48 of 60 cold comparisons.
**Lock** covers checks of existing locks and updates to one package.

| Task | Faster | Tie | Slower |
| --- | ---: | ---: | ---: |
| Warm | 48 | 0 | 0 |
| Edits | 24 | 16 | 8 |
| Cold | 2 | 48 | 10 |
| Lock | 16 | 1 | 7 |

We compared [Subrosa `5c2eb32`](https://github.com/rebasedinc/subrosa/commit/5c2eb32818a056500e054433e73a16695352e792) with Cargo on December 17, 2026.
Oxc used Cargo 1.100.1. Tokio and ripgrep used Cargo 1.102.0-nightly.
Each tool ran once per comparison on macOS Arm64, Linux x64, Linux Arm64, and Windows x64.
The [180 verified comparisons](benchmarks/studies/2026-12-17/README.md) count times within 10% of Cargo's elapsed time as ties.
We excluded 12 new lockfiles because the tools selected different dependencies.

[Results by workflow](benchmarks/studies/2026-12-17/README.md#workflow-comparisons) · [Mac timings](benchmarks/studies/2026-12-17/README.md#macos-arm64) · [Platform data](benchmarks/raw/v0.3/report.json) · [Reproduction](benches/README.md#select-stable-releases)

### macOS Arm64

In the [December 16 study](benchmarks/studies/2026-12-16/README.md), we built Tokio in eight worktrees at once on an Apple M1 Pro.
Each build started with empty outputs and used one job. We timed each tool once until its last build finished.

[![Cargo took 19.995 seconds and Subrosa took 13.449. CPU time fell from 123.194 to 15.573 seconds. Peak memory fell from 3,216 to 573 MiB. Disk use fell from 1,189 to 346 MiB.](assets/tokio-worktrees.svg)](benchmarks/studies/2026-12-16/metrics.csv)

In a [second checkout](benchmarks/studies/2026-12-16/timings.csv), the unchanged build took 5.194 seconds with Cargo and 0.220 with Subrosa.
After the first edit, Cargo took 0.353 seconds and Subrosa took 0.550.

## Help and contributions

Run `sr help <command>` for options or `sr explain <code>` for a diagnostic.
To report a problem, run `sr report` and open the link it prints.
Include the code if you have one, as in `sr report SR5076`.

[Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [Apache-2.0](LICENSE)

<sub>Rebased, Inc. develops Subrosa.</sub>
