# Keep advisory checks current

Set a freshness limit and make updated RustSec evidence available to developers and CI.

## Refresh RustSec in CI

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

## Verify a signed advisory set

Import preserves HTTPS sources from `advisories.db-urls` and `database.url` in `[policy.supply-chain] advisory-sources`.
SR3006 asks you to review each source. A project cannot approve a key.
Keep a check for each required rule or source that Subrosa cannot verify.
Resolve each SR3003 and [explain changed decisions](comparison.md#migrate-automation) before removing a check.

### Set up the signing job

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

### Publish the complete set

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

## Next

- [Resolve a finding](../supply-chain.md#resolve-a-finding)
- [Set project rules](policy.md)
- [Schedule dependency updates](../ci.md#scheduled-dependency-updates)
