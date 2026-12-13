# Compare supply-chain checks with Cargo

Decide which checks your team needs by comparing the same packages, policy, advisory data and build results.

## What changes for developers

Cargo selects and builds dependencies. [Cargo Audit](https://rustsec.org/) checks a lock against advisories.
[Cargo Deny](https://embarkstudios.github.io/cargo-deny/checks/cfg.html) checks a dependency graph against policies for advisories, bans, licenses and sources.
Teams can require these commands before every build in a wrapper or CI job.

Subrosa runs the required check inside the native build command.
A developer who runs `sr build` directly gets the check even outside CI.
A developer who runs Cargo directly still needs the Cargo checks.

| Decision | Cargo workflow | Native Subrosa workflow |
| --- | --- | --- |
| Delay new registry versions | Set [Cargo's minimum age](https://doc.rust-lang.org/cargo/reference/config.html#registryglobal-min-publish-age). Its default is zero. | Seven days by default. Review [exemptions](policy.md#set-a-cooldown) before relying on the delay. |
| Avoid a banned version | Check the resolved graph with Cargo Deny and revise the selection if necessary. | A package ban or feature rule can prevent selection of an incompatible version. |
| Check an unchanged build | Arrange the Cargo checks before building or restoring a cached result. | A required check can block reuse after a new advisory, expired exception or trust change. |
| Review another target or feature | Select the relevant graph and check each independent lock. | Use the full lock for version coverage. Use selected plans for enabled features. |
| Inspect a release | Cargo Audit can read embedded Rust inventories. | An inventory gives partial coverage. [Signed receipts](releases.md) can also identify native link inputs and embedded programs. |

The principal difference is when a required rule can stop work. A cooldown cannot establish trust in a publisher.
A full lock cannot prove that an affected function runs. A clean advisory check cannot detect an undisclosed vulnerability.

## Why Subrosa can report more

Consider a binary named `shelf`. Its optional dependency `aho-corasick 1.1.5` pulls in `memchr 2.8.3`.
The team banned `memchr` in `deny.toml`. Both versions appear in the committed lock.

| Check on this example | Observed result | Explanation |
| --- | --- | --- |
| Cargo Audit 0.23.0 | Passed | No matching advisory. A team ban is a different rule. |
| Cargo Deny 0.22.3 with default features | Passed with one unused license warning | The selected graph omitted the optional dependency. |
| Cargo Deny with all features | Failed with exit 2 | Enabling the feature exposed the banned package. |
| `sr audit --deny-exit-code` in the Cargo checkout | Failed with exit 2 | The full lock exposed the same package before feature selection. |

The [diagnostic](../supply-chain.md#read-a-finding) identifies the direct parent.
A team that bans a package anywhere in its lock can act on this finding immediately.
A team investigating a shipped program still needs the build selection and artifact evidence.

Other policy inputs can also change the result.

- An independent cargo-fuzz workspace can lock a package that the root build never uses.
- A Cargo Audit rule can apply to a registry advisory even when a Cargo Deny graph filter excludes the package.
- A lock can omit the feature that activated a dependency edge. A possible path alone cannot prove runtime use.
- An imported exception without a reason or an expiry needs review. Subrosa keeps the affected rule active.

## What the project comparison established

The Cargo Deny comparison covered 39 pinned projects. Two disposable fuzz locks needed updates for locked resolution.
The comparison activated test exceptions in disposable manifests. It granted no production approvals.
The Agave comparison needed one additional forwarded feature for Cargo metadata.

| Scope | Matching package findings | Additional findings | Different exit codes |
| --- | ---: | ---: | ---: |
| Cargo Deny package selection projected onto the locks | 11,906 | 51 | 0 |
| Complete locks with Cargo Deny rules | 11,906 | 1,806 | 8 |

The comparison counted each package name, version, rule and severity once per project.
Both tools rejected all 39 projects. This sample cannot establish the rate of incorrect refusals on clean projects.
The projection used the reference package selection. It cannot reconstruct feature activation on every edge.

Five projects accounted for the 51 additional findings. These included 40 license errors and 11 duplicate warnings.
They involved optional paths that also reach development dependencies. Review those paths before deciding that a finding provides additional protection.
The 1,806 full-lock differences fell into these groups. Each entry counts once.

| Group | Entries | What to review |
| --- | ---: | --- |
| Outside the Cargo Deny selection | 1,068 | Other targets, optional packages and graph filters |
| Duplicate groups among selected packages | 270 | Which additional versions formed a group |
| Present only in native locks | 163 | Whether the native solution matches the intended inputs |
| Selected package outside the license check | 160 | Development, build and optional paths |
| Separate fuzz lock | 145 | The independent workspace and the checks its team requires |

These counts describe rule and scope differences. They do not measure newly discovered vulnerabilities.
The independent Cargo Audit settings for tracing added seven selected warnings that Cargo Audit also reported.
Retaining all 48 pending exception reviews changed one more full-lock exit code in the combined comparison.

A separate registry comparison matched Cargo Audit on 692 errors and 463 warnings across 39 locks.
That comparison excluded yanks. Keep any check that covers an unsupported rule, database or required output format.

## What the checks cost on one Mac

This sample compares a policy check before every build. It excludes installation, import and online updates.
The example program counted string matches with `aho-corasick 1.1.5` and its dependency `memchr 2.8.3`.
Both projects used identical Rust source, version checksums, features, license rules, registry rules and a seven-day cooldown.
The RustSec data came from December 11, 2026. Both checks accepted the projects.

The host was an Apple M1 Pro with 16 GiB of memory and macOS 27.2.1.
Both workflows used Rust 1.102.0-nightly from the December 5 toolchain.
The [raw records](../../../benchmarks/raw/2026-12-13/supply-chain.jsonl) identify the Subrosa source, RustSec revision, commands and individual process measurements.

| Workflow | Commands in order |
| --- | --- |
| Cargo tools | Cargo Audit 0.23.0, Cargo Deny 0.22.3 with all checks, then Cargo 1.102.0-nightly with `build --frozen` |
| Subrosa | Release build of `sr` with the imported full-lock policy and `sr build --locked --offline` |

Cargo Deny handled yanks. Cargo Audit skipped a second yank check. The policy-only comparison omitted compilation and used `sr audit --offline`.
Both projects used local package and advisory inputs. The sandbox blocked outbound IP connections.
Cargo had unpacked sources. Subrosa populated a fresh store from local archives.

| Job | Tool | Elapsed ms | CPU ms | Peak MiB | Disk MiB |
| --- | --- | ---: | ---: | ---: | ---: |
| First build | Cargo tools | 1610.0 | 2350.1 | 251.3 | 12.9 |
| First build | Subrosa | 1375.9 | 2082.0 | 249.1 | 8.8 |
| One source edit | Cargo tools | 404.3 | 650.1 | 200.0 | 12.8 |
| One source edit | Subrosa | 208.4 | 311.8 | 191.8 | 10.7 |
| Unchanged build | Cargo tools | 255.4 | 393.2 | 109.6 | 12.8 |
| Unchanged build | Subrosa | 13.6 | 13.2 | 16.7 | 10.7 |
| Policy only | Cargo tools | 233.5 | 376.1 | 110.9 | 12.8 |
| Policy only | Subrosa | 12.5 | 10.8 | 15.3 | 10.7 |

The largest difference came on the unchanged build. Subrosa started no child process.
The separate Cargo tools started processes to examine the dependency graph.
The warm Subrosa audit reused the verified RustSec index. It recorded zero acquisition and parsing time.

Each case has one sample. Other development work ran on the host. Treat differences within 10% as ties.
Peak memory was effectively tied during compilation.
The first build compiled three units. The edit changed one string and compiled only the application.
The unchanged build compiled nothing. Both executables printed the expected counts before and after the edit.

Elapsed and CPU times sum the commands in each workflow. Peak memory is the largest sampled sum of resident process memory.
Sampling can miss short peaks and count shared pages twice.
Disk counts allocated file blocks in the target directory and the Subrosa store, with hard links counted once.
It excludes installed tools, preloaded Cargo sources, the registry mirror and input advisory databases.

A team that runs Cargo checks only in CI pays a different local cost.
Cargo build alone took 967.5 ms on first use, 164.8 ms after the edit and 22.2 ms on the unchanged build.
It finished the first two builds sooner than the protected Subrosa command. The separate policy checks account for the difference in workflow cost.
The application files differed in size by less than 1%.
These measurements describe development work on one small project. They cannot predict a production application's running time or memory use.

## Check a larger lock

The same Mac checked a pinned Wasmtime lock with 581 entries. This separate comparison covered registry advisories only.
Cargo Audit and `sr audit --file` matched on all 20 errors and 23 warnings by package, version, advisory ID and severity.
The tools used the same local RustSec data. This one sample excluded yanks, builds and workspace policy.

| Command | Elapsed ms | CPU ms | Peak MiB |
| --- | ---: | ---: | ---: |
| Cargo Audit | 78.8 | 76.4 | 19.2 |
| Subrosa with a verified index | 12.2 | 10.9 | 12.0 |

The [raw records](../../../benchmarks/raw/2026-12-13/supply-chain.jsonl) include the Wasmtime revision, lock digest and process measurements.
Run both workflows on your own lock before estimating CI savings.

## Migrate automation

1. Run `sr audit --format json` on the same revision as the Cargo jobs.
2. Compare rules, dependency paths, feature sets, advisory revisions, exceptions, severity and exit status.
3. Explain each stricter decision. Investigate missing checks, ambiguous paths and unexpected approvals.
4. Verify the [exported policy](../export.md#dependency-policy) with the original commands before changing a required job.

By default, an audit with policy errors exits with 1.
Use `sr audit --deny-exit-code` when automation needs Cargo Deny categories.
Add 1 for advisories, 2 for bans, 4 for licenses and 8 for sources. Count each failed category once.
For example, a full lock that adds a license error to an advisory error changes the result from 1 to 5.
Inspect diagnostics for invalid input before interpreting the sum. Warnings add nothing.

## Next

- [Set project rules](policy.md)
- [Interpret audit output](../agent-workflows.md#check-dependency-policy-without-running-project-code)
- [Verify release inputs](releases.md)
