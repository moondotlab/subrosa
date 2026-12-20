![Subrosa](assets/subrosa-banner.png)

**Subrosa builds, checks, and tests Rust projects.** Try `sr test` in a Cargo workspace without changing your manifests.

Build a crate in one Git worktree and reuse it in another.
Change a file that only one test reads. Subrosa can rerun that test without recompiling.

[Install](#install) · [Try it](#try-it-in-a-cargo-workspace) · [Benchmarks](#benchmarks) · [Migrate](#move-a-workspace-to-subrosa) · [Guides](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/README.md) · [subrosa.sh](https://subrosa.sh)

## Install

**macOS** (Apple silicon) · **Linux** (x64 or Arm64)

```sh
curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh
```

**Windows x64 with PowerShell**

```powershell
irm https://github.com/rebasedinc/subrosa/releases/latest/download/install.ps1 | iex
```

The [installer](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/install.md) verifies the signed checksum. Follow its instructions for `PATH` and run `sr --version`.
These examples use [Subrosa 0.3.0](https://github.com/rebasedinc/subrosa/releases/tag/subrosa-v0.3.0) (beta).

Subrosa uses a matching Rust installation from rustup or [downloads the compiler](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/concepts/toolchains.md) your project needs.
Builds need Xcode Command Line Tools on macOS, a C linker on Linux, or Visual Studio Build Tools on Windows.

## Try it in a Cargo workspace

Open a trusted Cargo workspace with no `subrosa.toml`. Run this command twice from the workspace root.

```sh
sr test
```

Check the second summary. In a small library, we saw two kinds of reuse.

- `2 units reused` meant Subrosa could use the existing build outputs.
- `2 reused from this machine` meant it could also skip both tests.

Change an input and run `sr test` again. Subrosa reruns tests whose [recorded inputs](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/concepts/reuse.md) changed.
To check saved passes against fresh runs, use `sr test --verify-reuse`.
With a build from `main` after 0.3.0, use `sr why reuse` to see why a test ran again.

Trial outputs go under `target/.subrosa/`. Subrosa leaves the Cargo files alone.
Review any warnings about unsupported settings. Build scripts and tests can still write files.

**New project?** Run `sr new hello`, enter `hello`, and run `sr run`. Expect `Hello, world!`.

## Share work across terminals and worktrees

Run `sr check` and `sr test` in separate terminals.
Both commands share a CPU and memory budget. One compilation can serve both while independent work continues.

To try several fixes at once, give each one a [Git worktree](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/parallel-work.md).
Each worktree keeps its own outputs. Even unrelated projects can share dependencies when the compiler, settings, and inputs match.

| Task | Command |
| --- | --- |
| Check an edit before linking | `sr check` |
| Build the project | `sr build` |
| Run failures and tests without results | `sr test --failed` |
| Generate documentation | `sr doc` |
| Run benchmarks | `sr bench` |
| Investigate a slow build | `sr query timings` |
| Check licenses, sources, and advisories | `sr audit` |

`sr audit` checks dependencies without running project code.
After import, you can [require this check](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/supply-chain/policy.md) before builds, checks, and tests, including when Subrosa reuses work.

[Check on save](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/editors.md) · [Manage Rust](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/workspace-rust.md) · [Pin project tools](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/manifest.md#project-tools)

## Benchmarks

We built Tokio in one worktree, then built the same commit in a second worktree.
Subrosa saved nearly five seconds on the second build. Cargo finished the first rebuild after an edit 0.20 seconds sooner.

[![Tokio in a second worktree. Cargo took 5.19 seconds and Subrosa took 0.22. After an edit, Cargo took 0.35 seconds and Subrosa took 0.55.](assets/tokio-worktrees.png)](benchmarks/studies/2026-12-16/README.md#tokio-worktrees)

The [worktree study](benchmarks/studies/2026-12-16/README.md#tokio-worktrees) ran each tool once per task on an Apple M1 Pro.
In a [separate study](benchmarks/README.md), Subrosa took over 10% less time than Cargo in all 48 comparisons without edits.
With empty outputs, 48 of 60 comparisons finished within 10% of Cargo’s time.

## Move a workspace to Subrosa

Import when you want `subrosa.toml` to control your project.

1. Record your Cargo build and test results. Note the targets, features, and skipped tests.
2. Run `sr import --check` in a clean worktree. Review the settings that need attention.
3. Run `sr import` to write `subrosa.toml` and `subrosa.lock`. This step can rewrite Cargo files.
4. Repeat the builds and tests with the same settings. Compare the artifacts and named test results.
5. Run `sr export --check` and repeat the original Cargo workflow before committing.

To delegate the comparison, install the [migration skill](skills/subrosa-migrate/SKILL.md) at the repository root.
Use `sr skill install` for Codex or `sr skill install --agent claude-code` for Claude Code.

> Use subrosa-migrate to compare this workspace with Cargo. Run `sr import --check`. Show me any differences before changing manifests.

### Compatibility

Use `sr test --locked` with a current `Cargo.lock` to keep Cargo’s version choices during a trial.
When creating a lockfile, Subrosa applies your dependency policy and looks for one version that satisfies several crates.

In a [study of 391,462 crates](benchmarks/resolution/README.md), Subrosa resolved 99.99% of the crates Cargo resolved.
The tools chose different dependency graphs in 77,177 cases.
In 68,443 of those cases, Subrosa kept the same package names with fewer versions.

[Import and export](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/concepts/trial-and-import.md) · [Build compatibility](benchmarks/compatibility/README.md) · [Bun migration](benchmarks/bun/README.md) · [Known limits](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/reference/support.md#limits)

## Run the same checks in CI

Run `sr ci --locked` locally to check and test a Cargo workspace against its committed lockfile.
After import, the same command runs your project’s required checks and verifies tracked Cargo exports.

Keep your Cargo job required while you compare results. Add this step after checkout in a separate GitHub Actions job.

```yaml
- uses: rebasedinc/subrosa-action@v0.3.0
  with:
    run: ci --locked
```

[Cache builds](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/ci.md#github-actions) · [Split work across jobs](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/ci.md#shards) · [Share signed libraries](https://github.com/rebasedinc/subrosa/blob/subrosa-v0.3.0/docs/guides/ci.md#share-a-protected-branchs-builds)

## Help and contributions

Run `sr help test` for test options. Use `sr explain SR5076` to understand a test verification failure.
To report a problem, run `sr report` and open the link it prints.

[Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [Apache-2.0](LICENSE)

<sub>Rebased, Inc. develops Subrosa.</sub>
