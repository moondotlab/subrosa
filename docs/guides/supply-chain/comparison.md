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
