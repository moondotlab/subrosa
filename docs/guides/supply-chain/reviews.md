# Verify dependency reviews

Choose the review evidence that each dependency needs before your team builds it.

## Keep a Cargo Vet audit history

`sr import` detects `supply-chain/config.toml` and sets `cargo-vet = true` in the full-lock policy.
Commit that file, `supply-chain/audits.toml` and `supply-chain/imports.lock` together.
Subrosa reads the original files in place. An export leaves the history, reviewer names, notes and imported decisions unchanged.
Update the imported reviews in the trusted review job. The build checks the locked copies offline.

A delta records a review of the changes from one version to another.
Each required criterion needs a path from an audit or exemption through every delta to the selected version.
A publisher grant needs the matching publisher and publication date. A conflicting violation blocks the check.
An excluded package in a locked import stops the check. Refresh the import lock with Cargo Vet.
The audit reports an exemption separately. Use signed package reviews when you require proof of the reviewer's identity.

## Require signed package reviews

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

## Verify new packages against a witnessed checksum log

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
Then run `sr lock` again. [Diagnostic SR7006](../reference/codes.md#sr7006-checksum-log-check-failed)

## Next

- [Set project rules](policy.md)
- [Verify release inputs](releases.md)
