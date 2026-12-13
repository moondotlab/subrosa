# Check dependencies before a build

Use `sr` to review a Cargo checkout or require a policy before a native build runs code or reuses a result.

## Try it without importing

Start at the workspace root with a committed `Cargo.lock`. The first check needs access to package sources and advisory data.
Subrosa runs these checks in the executable. Your application needs no extra dependency, running service or registry extension.

1. Run `sr audit --help` to check that your executable includes this command. The signed 0.2.0 release predates it.
2. Run `sr audit` to check the workspace. Subrosa reads the lock and supported Cargo policy files without running project code.
3. Read the scope, result and RustSec digest. Resolve any error before building.
4. Run `sr audit --offline` to check whether the local store has all required inputs.

An audit keeps temporary manifests, advisory data and downloaded sources in the store. It leaves the checkout unchanged.
Read `audit only` as a result for this invocation. Cargo trials need a separate audit. Running Cargo directly never invokes Subrosa.

## Protect everyday builds

For a native workspace, add `supply-chain` to `[policy] required` in the root `subrosa.toml`.
For a workspace with the default checks, use the following policy.

```toml
[policy]
required = ["check", "test", "supply-chain"]
```

Keep other required checks. The default policy permits MIT and Apache-2.0. It permits crates.io and rejects unapproved Git sources.
Review [private packages](supply-chain/policy.md#check-a-private-application) if your application has no public license.
Run `sr ci --locked` to verify the committed lock. Developers can continue to use `sr build`, `sr check` and `sr test`.

| When | What changes for the team |
| --- | --- |
| Choosing versions | New registry choices have a seven-day [cooldown](supply-chain/policy.md#set-a-cooldown) by default. A ban can change the selected version. |
| Before execution | A required failure stops the affected work before a build script runs. |
| Reusing a build | A changed advisory, expired exception or missing required review can block an unchanged lock. |
| Updating the evidence | A [trusted refresh](supply-chain/advisories.md) updates the store. Other stores need their own refresh or a verified copy. |
| Shipping | [Check the actual release](supply-chain/releases.md). A lock alone cannot identify the linked objects or prove which functions a program calls. |

In a local check, the application depended on `aho-corasick 1.1.5`. Its license expression was `Unlicense OR MIT`.
The first build passed. We then changed only the permitted licenses to Apache-2.0.
The next locked build stopped before any action ran. The source and the lock stayed unchanged.
A previously successful build cannot override a new license rule.

A first check can use the release's RustSec checksum. A warm check can use the verified local index.
Set a refresh deadline if the team needs current evidence. An offline success alone cannot establish freshness.
No check can prove the absence of malicious code or undisclosed defects.

## Read a finding

This excerpt comes from a Cargo workspace with an optional dependency on `aho-corasick`.
Its team banned `memchr` in `deny.toml`. The default build did not select the optional feature.

```console
$ sr audit
error[SR6020]: package `memchr 2.8.3` violates `denied-package`
  = note: required by full lock (aho-corasick → memchr)
  = help: remove or replace `memchr`. denied by project policy
```

Enabling the feature adds that locked dependency to the build. The finding identifies a team rule. It makes no claim about a vulnerability in `memchr`.
Review the dependency that introduces it. [Compare the scopes](supply-chain/comparison.md) before changing a rule.

## Resolve a finding

1. Identify the package, version, rule and dependency path in SR6020. Check the scope of the audit.
2. For an advisory in a native workspace, run `sr update --list` to see the affected packages.
3. Run `sr update --advisory <id>` with the reported identifier. Review the lock change and any resolver conflict.
4. Run `sr audit` again with the same policy and evidence.
5. Run `sr ci --locked` before committing the fix.

For a package ban, remove or replace the dependency. For an expired exception, review the original reason and the affected version.
If SR6019 reports missing evidence, [restore the evidence](supply-chain/advisories.md) before accepting a cached result.
Use [signed package reviews](supply-chain/reviews.md) when a version needs an independent review.

## Choose the input

| Command | What a pass covers |
| --- | --- |
| `sr audit` in a Cargo checkout | The lock and supported settings from the root cargo-deny and cargo-audit files. SR3003 identifies unsupported settings. |
| `sr audit` in a native workspace | The root policy. The terminal identifies the selected plans or the full lock and whether builds require the check. |
| `sr audit --file Cargo.lock` | Registry advisories only. This skips workspace rules, yanks, Git and path dependencies. SR6007 identifies invalid input or a file over 64 MiB. |
| `sr audit --binary path/to/program` | Crates.io advisories for a cargo-auditable inventory. SR6021 identifies limited or missing coverage. |

For automation, run `sr audit --format json`. Read the `supply-chain` record, each `diagnostic` and the final exit status.
The [agent workflow](agent-workflows.md#check-dependency-policy-without-running-project-code) explains how to handle each failure.

## Next

- [Set project rules](supply-chain/policy.md)
- [Keep advisory checks current](supply-chain/advisories.md)
- [Compare with Cargo](supply-chain/comparison.md)
