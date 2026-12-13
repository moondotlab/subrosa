# CI

Run workspace checks alongside Cargo or run the required checks of a native Subrosa project.

## Try CI on a Cargo workspace

Start at the Cargo workspace root with a committed `Cargo.lock`.
`sr ci` checks and tests every member, including members outside Cargo's `default-members`.

Subrosa reads the Cargo manifests and lockfile. It writes its own files under the Cargo target directory and in the Subrosa store.
Project build scripts and tests can still write files. Read the trial warnings for settings that Subrosa handles differently.

1. Add a shadow job that runs `sr ci --locked` alongside Cargo. Keep the Cargo job required and the shadow job optional.
   [GitHub Actions workflow](#github-actions) · [Store setup for other CI systems](#keep-the-store-in-the-ci-cache)
2. Check that both jobs use the same `Cargo.lock`. A missing lock or a required dependency change gives SR6008.
3. Compare the named tests, outcomes, and skips for the same commit, compiler, features, and target.
   Use `cargo check --workspace --locked` and `cargo test --workspace --locked` for the Cargo baseline.
   Use `sr --format json ci --locked` for per-case outcomes and counts of compiled and reused units.
4. Record elapsed time for each whole job, including cache transfers. Compare cold jobs separately from jobs with restored stores.
   Use the same runner type and collector for CPU time and peak memory.

A failed check or test fails the shadow job. Its status stays visible on the pull request.
For a required Subrosa check, run `sr ci --locked --verify-reuse` until your team evaluates the test observation limits.
Subrosa reruns eligible cached passes in fresh processes and reuses compiled artifacts. [Test observation limits](#verify-reuse-on-a-schedule)
Sharding and the optional GitHub dependency submission require native manifests. A shard request in a Cargo trial gives SR1010.

### Example from scopeguard

Cargo and Subrosa used rustc 1.100.1 on macOS Arm64 with scopeguard 1.2.0 at `bb988222`.
The checkout included a Cargo-generated `Cargo.lock`. Both tools passed the same eight unit tests and six doctests.
With an empty store, Subrosa compiled one unit for the check and three for the tests.

We then ran two local jobs in fresh checkouts at the original path. Each job restored a copy of that store.
The ordinary shadow job compiled nothing and reused eight test passes. The verification job printed these status lines.

```console
$ sr ci --locked --verify-reuse
check        passed      7ms  1 unit reused
Verified 8 reused passes · 0 differed
test         passed    493ms  3 units reused · 14 tests passed
ci           passed    518ms  2 checks
```

Changing one assertion made both tools identify `tests::test_defer` as the only failing test. Cargo exited 101 and Subrosa exited 1.

## Required checks

In a native project, `sr ci` runs each check that the root `[policy] required` names. With no `required`, it runs `check` and `test`.

```toml
[policy]
required = ["check", "test", "fmt"]
```

| Value | What `sr ci` runs |
| --- | --- |
| `check` | `sr check` of each member. |
| `test` | `sr test` of each member. |
| `fuzz` | `sr test kind:fuzz`, which replays the corpus of each fuzz crate. |
| `features` | `sr check --all-contexts`: each feature context that `[policy] features` of a package names. |
| `msrv` | `sr check --msrv`: each package that states `rust-version`, with that exact rustc. |
| `fmt` | `sr fmt --check`, which changes no file. |
| `supply-chain` | Check the selected plans or the full lock against the root policy and a verified RustSec snapshot. |

The summary lists checks in table order. A required `supply-chain` check runs before the work it protects.
Each build shard checks its own inputs, even when a different shard reports the policy result.
When Git tracks an exported Cargo file, `sr ci` also checks that the file matches its export.

A check that has nothing to check is missing, and `sr ci` fails with SR5030. `fuzz` is missing when no fuzz crate has
an input, and `msrv` when no member states `rust-version`. SR6019 names a missing or invalid supply-chain snapshot.

The output names each check, its result, and its elapsed time. Counts show what compiled or what Subrosa reused.
For a failed test, the diagnostic names the test and gives the command that runs it again.

## Check dependency policy

Run `sr audit` in a workspace to check dependencies without building the project.
Subrosa keeps downloaded sources, advisory data, and temporary manifests in its store. It leaves the checkout unchanged.

| Input | What Subrosa checks |
| --- | --- |
| Cargo workspace | The packages in `Cargo.lock` and supported rules from the root cargo-deny and cargo-audit files. SR3003 identifies settings that need review. |
| Native workspace | The root policy in `subrosa.toml`. The default scope covers the selected plans. Use `scope = "full-lock"` to include other locked packages. |
| `sr audit --file path/to/Cargo.lock` | Registry advisories only. This command skips workspace policy, yanks, path dependencies, and Git dependencies. |
| `sr audit --binary path/to/program` | Crates.io advisories for the Rust packages in a cargo-auditable inventory. Subrosa never runs the program. |

Use `--file` when you have only a lockfile. SR6007 reports an invalid lockfile or one larger than 64 MiB.
Vulnerabilities fail this check. Informational advisories produce warnings.
A workspace check can also need package sources, registry data, and compiler information for the selected targets.
Use `--offline` to prohibit downloads. Subrosa reports missing inputs.
Use `--format json` for JSON Lines. Read the `diagnostic` records and the exit status. The `supply-chain` record describes the evidence.

The notes identify findings that require resolved features or package sources.
A dependency path identifies the packages that brought in an affected version.
A version match leaves function reachability unverified. It cannot show whether the program calls the affected function.

Use `sr audit --deny-exit-code` if automation reads cargo-deny exit codes.
Add 1 for advisory errors, 2 for bans, 4 for licenses and 8 for sources. Count each category once.
For example, errors in bans, licenses and sources give 14. Warnings add nothing.
Check for input errors before you interpret the sum.
The sum covers every policy failure in scope. Extra full-lock findings can set more bits than cargo-deny sets.

Import preserves Cargo's database paths and Git client options for export. Subrosa uses its own store and the approved advisory publisher.
A checkout cannot change the machine's advisory directory.
A cargo-deny graph can exclude packages, development dependencies or unpublished roots.
A dependency still needs a check if another retained root reaches it.
Target features in the graph select platform conditions for that target.
An independent cargo-audit policy still checks registry advisories across the lock.
Neither graph exclusions nor license filters can remove a signed review requirement.

1. Run `sr audit` alongside your existing checks on the same revision.
2. Compare the packages, rules, exceptions, advisory dates, severity, output and exit status.
3. Keep the existing checks until the complete policy and automation agree.

For automatic checks, add `supply-chain` to the required checks in the native root manifest. This policy permits two licenses.

```toml
[policy]
required = ["check", "test", "supply-chain"]

[policy.supply-chain]
licenses = ["MIT", "Apache-2.0"]
registries = ["crates-io"]
deny = [{ package = "obsolete", reason = "The team removed this dependency" }]
```

Run `sr audit` to check the policy. Then use `sr check`, `sr build`, `sr test`, or `sr ci --locked` as usual.
Subrosa checks the required policy before it runs a build script or reuses a build result.
SR6020 names the package, the rule, and the fix.
The check uses the sources, versions, features, and dependent packages that the build plan selects.
A package ban or feature restriction can change which version `sr lock` selects. If no permitted version fits, resolution reports the conflict.
A package can satisfy an SPDX `OR` expression with either license. It must satisfy both licenses in an `AND` expression.

For a full lock, set `workspace-duplicates` and `workspace-unused` to check shared dependencies.
Set `patched` to `warn` or `deny` to report an ignored advisory when an available fix satisfies the recorded requirements.
A yanked version cannot supply the fix. Remove the exception after updating.

### Check a binary

1. Obtain a binary that the producer built with [cargo-auditable](https://github.com/rust-secure-code/cargo-auditable).
2. Check the producer’s signature and provenance against the release digest. See [Check an archive by hand](install.md#check-an-archive-by-hand) for Subrosa releases.
3. Run `sr audit --binary path/to/program --format json`. Check the exit status and each `diagnostic` record.

Subrosa accepts little-endian ELF64, 64-bit Mach-O and PE files up to 64 MiB.
It reads one `.dep-v0` section and checks the zlib checksum before decoding up to 8 MiB of JSON.
A finding can include one path through each direct parent. The report marks omissions after 32 parents or 64 packages per path.
A missing or invalid inventory fails with SR6021. A valid inventory gives an SR6021 warning with the SHA-256 digest of the binary.
The warning marks incomplete coverage. The inventory can omit native libraries and cannot prove which objects the linker included.
The `packages` field counts only crates.io entries. The audit skips workspace rules and yanks. Vulnerabilities fail the check.

### Check the final link

Use a protected release job. Keep the original link map and each object until the signing step.
The release check accepts 64-bit ARM and x86 images in the following formats.

| Image | Evidence from the linker |
| --- | --- |
| Mach-O | Ask Apple's linker for a map with `-map`. Keep a separate map for each architecture. |
| Linux ELF | Give LLD `-Map=release.note.map`. Preserve the archive and member names. |
| Windows PE | Give LLD `/lldmap:release.note.map`. Use distinct object paths. |

For Linux, select the exact GNU or musl triple. The ELF header identifies the CPU. Check the runtime dependencies separately.
An executable embedded as bytes has its own link map. Verify its own signed receipt and match the bytes inside the outer executable.
Keep the full package check when link-time optimization combines code from several packages in one object.

A Windows map can omit the archive name. Keep the external check when you cannot identify each member.
An unsupported target or an incomplete inventory stops the check with SR6024.

Keep the release signing key separate from the advisory and audit keys.
A trusted signer must check the origin of the link map, package archives and license declarations.
Subrosa verifies each object digest before signing. It cannot establish who ran the linker.

1. Give the signing process a random Ed25519 seed in `SUBROSA_LINK_SIGNING_KEY`. Use 64 lowercase hexadecimal digits.
2. Run `sr audit --link-verifier ci` there. Give the public verifier to consumers through a trusted channel.
3. Set `link-trust` outside the project on both machines. Separate the verifier, target triple and toolchain SHA-256 digest with spaces.
4. Ask the linker for `release.note.map`. Preserve all its inputs, including the exact archive members.
5. Write `release.note.inventory` from the release records. Use one line per object except the linker itself.
6. Run `sr audit --binary app --sign-link release.note` in the linker’s working directory after the final change to the executable.
7. Distribute the executable, note, map, inventory and any signed call export together. Check the map for private paths before distribution.
8. Run `sr audit --binary app --link-receipt release.note --format json` in the project that sets the license policy.

Use ASCII, a single space between fields and a final LF. Sort by input digest. The inventory accepts 65536 rows and 32 MiB.

```text
<input> <kind> <object> <origin> <package> <version> <archive> <license>
```

Hash the complete map object line without its line ending for `input`.
For LLD, use the first input section line for each path. Omit `<internal>` rows.
Keep the map bytes intact. Apple can write binary data in the symbol column.
Hash the actual object or archive member bytes for `object`. Use the source archive digest for `archive`.
Write all SHA-256 digests as 64 lowercase hexadecimal digits.
Use `rust`, `native` or `system` for `kind`. Give bundled C code its own source and license.
Use padded base64 of UTF-8 for the origin, exact version and SPDX license expression.
SR6024 reports incomplete evidence, including `unknown` inputs and missing fields marked with `-`.
The JSON summary reports the executable digest in `artifact` and the number of map inputs in `link_inputs`.

For a universal Mac binary, sign each architecture against the final combined file.
Use the configured target for `release.note`. Append the other target to name the second receipt, for example `release.note.x86_64-apple-darwin`.
Put the second map at `release.note.x86_64-apple-darwin.map` and add the same target before the inventory and call suffixes.
The verifier checks both receipts with the same key and toolchain digest.

#### Add compiler evidence

The optional `release.note.calls` file holds resolved compiler calls.
Subrosa checks the artifact, target, toolchain, advisory set and retained release units before it uses those calls.
A call from project code counts as direct. A call through a dependency counts as transitive.
Missing compiler support leaves the finding unverified. A function check never removes a package finding.

The Subrosa checkout includes `.github/collect-calls` for a release job without signing credentials.
Use the pinned compiler with its driver libraries. Keep the validated build records in the same store.

1. Build one executable with `sr build --release --target aarch64-apple-darwin`.
2. Run the collector from the project root. Supply absolute paths and a new output directory.

```sh
"$SUBROSA/.github/collect-calls" --sr "$SR" --xtask "$XTASK" --sysroot "$SYSROOT" \
  --target aarch64-apple-darwin --artifact "$APP" --output "$OUT"
```

3. Compare the map with the inventory of the release job. Keep the object files until signing finishes.
4. Give the signing job the map, inventory, executable and call export.

The collector requires one compiler action per unit, unique crate names and an identical executable after compilation.
It cannot collect calls for every release. Keep the package finding when a macro, build script or unsupported linker prevents collection.

### Refresh RustSec in CI

Use the workspace root and a store that the trusted job can write. Later jobs need access to the same evidence.
A refresh in a disposable runner cannot update a developer's local store.
If your policy uses custom databases, [verify the signed set separately](#verify-a-signed-advisory-set).

1. Schedule `sr audit --refresh` daily in a trusted job. Keep its store for later builds.
2. Set `max-snapshot-age = 172800` in `[policy.supply-chain]` to require a refresh within two days.
3. Run `sr audit --offline --format json` with the same store. Check the exit status and the `supply-chain` record.

A refresh reads the current RustSec revision from GitHub over HTTPS. Subrosa verifies the archive before it saves the index and refresh time.
A new finding can fail the audit. The store still keeps the new evidence to protect later builds.
A failed download leaves the previous evidence and refresh time intact.
The age limit measures seconds since the last successful refresh, even when the revision stays the same.
SR6019 stops a required check if the refresh is missing, too old, or in the future.

Without an age limit, the first check uses the release checksum until you refresh the store.
A complete repeat reads the local index without a network request.
For yanks, Subrosa reads the current files of a local registry or reuses stored responses from an online registry.
Use `sr audit --refresh` online to update these responses. A RustSec pin applies only to the advisory archive.
The JSON record gives the archive checksum, stored bytes, and acquisition, parsing, and check times.

For example, a refresh exposed this error on an unchanged lock. This excerpt shows the diagnostic message from the December 11, 2026 snapshot.

```text
package `aws-smithy-json 0.62.5` violates `RUSTSEC-2026-0661`
```

The next offline check stopped before reuse. Update the dependency to a patched version and check the new lock.

For a fixed archive, replace the age limit with a pin. Use a local file or an HTTPS URL.
Set `snapshot = { source = "advisories.tar.gz", sha256 = "<64 lowercase hex digits>", expires = 2027-07-01 }`.
The optional expiry takes effect at midnight UTC. Even `--refresh` keeps the pin. Review the checksum and expiry to replace it.
The detached `--file` check reads no workspace policy. Use `sr audit --refresh --file Cargo.lock` to refresh the store for detached checks.

RustSec publishes most records under CC0. Records adapted from GitHub use CC BY 4.0 and identify their source. [RustSec license](https://github.com/RustSec/advisory-db/blob/9af89d8dc6de67777f9d58b78106c8add835ea2b/LICENSE.txt)

### Verify a signed advisory set

Import preserves HTTPS sources from `advisories.db-urls` and `database.url` in `[policy.supply-chain] advisory-sources`.
SR3006 asks you to review each source. A project cannot approve a key.
Keep your existing checks until the decisions and scope match. Resolve each SR3003 before removing a check.

#### Set up the signing job

1. Use a protected job outside the project. Give only this job a separate Ed25519 signing seed.
2. Set `SUBROSA_ADVISORY_SIGNING_KEY` to its 64 lowercase hexadecimal digits. Keep the seed out of logs.
3. Run `sr audit --advisory-verifier ci` to print the public verifier for publisher `ci`.
4. Distribute the verifier and first trusted sequence through a channel that your team controls.
5. Set the following machine keys on the signing host and each verifier. Replace the example values.

```toml
advisory-trust = "<public verifier> 1 https://team.example/advisories"
advisory-dir = "/absolute/path/to/advisories"
```

List each approved source after the sequence. Use one space between values. Keep the distribution directory outside the project.
Keep the store across runs. The store holds the last accepted sequence for each publisher.

#### Publish the complete set

1. Fetch changed revisions from approved origins in the trusted job. Verify each revision before staging its archive.
2. Save each RustSec database archive as `<sha256>.tar.gz` under `advisory-dir`. Keep previous archives intact.
3. Write a proposal like this one. Replace every placeholder.

```text
subrosa-advisories-v1 ci 1 <observed> <expires>
https://team.example/advisories <revision> <sha256>
```

4. Run `sr audit --publish-advisories proposal` in the signing job. Distribute the archives before `advisories.note`.
5. Run `sr audit --offline --format json` in the project with the required evidence in the store.

Use Unix seconds for both times. Use lowercase hexadecimal digits for each Git revision and SHA-256 digest.
List each approved URL once in ascending byte order. Use ASCII, one space between fields and a final line feed.
The signed note can contain up to 32 sources in 64 KiB. The combined indexes can use up to 64 MiB.

The Subrosa checkout includes a staging command for a protected Unix job.
Set `MIRROR` to a trusted Git mirror. Keep the origin and approved commit outside the project.
Use a separate process for signing. The staging command refuses the signing key.

```sh
"$SUBROSA/.github/stage-advisories" --xtask "$XTASK" --directory "$FEEDS" \
  --publisher ci --sequence 1 --expires "$EXPIRES" --source "$URL" "$COMMIT" "$MIRROR"
```

Repeat `--source` for each approved origin. Add `--fetch` to fetch the approved commits over HTTPS.
The command checks each origin and commit, verifies the Git objects and writes the archives before `proposal-1`.
Give that proposal to the signing job in step 4. The signer checks the staged archive bytes and contents.
A failed archive check leaves the previous publication in place. Increase the sequence each time the body changes.
The verifier checks the signature, sources, times and sequence before reuse.
The `signed_advisories` field identifies the publisher, sequence and SHA-256 digest of the proposal.
RustSec remains independent. A team signature cannot remove a RustSec finding.
The detached `--file` and inventory-only `--binary` checks skip project policy and team sources. A link receipt requires project policy.

To rotate the key, keep the publisher name and set a floor above the last accepted sequence.
Remove the verifier to revoke trust. SR6019 blocks required checks until trusted evidence returns.

### Keep a Cargo Vet audit history

`sr import` detects `supply-chain/config.toml` and sets `cargo-vet = true` in the full-lock policy.
Commit that file, `supply-chain/audits.toml` and `supply-chain/imports.lock` together.
Subrosa reads the original files in place. An export leaves the history, reviewer names, notes and imported decisions unchanged.
Update the imported reviews in the trusted review job. The build checks the locked copies offline.

A delta records a review of the changes from one version to another.
Each required criterion needs a path from an audit or exemption through every delta to the selected version.
A publisher grant needs the matching publisher and publication date. A conflicting violation blocks the check.
An excluded package in a locked import stops the check. Refresh the import lock with Cargo Vet.
The audit reports an exemption separately. Use signed package reviews when you require proof of the reviewer's identity.

### Require signed package reviews

Set `scope = "full-lock"` and `require-reviews = ["deploy"]` in `[policy.supply-chain]`.
Each registry archive then needs a signed review. The machine selects the auditors and the criteria that they can approve.
An exemption or a name in an unsigned file grants no authority.

1. Keep a separate Ed25519 seed in `SUBROSA_REVIEW_SIGNING_KEY` in the trusted review job.
2. Run `sr audit --review-verifier ci` there. Give the public verifier to each consumer over a trusted channel.
3. Review the exact package archive. Record the SHA-256 digest of the supporting evidence.
4. Write the following two lines to `review`. Replace each placeholder. End both lines with LF.

```text
subrosa-audit-v1 ci <observed> <expires>
Y3JhdGVzLWlv cfg-if MS4wLjQ= <archive-sha256> deploy <evidence-sha256>
```

Use positive Unix seconds for both times and 64 lowercase hexadecimal digits for each digest.
The example encodes `crates-io` and `1.0.4` in padded base64. Encode the registry origin and exact version of your package.
Separate up to 64 criteria with commas. Sort them by byte value and remove duplicates.

1. Run `sr audit --sign-review review`. Save standard output as `<archive-sha256>.note` in the distribution directory.
2. Give consumers the directory and the public verifier. Keep the directory outside the project.
3. Set the following machine keys. Replace the path and verifier.

```toml
review-dir = "/absolute/path/to/reviews"
review-trust = "deploy <public verifier>"
```

List up to 32 distinct auditors after the approved criteria. Separate verifiers with spaces.
Run `sr audit --format json`. Each entry of `signed_reviews` identifies the archive, signed note and supporting evidence by digest.
The store keeps a copy of each accepted note. Removing a verifier or note blocks the next required check.

### Review dependency rules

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

`sr import` reads `deny.toml` and `.cargo/audit.toml`. Review each reported key and set an expiry for each imported exception.
Keep a separate check for any rule you still need outside the imported policy.
Import sets `scope = "full-lock"` in `[policy.supply-chain]` when it finds a Cargo policy file.
A hand-written policy defaults to `plans`. Use `full-lock` to include packages outside the selected build plans.
The check reads each native lock and the root `Cargo.lock`. It also reads the separate `Cargo.lock` of an independent cargo-fuzz workspace.
It includes optional packages and packages for other targets.
The default `scope = "plans"` checks the packages in the selected build plans. Feature rules use the features of each selected plan.
Set `graph-features` to include an additional workspace plan for each target.
Use `workspace-default-features` for members and `external-default-features` for dependencies outside the workspace.
Each accepts `allow`, `warn`, or `deny`. A package feature rule can explicitly permit `default` for a reviewed version.

For standard library suggestions, set `std-replacements = "warn"` under `[policy.supply-chain]`.
Subrosa checks direct crates.io dependencies of workspace members in the selected build plans.
Use `std-scope = "transitive"` for dependencies of other packages, or `"all"` for both.
Use `std-rust-version` only as a fallback for a dependent without a minimum Rust version.
Set `std-ignore-rust-version` to `workspace`, `transitive`, or `all` to ignore that minimum for selected dependents.
For example, Rust 1.70 added `std::sync::OnceLock`. Check which parts of `once_cell` your code uses before removing it.
Subrosa ships the replacement list with the executable. Updating the RustSec snapshot changes only advisory data.

The comparison with cargo-deny 0.22.3 covered 39 pinned projects after two separate fuzz lock updates.
The comparison used active exceptions. Subrosa found all the reference package findings and reported additional findings.
Eight full-lock exit codes differed. Keep both Cargo checks in CI while your required rules differ.
Cargo.lock lists dependencies without the features that activated each path. A development dependency can also have an optional runtime path.
A full-lock check can report a license or duplicate on that path. An allowance that cargo-deny calls unused can apply there.
For Agave, cargo-deny needed Cargo metadata with one additional forwarded feature. The package versions and dependency edges were identical.

1. Import the policy. Review each reported input and set an expiry for each waiver.
2. Run both checks against the same lock and advisory snapshot. Inspect the additional full-lock findings.
3. Check the [exported policies](export.md#dependency-policy) with the original tools before changing CI.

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
An ignore without a reason or expiry requires review and stays inactive.

For `.cargo/audit.toml`, check `advisories.ignore`, `target.os`, `target.arch`, `yanked.enabled` and `output.deny`.
A target filter applies to cargo-audit's advisories. It cannot remove an independent cargo-deny finding.
If you specify `[output]`, set `quiet` to `true` or `false`. A missing value stops the Cargo workspace audit with SR3003.
Subrosa keeps the other supported settings when an exception needs review. The exception stays inactive and blocks checked export.
Cargo's output preferences stay in the original file for export. Use `--format json` for Subrosa automation.
Keep cargo-audit for consumers that require its exact JSON or SARIF output.
Set a reason and expiry for each waiver that needs review. CI rejects expired waivers.

### Verify new packages against a witnessed checksum log

Obtain the log URL, its verifier key, and the witness keys from your organization.
A witness signs a checkpoint that states the size and root hash of the log.
A database observation records the crates.io account ID when available. An API observation can also identify the provider, repository, build, and commit.
Missing publisher evidence cannot confirm continuity with an earlier trusted publish.
The quorum is the number of different witness signatures your policy requires.

1. Set `registries.crates-io.log` to `<url> <log-key> <quorum> <witness-key> ...` in the machine configuration.
2. Run `sr lock` to verify each new package version against the configured history.
3. Run `sr lock --locked --offline` to replay the accepted lock from the populated store.

SR7006 reports a missing witness signature, an invalid signature, or inconsistent history. A refusal preserves the previous lock.
If a witness is unavailable, keep the accepted lock and restore access to a checkpoint with the required signatures.
Then run `sr lock` again. [Diagnostic SR7006](reference/codes.md#sr7006-checksum-log-check-failed)

## Incremental state

A build for CI writes no incremental state, because no edit follows it. This applies to each command while the
variable `CI` is `true`. Most CI hosts set it. On a developer host, each command keeps incremental state for each
workspace member, so `sr ci` reuses the results of `sr check` and `sr test`.
Use `sr why rebuild <crate>` after a build to see why its actions ran.

## GitHub Actions

The action installs Subrosa and runs `sr ci` after `actions/checkout`. [GitHub Marketplace](https://github.com/marketplace/actions/subrosa-action) · [Action repository](https://github.com/rebasedinc/subrosa-action)

```yaml
name: subrosa shadow
on:
  push:
    branches: [main]
  pull_request:
permissions:
  contents: read
jobs:
  subrosa-shadow:
    runs-on: ubuntu-24.04
    steps:
      - uses: "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1" # v7.0.1
        with:
          persist-credentials: false
      - uses: "rebasedinc/subrosa-action@f0e5fdc2479449a82ad43b9ba23770af3e0c933f" # v0.1.0
        with:
          run: ci --locked
```

The example pins version 0.1.0 of the action to its full commit. Marketplace also supports `rebasedinc/subrosa-action@v0.1.0`.
The action verifies the signed CLI archive, version, and source revision before installation.

| Input | Default | Value |
| --- | --- | --- |
| `run` | `ci` | The arguments of `sr`, as words separated by spaces. No word is a glob, and a quote groups no words. |
| `version` | `0.1.0` | The version of the release of `sr`, such as `0.1.0`. |
| `remote` | Environment variable `SUBROSA_REMOTE` | The record endpoint and public verifier for signed team builds. [Team store setup](#share-a-protected-branchs-builds) |
| `submit-dependencies` | `false` | When `true`, a push to the default branch submits the dependencies to GitHub. See [Dependency submission](#dependency-submission). |

The action runs `sr` in the root of the checkout, so the root of the project is the root of the repository. It runs
on the hosts of the release: Linux x86_64 and AArch64 with glibc 2.17 or later, such as `ubuntu-24.04`, macOS on Apple
silicon, and Windows x86_64.

With the default repository cache, the action runs these steps.

| Step | What it does |
| --- | --- |
| Install sr | Runs the installer of the commit of the action, which verifies the signed SHA-256 digest and the version. For its default CLI release, it also verifies the source revision. Prints one line. |
| Restore the store | Restores the newest store of the same OS and architecture, of the same `run` when one exists. A failed restore warns, and `sr` starts with an empty store. |
| Run sr | Runs `sr` with the words of `run`. |
| Submit the dependencies | With `submit-dependencies: true`, on a push to the default branch only: submits the snapshot of the locks to GitHub. |
| Collect the store | On a push to the default branch only: `sr store gc --ci`. Prints one line. |
| Save the store | On a push to the default branch only: saves the store with a key for the commit. |

A pull request saves no store. Each entry of a pull request takes the cache quota of the repository, and GitHub then
removes the older stores of the default branch. The key of a store also names the words of `run`, so two jobs of one
commit save two stores.

The check rows have the same format locally and in GitHub Actions. This native project also requires `fmt`.

```console
$ sr ci
check        passed      1ms  1 unit reused
test         passed     33ms  2 units reused · 1 test passed (1 reused from this machine)
fmt          passed    424µs  1 crate root checked
ci           passed     45ms  3 checks
```

In GitHub Actions, an annotation links to its source location when one is available. The log keeps diagnostics
beyond the annotation limit. The job summary lists the checks and diagnostics. Expand **Test output** in the log to see what a
failed test wrote. SR5077 gives the command that runs the test again. SR5003 gives the command that compiles the
failed check again. A check that takes five seconds gives a plain progress line. Later updates show changes
in its completed work.

## Share a protected branch's builds

Set `SUBROSA_REMOTE` to a record endpoint, a space, and the public verifier.
The signing job creates each record once. Each reader verifies its signature and every output before reuse.
A local hit sends no request.

| Storage | Record or blob endpoint | Access |
| --- | --- | --- |
| S3-compatible | `https://BUCKET.s3.REGION.amazonaws.com` | AWS access key, secret, optional session token, and `AWS_REGION` |
| Azure Blob Storage | `azure+https://ACCOUNT.blob.core.windows.net/CONTAINER` | Microsoft Entra access token in `SUBROSA_AZURE_TOKEN` |
| Google Cloud Storage | `gcs+https://storage.googleapis.com/BUCKET` | OAuth access token in `SUBROSA_GCS_TOKEN` |
| Shared directory | `dir:/absolute/path` | Read access for consumers and write access for the signing job |
| OCI registry | `oci+https://HOST/REPOSITORY` in `SUBROSA_REMOTE_BLOBS` | Registry bearer token in `SUBROSA_OCI_TOKEN` |

The default blob endpoint is the record endpoint. To select different storage for outputs, set `SUBROSA_REMOTE_BLOBS` on readers and signers.
An OCI registry stores outputs. Keep signed records in a directory or an object store that supports create-only writes.
The shared filesystem must support atomic hard links. Cloud and registry clients can read public objects anonymously.

1. Generate a 32-byte Ed25519 seed in your secret manager. Store its 64 lowercase hexadecimal digits as `SUBROSA_REMOTE_SIGNING_KEY`.
2. On the signing machine, run `sr store publish --verifier acme-ci` with that secret in the environment. Copy the public output.
3. Set the repository variable `SUBROSA_REMOTE` to your record endpoint, a space, and the public verifier. Use the same setting on developer machines.
4. Give readers permission to get objects and detect missing keys. Give the signing job permission to create objects under `team-v1/acme-ci/`.
5. Run a protected build and a separate signing job. Pin both to the same action commit and CLI version.

The action in this example defaults to Subrosa 0.1.0. Its team builds require macOS Arm64.
For GNU/Linux or Windows, use Subrosa 0.2.0 on each producer and reader. [Manual setup](#share-libraries-from-a-source-build)

```yaml
on: [push, pull_request]
permissions:
  contents: read
env:
  SUBROSA_REMOTE: ${{ vars.SUBROSA_REMOTE }}
jobs:
  build:
    runs-on: macos-15
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
      - uses: rebasedinc/subrosa-action@f0e5fdc2479449a82ad43b9ba23770af3e0c933f # v0.1.0
        with:
          run: build --release
        env:
          AWS_REGION: ${{ vars.AWS_REGION }}
          AWS_ACCESS_KEY_ID: ${{ secrets.TEAM_READ_ACCESS_KEY_ID }}
          AWS_SECRET_ACCESS_KEY: ${{ secrets.TEAM_READ_SECRET_ACCESS_KEY }}
  sign:
    needs: build
    if: github.event_name == 'push' && github.ref_protected && startsWith(github.ref, 'refs/heads/')
    runs-on: ubuntu-latest
    permissions:
      actions: read
      contents: read
    environment: team-signing
    steps:
      - uses: rebasedinc/subrosa-action@f0e5fdc2479449a82ad43b9ba23770af3e0c933f # v0.1.0
        with:
          run: store publish
        env:
          AWS_REGION: ${{ vars.AWS_REGION }}
          AWS_ACCESS_KEY_ID: ${{ secrets.AWS_ACCESS_KEY_ID }}
          AWS_SECRET_ACCESS_KEY: ${{ secrets.AWS_SECRET_ACCESS_KEY }}
          SUBROSA_REMOTE_SIGNING_KEY: ${{ secrets.SUBROSA_REMOTE_SIGNING_KEY }}
```

For a public bucket, omit the two reader credentials. Give a private bucket's build job separate read credentials.
Keep write credentials and the signing seed in the protected `team-signing` environment.
Restrict that environment to the protected branches. The signing job receives the build's files and runs no project command.

### Share libraries from a source build

GitHub Actions can stage and publish libraries only on a push to a protected branch.
Other jobs and developer machines can read signed results.
Use the same 0.2.0 release or [source build](../../README.md#try-it-on-your-cargo-workspace) for each job and reader.

1. Configure `SUBROSA_REMOTE` on each machine.
2. Give the build job read access. Set `SUBROSA_REMOTE_STAGE` to an empty directory outside the checkout.
3. Run `sr build --release`. Transfer the directory to a separate signing job as a private artifact.
4. Give only the signing job the signing key and write access. Set `SUBROSA_REMOTE_STAGE` to its downloaded directory.
5. Run `sr store publish` in the signing job without checking out the project.
6. On a matching host, point `SUBROSA_STORE` at a new empty directory. Run `sr build --release --format json`.

In a matrix, give each build and its signer the same artifact name. Use a distinct name for each build.
The [current action source](https://github.com/rebasedinc/subrosa-action#readme) calls this input `handoff`. The pinned v0.1.0 action lacks this input.

### Check a remote hit

Look for a positive `hits` value in `remote-cache`. The `reused` count also includes local results.
This macOS Arm64 example uses an empty local store and one eligible library. The final two records show the result.

```console
$ sr build --release --format json
{"type":"remote-cache","hits":1,"bytes":3659,"lookup_us":491,"transfer_us":4963,"verify_us":558}
{"type":"build","profile":"release","compiled":0,"reused":1,"failed":[]}
```

Each producer restricts compiler reads to the package snapshot, dependencies, compiler, and system runtime.
Linux producers need Landlock ABI 3 or later. Windows producers use a restricted process token.
On the first eligible miss, a Windows producer makes a private compiler copy for the build. Readers need no copy.
If the host cannot enforce the rule, Subrosa reports SR5080 and keeps the build local.
Each host architecture, runtime, and compiler has a separate cache key.
Eligible workspace and registry libraries can share results. A restored registry library keeps its published path in `file!()`.
The project must lock its compiler. Build scripts, procedural macros, custom compiler flags, and incremental compilations stay local.
A library that needs a file outside its package can still build locally.

Each signed record identifies the output tree, file sizes, and object times.
Subrosa verifies the signature, namespace, tree, and each blob before it uses the result.
A missing blob causes a local compile. An invalid signature or a changed blob fails the build with SR5080.
A lookup can take five seconds. A result's transfers can take thirty seconds.
An unavailable store gives a warning and the build continues locally. Set `SUBROSA_REMOTE_REQUIRED=true` to fail on an outage.
The GitHub action requires the remote store by default. Set `SUBROSA_REMOTE_REQUIRED=false` to permit local fallback in that job.
Protected producers rebuild one in 64 remote hits and compare output trees. Set `SUBROSA_VERIFY_SAMPLE=1/1` to rebuild every remote hit on the producer.

The `remote-cache` record gives retained bytes and microseconds spent on lookup, transfer, and verification.
The next unchanged build uses the local store and sends no request. Run `sr store verify` to check the local store.

## Keep the store in the CI cache

The default GitHub action cache keeps the store. On another CI system, use these steps.

1. Put the store on the volume of the checkout, with the variable `SUBROSA_STORE`. Each final file in `target/` then
   takes no new blocks ([Final files](reference/support.md#final-files-in-target)).
2. Restore the newest store of the same OS and architecture.
3. Run `sr ci`.
4. On a push to the default branch only, run `sr store gc --ci`.
5. On a push to the default branch only, save the store with a new key for the commit.

`sr store gc --ci` keeps each output and record. It removes blobs and sources by their age and the budget, because a
CI cache can fetch them again. A cache never replaces the value of a key, so a key that stays the same keeps the
first store that it saved.

## Shards

Commit the lock before you plan. Keep the plan and records outside the checkout so that they do not change its
inputs. This example uses a workspace with one crate root and `required = ["fmt"]`.

1. Create a temporary directory and write the plan as JSON.

   ```console
   $ ci_dir=$(mktemp -d)
   $ sr --format json ci --plan --shards 2 > "$ci_dir/plan.json"
   ```

2. Run each shard of the plan, and write its record.

   ```console
   $ sr ci --partition 1/2 --plan-file "$ci_dir/plan.json" --record "$ci_dir/record-1.json"
   fmt          passed    105ms  1 crate root checked
   shard 1/1 · 1 ran
   ```

   The plan of this small project holds one shard, so shard 2 holds no item. A shard holds at least the work that pays
   for the start of a CI job, and each test binary whole.

   ```console
   $ sr ci --partition 2/2 --plan-file "$ci_dir/plan.json" --record "$ci_dir/record-2.json"
   shard 2 · no work
   ```

3. Check that the records cover each assignment of the plan.

   ```console
   $ sr ci verify "$ci_dir/plan.json" "$ci_dir/record-1.json" "$ci_dir/record-2.json"
   1 of 1 assignment verified
   ```

4. Weigh the next plan with a record of an earlier run. Each item then weighs the work that it recorded.

   ```console
   $ sr ci --plan --shards 2 --weights "$ci_dir/record-1.json"
   Shard 1 of 1: 1 item · weight 1µs
   Planned ci · 1 item on 1 shard
   ```

In GitHub Actions, one job writes the plan, one job runs each shard with the action, and one job verifies the
records. The jobs of the plan and of the check need `sr` and no store, so they run the installer of
[Install](install.md) in place of the action. Give the installer the version of the release that the action is pinned
to. A job of another release stops with
[SR5036](reference/codes.md#sr5036-a-plan-is-of-another-source-or-release). The record of a shard goes up also when
the shard fails.

```yaml
jobs:
  plan:
    runs-on: ubuntu-24.04
    steps:
      - uses: "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1" # v7.0.1
        with:
          persist-credentials: false
      - run: |
          curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh -s -- 0.1.0
          "$HOME/.local/bin/sr" --format json ci --plan --shards 2 > "$RUNNER_TEMP/plan.json"
      - uses: "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9" # v7.0.2
        with:
          name: plan
          path: ${{ runner.temp }}/plan.json
  shard:
    needs: plan
    strategy:
      fail-fast: false
      matrix:
        shard: [1, 2]
    runs-on: ubuntu-24.04
    steps:
      - uses: "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1" # v7.0.1
        with:
          persist-credentials: false
      - uses: "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333" # v8.0.2
        with:
          name: plan
          path: ${{ runner.temp }}
      - uses: "rebasedinc/subrosa-action@f0e5fdc2479449a82ad43b9ba23770af3e0c933f" # v0.1.0
        with:
          run: ci --partition ${{ matrix.shard }}/2 --plan-file ${{ runner.temp }}/plan.json --record ${{ runner.temp }}/record-${{ matrix.shard }}.json
      - if: ${{ !cancelled() }}
        uses: "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9" # v7.0.2
        with:
          name: record-${{ matrix.shard }}
          path: ${{ runner.temp }}/record-${{ matrix.shard }}.json
  verify:
    needs: shard
    if: ${{ !cancelled() }}
    runs-on: ubuntu-24.04
    steps:
      - uses: "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333" # v8.0.2
        with:
          merge-multiple: true
          path: ${{ runner.temp }}
      - run: |
          curl -fsSL https://github.com/rebasedinc/subrosa/releases/latest/download/install.sh | sh -s -- 0.1.0
          "$HOME/.local/bin/sr" ci verify "$RUNNER_TEMP/plan.json" "$RUNNER_TEMP/record-1.json" "$RUNNER_TEMP/record-2.json"
```

Each shard saves its own store on a push to the default branch, because the words of `run` differ.

## Affected work

`sr build`, `sr check`, `sr test`, and unsharded `sr ci` take `--since <revision>`. Each one then selects only the work that the changes
since that commit can affect. `<revision>...` takes the merge base of the revision and `HEAD`, as a pull request
needs.

In this workspace of two members, the branch changes only `parser`:

```console
$ sr check --since main...
Selected 1 of 2 units since `main...` (sha1:8ae36fd0a2edd3731d982d71a60cb7bb51892ec6)
check        passed    456ms  1 unit compiled
```

Preview the affected units with `sr check --since HEAD --plan`. The preview prints the selection and starts no build action.

When a revision names no commit, the command selects each unit and reports the cause.

Subrosa can omit a compile-fail case that replaces a tracked `trybuild` test on four hosts.
These hosts are macOS ARM64, Linux x64 and ARM64 with glibc, and Windows x64 with MSVC.
The case must have passed with the same test binary, compiler diagnostics, path mappings, and expected file.

1. Run `sr test` once on the base commit.
2. Change only `tests/ui/right.stderr` in a suite with two compile-fail cases, `left` and `right`.
3. Run `sr test --since HEAD`. The output marks `left` as `omitted` and reports the mismatch in `right`.
4. Run `sr test` with a fresh store. Both cases execute. Only `right` fails.

Subrosa checks these inputs before queuing the case. Missing history, an untracked case, or a different test binary requires execution.
If a group uses a shared process, Subrosa preserves that boundary.
Other native tests can read files that Git ignores. Their case records cannot prove that the observer saw every runtime input.
For that reason, `sr test --since HEAD` executes these cases, even with a clean Git diff.
The JSON `comparison` record gives `"widened":"runtime"` when incomplete case coverage causes this decision.

For example, the `settings` case reads an ignored settings file. The `words` case reads a tracked dictionary.
Changing the settings makes `settings` fail and leaves `words` passing. A full run in a fresh store gives the same results.
Changing the dictionary instead makes only `words` fail. Stock Cargo finds the same failure for each edit.

## Verify reuse on a schedule

`sr test` reuses the pass of a test while each input that its trace observed keeps its value. A test can reach an
input that the trace does not see, such as a socket that a system call instruction opens. Then a reused pass can hide
a failure. [Support and limits](reference/support.md) names such inputs.

`sr test --verify-reuse` runs each test whose recorded pass would stand for its run in a fresh process. The fresh run
takes the seed of the pass and no result from the store. Each fresh run that passes keeps the record of its pass.

This output comes from the tests of the crate `semver`:

```console
$ sr test --verify-reuse
Verified 38 reused passes · 0 differed
test         passed    357ms  72 units reused · 38 tests passed
```

When a fresh run fails, the test runs once more. Each difference fails the command with
[SR5076](reference/codes.md#sr5076-a-reused-pass-that-a-fresh-run-did-not-repeat), and the record of the pass grants no
later reuse. When the second run passes, SR5076 names the test as flaky. Otherwise, report the test to Subrosa with
both outputs. SR5076 names each file of the output below `target/<profile>/verify-reuse/`.

A verification costs a run of each test that it verifies. If your team accepts pass reuse on pushes, verify it on a schedule. Give
the job the steps that check out the repository, install `sr`, and restore the store. Then run
`sr test --verify-reuse`. The job verifies only the passes that the restored store holds.

```yaml
on:
  schedule:
    - cron: "17 4 * * 1"
```

## Scheduled dependency updates

The scheduled workflow opens one pull request per package group and one per RustSec advisory.
It reads the native locks and the same verified advisory snapshot as CI.
It runs `sr ci --locked --since` against the scheduled commit before it opens a pull request.
CI applies the required project policy. A failed group leaves other groups free to finish.

A release can migrate a plain root Cargo entry with `sr import --apply-fixes`. The generated workflow pins the reusable workflow to a full commit. If an older CLI generates a call to `rebasedinc/subrosa`, replace its `uses` line with the example below.
For a custom schedule or group policy, follow these steps.

1. Allow GitHub Actions to create pull requests in the repository's Actions settings.
2. Add this workflow to the default branch. Pin the reusable workflow to the full commit of the action release.
3. Remove the Cargo entries from `.github/dependabot.yml`. Keep the entries for other ecosystems.

```yaml
name: Update Rust dependencies
on:
  schedule:
    - cron: '17 5 * * 1'
  workflow_dispatch:
jobs:
  updates:
    permissions:
      actions: read
      contents: write
      pull-requests: write
    uses: rebasedinc/subrosa-action/.github/workflows/dependency-updates.yml@f0e5fdc2479449a82ad43b9ba23770af3e0c933f # v0.1.0
    with:
      groups: '{"serde":["serde","serde_json"]}'
```

Omit `groups` to put ordinary updates in one pull request. Unlisted packages share the `other` group.
An affected package leaves its ordinary group. Its advisory selects the smallest published fix that the project permits.
A fix that violates a version requirement, publisher rule, or minimum publish age cannot open a pull request.
The default minimum publish age is seven days. A run with no changes opens no pull request.

Run `sr update --list` to see each locked package and its advisory IDs.
Use `sr update --advisory <id>` to apply one fix locally. Use `sr update <package>...` to update a group.
The check job has read permission. A separate job publishes the patch that the check job captured before it ran dependency code.

## Dependency submission

GitHub takes the dependencies of a commit as a snapshot, through its
[dependency submission API](https://docs.github.com/en/rest/dependency-graph/dependency-submission#create-a-snapshot-of-dependencies-for-a-repository).
`sr query inventory github` writes the snapshot, with one manifest for each native lock. A manifest holds each locked
package that has a package URL. A member and a path package have none.

To submit the snapshot of each push to the default branch, set the input `submit-dependencies` of the action. The
permission `contents: write` lets the token of the job submit.

```yaml
jobs:
  ci:
    runs-on: ubuntu-24.04
    permissions:
      contents: write
    steps:
      - uses: "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1" # v7.0.1
        with:
          persist-credentials: false
      - uses: "rebasedinc/subrosa-action@f0e5fdc2479449a82ad43b9ba23770af3e0c933f" # v0.1.0
        with:
          submit-dependencies: true
```

The step runs `sr query inventory github --locked` after `sr`, with the store of the job. `--locked` fails the step
when a lock needs a change. In GitHub Actions, the snapshot names the commit, its ref, and the job from the variables
of the run: `GITHUB_SHA`, `GITHUB_REF`, `GITHUB_RUN_ID`, `GITHUB_WORKFLOW`, and `GITHUB_JOB`. GitHub answers a snapshot
that it takes with status 201. For an error status, the step prints the answer of GitHub and fails.

Enable the dependency graph and Dependabot alerts in repository settings.
Open **Security → Dependabot alerts** and check the manifest path on the alert.
On 2026-12-10, GitHub accepted snapshot `133622884` from a private fixture with only native manifests and locks.
Dependabot opened alert #1 for `shlex` 1.1.0 and named `subrosa.lock` as its manifest.
The update publisher opened one pull request for the fix in 1.3.0.
After the merge, a snapshot of the fixed lock closed the alert.
[GitHub advisory for shlex](https://github.com/advisories/GHSA-r7qv-8r2h-pg27)

## Next

- [Agents](agent-workflows.md)
- [Other tools](reference/tools.md)
