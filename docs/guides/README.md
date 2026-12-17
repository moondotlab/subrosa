# Subrosa guides

Subrosa builds, checks, and tests Rust projects with stock Rust. Its command is `sr`.
Build and test an existing Cargo workspace twice to check which results Subrosa can reuse.

## Start here

- [Install Subrosa](install.md). Check host prerequisites and install the signed executable.
- [Try a Cargo workspace](first-steps.md). Build twice and read the reuse counts before changing manifests.
- [Create a Rust package](new-project.md). Initialize a native package and run its binary.

## Supply chain

- [Check dependencies before a build](supply-chain.md). Audit a Cargo checkout or protect native builds and reused results.
- [Set project rules](supply-chain/policy.md). Choose the cooldown, scope, licenses, sources and exceptions.
- [Keep advisory checks current](supply-chain/advisories.md). Refresh RustSec or verify a signed team feed.
- [Verify dependency reviews](supply-chain/reviews.md). Check Cargo Vet history, signed reviews and optional witnesses.
- [Verify a release](supply-chain/releases.md). Check a Rust inventory or the inputs to the final link.
- [Compare with Cargo](supply-chain/comparison.md). Interpret additional findings and compare CPU, memory, disk and elapsed time.

## Guides

- [Migrate from Cargo](migrate.md). Install the migration skill, select an assessment or import, and verify the build and tests.
- [Return to Cargo](export.md). Export the project and check it with stock Cargo.
- [Parallel work](parallel-work.md). Use the same store from multiple worktrees.
- [Workspace Rust](workspace-rust.md). Run the same Rust release in the terminal and editor when you switch projects.
- [Editors](editors.md). Connect rust-analyzer to a native workspace.
- [Continuous integration](ci.md). Run a Cargo trial with [Subrosa Action](https://github.com/marketplace/actions/subrosa-action), select checks, and verify reused tests.
- [Container images](containers.md). Keep dependency builds in a separate image layer.
- [Native manifests](manifest.md). Define packages, dependencies, profiles, and toolchains.
- [Shorten async rebuilds](async-builds.md). Move selected async methods into a helper crate.
- [Replay the demo](replay-the-demo.md). Reproduce the recorded worktree, test, and CI examples.

## Concepts

- [How a build works](concepts/how-subrosa-works.md). Follow one build request from manifest to result.
- [Artifact and test reuse](concepts/reuse.md). Check when a previous result still applies.
- [Machine admission](concepts/admission.md). Understand why concurrent commands wait for CPU or memory.
- [Trial, import, and export](concepts/trial-and-import.md). Compare the files each operation reads and writes.
- [Projects and locks](concepts/projects-and-locks.md). Find which packages share a lockfile and a dependency policy.
- [The machine store](concepts/store.md). Locate shared build outputs and check disk use.
- [The team store](concepts/team-store.md). Identify signed results eligible for reuse across machines.
- [Toolchain selection](concepts/toolchains.md). Find the compiler and components a workspace uses.
- [Output and diagnostics](concepts/output.md). Interpret exit codes and JSON records.
- [Terms](concepts/terms.md). Look up build terminology.

## Reference

- [Cargo command equivalents](reference/cargo-commands.md). Look up a Cargo command and its limits.
- [CLI commands](reference/commands.md). Look up syntax and flags.
- [Diagnostic codes](reference/codes.md). Find the cause and correction for an SR code.
- [Manifest keys](reference/manifest-keys.md). Look up project settings and legacy forms.
- [Machine configuration](reference/configuration.md). Find defaults and overrides.
- [Environment variables](reference/environment.md). Find variables that Subrosa reads or sets.
- [Build facts](reference/build-facts.md). Read the file named by RUST_BUILD_FACTS.
- [Nested builds](reference/nested-builds.md). Look up tools that run Cargo during a build.
- [External tools](reference/tools.md). Check integrations and export requirements.
- [Support and limits](reference/support.md). Check hosts, toolchains, and observation limits.

## Performance

Compare elapsed time, CPU time, peak memory and disk use for your workflow.
The December 17 study compares Subrosa `5c2eb32` with Cargo on three projects and four platforms.
[Coverage and inputs](../../benchmarks/studies/2026-12-17/README.md) · [Workflow comparisons](../../benchmarks/comparisons.md) · [Earlier studies](../../benchmarks/README.md)

## Coding agents

Run `sr skill install` from the Cargo repository root to register the migration skill with your agent.
Ask for an assessment or a whole-project migration. [Installation and prompts](migrate.md#use-the-migration-skill) · [Agent workflow](agent-workflows.md) · [Markdown index](llms.txt)
