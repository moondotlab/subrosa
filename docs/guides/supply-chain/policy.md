# Set supply-chain rules

Use the root `subrosa.toml` to control version selection, dependency checks and exceptions across the workspace.

## Start with one setting

Add `supply-chain` to the existing required checks in the workspace root.
See the [minimal configuration](../supply-chain.md#protect-everyday-builds). Keep the other checks your team requires.

Run `sr audit` to review findings. Run `sr ci --locked` to check the committed lock and run the required checks.
A required policy also applies to native `sr check`, `sr build` and `sr test` before execution or reuse.
Native package bans and feature rules also affect version selection.
For an imported policy, these rules affect version selection only when you require `supply-chain`.

| Decision | Where to set it | If you omit it |
| --- | --- | --- |
| Minimum age for a new registry version | `[policy] min-publish-age` | Seven days |
| Automatic checks | `[policy] required` | CI runs `check` and `test` |
| Packages to check | `[policy.supply-chain] scope` | The selected plans for a new native policy |
| Permitted licenses | `[policy.supply-chain] licenses` | MIT and Apache-2.0 |
| Registry and Git sources | `[policy.supply-chain] registries` and `git` | crates.io and no Git origins |
| Yanked versions | `[policy.supply-chain] yanked` | Deny for a new native policy |
| Banned packages | `[policy.supply-chain] deny` | No team bans |
| Maximum age of refreshed RustSec data | `[policy.supply-chain] max-snapshot-age` | No refresh deadline |
| Who can publish trusted evidence | [Machine configuration](../reference/configuration.md) | The project cannot authorize its own signing key |

## Set a cooldown

The cooldown gives maintainers and reviewers time to report a problem before a new version enters the lock.
An older release can still contain a vulnerability. Continue checking advisories after selection.

Subrosa applies the seven-day default even without a required supply-chain check.
To make the default visible, set `min-publish-age = "7 days"` under `[policy]`.
The lock records the equivalent interval as `"1 week"`.
The resolver can select an older compatible release. SR6001 identifies a registry that supplies no publication times.

| Situation | Result of the age check |
| --- | --- |
| A version reaches the minimum age | The resolver can consider it. Other rules still apply. |
| The lock already holds a younger version | The cooldown alone does not evict it. Review incoming lock changes. |
| A project requirement specifies an exact version, such as `=1.2.3` | The age check exempts that version. |
| A dependency comes from Git or a path | Registry publication age does not apply. Review the source separately. |
| The team sets `"0"` | The resolver disables the age check. |

For an urgent fix, review the new release and limit any exception to the affected package.
This example exempts the whole package from the age rule until the given date.
It grants no advisory or license exception.

```toml
[[policy.allow.publish-age]]
package = "regex-syntax"
reason = "Reviewed the release that fixes our parser failure"
expires = 2027-01-01
```

1. Run `sr update regex-syntax` from the workspace root.
2. Inspect the lock change and the package source.
3. Run `sr audit` to check the result.
4. Remove the exception when the fix reaches the minimum age.

## Choose the scope

A plan describes the work for a selection of packages, features and targets.
Use `plans` to check these inputs, including build dependencies and procedural macros.
Use `full-lock` when the team also reviews optional versions and other targets before accepting a lock change.

Add this table below `[policy]` only if these rules match your project.
It permits two licenses and one registry. It bans one version of a package.

```toml
[policy.supply-chain]
scope = "full-lock"
licenses = ["MIT", "Apache-2.0"]
registries = ["crates-io"]
deny = [{ package = "beta", version = "=0.3.1", reason = "Fails our compatibility tests" }]
```

Suppose `beta` has versions 0.3.0 and 0.3.1. A new lock can select 0.3.0 if the requirement permits it.
If the only matching version violates a ban, resolution reports the conflict.
An SPDX license expression with `OR` needs one permitted choice. An expression with `AND` needs both.

A full lock cannot identify every enabled feature. Use the selected plans to verify feature rules.
Set `workspace-duplicates` or `workspace-unused` for shared dependencies in a full lock.
Use `patched = "deny"` to flag an ignored advisory when a compatible fix exists. A yanked version cannot supply the fix.

## Check a private application

A missing license can fail the default check, including for a workspace member.
If the team exempts unpublished packages, use both settings below.

1. Set `publish = false` in the application's `[package]` table.
2. Set `private-licenses = []` in the root `[policy.supply-chain]` table.
3. Run `sr audit` to check the result.

This exemption covers every package that cannot publish. Review that scope before you enable it.
A local check used an unpublished application with no declared license and a published dependency.
The application passed. A rule that rejected the dependency's license still blocked the audit.

## Review exceptions and sources

Use the narrowest exception that covers the reviewed case.
Keep age exceptions under `[[policy.allow.publish-age]]`. Put advisory and license exceptions under `[[policy.supply-chain.exceptions]]`.
A change to an exception can affect the next build even when the lock stays unchanged.

In full-lock mode, `license-exclude-dev` skips licenses for packages that only development paths reach.
Use `license-exclude-build` for packages that only build paths reach. Use `duplicates-exclude-dev` to filter duplicate versions separately.
An ordinary dependency path keeps the package in both checks. The source and advisory checks still apply.
Import preserves cargo-deny's defaults. It excludes development-only packages from license and duplicate checks and includes build dependencies.

Use `git` for permitted repository URLs and `targets` for target triples. Use `features` to permit or deny package features.
Give each exception a package, rule, reason, and expiry date. An optional `via` list restricts it to the named direct dependents.
Use `version = "=1.2.3"` to limit an exception to one package version.
For a time limit after publication, use `expires = "P30D"` on an advisory exception.
The publication date plus 30 days is the last permitted UTC date. Reimporting cannot extend that period.
Subrosa uses the earliest reported date. An older offline index needs the archive once to supply the dates.
A `yanked` exception needs one exact version and no `via`. It cannot excuse a missing registry record.
A nonempty `allow` list admits only matching packages. Set `allow-workspace = true` to include all workspace members.
Use `external-paths = [".."]` only when the parent directory itself holds a reviewed package.
The entry permits that exact directory. Its children need separate entries.
An expired exception fails CI. For a license file, `clarify` binds the reviewed `expression` to its `package`, `file`, and `blake3` digest.
Use one entry for each reviewed file. Give all files for the same version the same expression.
Subrosa checks every file. A changed BLAKE3 digest fails the check.
For imported cargo-deny hashes, a mismatch discards the clarification and restores the declared license.

Use `required-git-spec` to set a minimum Git reference. In increasing order, use `any`, `branch`, `tag`, or `rev`.
Use `private-sources` for HTTP or HTTPS URL prefixes. Check the host, port, and full path prefix before adding one.
Set `unused-allowed-source` and `unused-allowed-org` to `warn` or `deny` to find stale permissions.
A private source permission still requires a license check. Set `private-licenses` and `private-license-sources` to exempt specific sources.

## Import a Cargo policy

`sr import` reads `deny.toml` and `.cargo/audit.toml`. Review each reported key and set an expiry for each imported exception.
Keep a separate check for any rule you still need outside the imported policy.
Import sets `scope = "full-lock"` in `[policy.supply-chain]` even without Cargo policy files.
Run `sr audit` to check the rules. Add `supply-chain` to `[policy] required` to enforce the check before builds.
The full-lock check reads every native lock and each workspace's `Cargo.lock` when present.
Set `root` in an independent domain to identify its workspace. Import sets it for a separate cargo-fuzz workspace.
The check includes optional packages and packages for other targets, even when a default build omits them.
With `cargo-policy`, a manual audit checks the default native solution and the Cargo lock of each workspace.
When you require `supply-chain`, the check also includes solutions for older Rust versions.
Those solutions also count for each workspace without a Cargo lock.
Set `graph-features` to include an additional workspace plan for each target.
Use `workspace-default-features` for members and `external-default-features` for dependencies outside the workspace.
Each accepts `allow`, `warn`, or `deny`. A package feature rule can explicitly permit `default` for a reviewed version.

## Find standard library replacements

For standard library suggestions, set `std-replacements = "warn"` under `[policy.supply-chain]`.
Subrosa checks direct crates.io dependencies of workspace members in the selected build plans.
Use `std-scope = "transitive"` for dependencies of other packages, or `"all"` for both.
Use `std-rust-version` only as a fallback for a dependent without a minimum Rust version.
Set `std-ignore-rust-version` to `workspace`, `transitive`, or `all` to ignore that minimum for selected dependents.
For example, Rust 1.70 added `std::sync::OnceLock`. Check which parts of `once_cell` your code uses before removing it.
Subrosa ships the replacement list with the executable. Updating the RustSec snapshot changes only advisory data.

## Verify a migration

1. Run `sr import` in a clean worktree. Review each reported input and set an expiry for each waiver.
2. Compare `sr audit` before and after import with the same lock and advisory snapshot. Check each finding and the exit status.
3. Check the [exported policies](../export.md#dependency-policy) with the original tools before changing CI.

The full-lock policy can check executable files in build packages and their dependencies.
Import preserves the cargo-deny `[bans.build]` settings in `cargo-policy`.
Review the script extensions, interpreter level, archive selection and checksum exceptions before enabling reuse.
Check an unmatched exception against the actual relative path. Update its checksum only after reviewing the changed file.

Keep the original check for any setting that import reports with SR3003.
Examples include unsupported glob syntax and private source prefixes that Subrosa cannot represent.
Review SR3006 before approving an advisory publisher. A project cannot authorize its own publisher.
Subrosa retains fractional ages in `maximum-db-staleness`. Both `P1.5D` and `P1DT12H` give 129600 seconds.
Import maps `disable-yank-checking = true` to `yanked = "allow"`. This disables registry yank checks.
An advisory ignore with a reason and an absolute expiry date includes that last day in cargo-deny.
An individual date takes precedence over `ignore-expiry`. Import sets the native expiry to the next midnight UTC.
Import disables an incomplete exception with `expires = 1970-01-01`.
If Cargo supplies only the last day, replace the placeholder reason and restore the corresponding native expiry.
For example, a last day of `2028-02-29` needs `expires = 2028-03-01`. Keep a supplied duration unchanged.
Review each license separately when one Cargo entry permits several licenses.

For `.cargo/audit.toml`, check `advisories.ignore`, `target.os`, `target.arch`, `yanked.enabled` and `output.deny`.
A target filter applies to cargo-audit's advisories. It cannot remove an independent cargo-deny finding.
If you specify `[output]`, set `quiet` to `true` or `false`. A missing value stops the Cargo workspace audit with SR3003.
Subrosa keeps the other supported settings when an exception needs review. The exception blocks export until you complete the review.
Cargo's output preferences stay in the original file for export. Use `--format json` for Subrosa automation.
Keep cargo-audit for consumers that require its exact JSON or SARIF output.
Run `sr audit` after each review. CI rejects expired exceptions.

## Next

- [Keep advisory checks current](advisories.md)
- [Compare the checks with Cargo](comparison.md)
- [Look up manifest keys](../reference/manifest-keys.md)
