# Verify what a release contains

Check a Rust inventory or verify the exact linked inputs of a release without running the executable.

## Check a binary

1. Obtain a binary that the producer built with [cargo-auditable](https://github.com/rust-secure-code/cargo-auditable).
2. Check the producer's signature and provenance against the release digest. See [Check an archive by hand](../install.md#check-an-archive-by-hand) for Subrosa releases.
3. Run `sr audit --binary path/to/program --format json`. Check the exit status and each `diagnostic` record.

Subrosa accepts little-endian ELF64, 64-bit Mach-O and PE files up to 64 MiB.
It reads one `.dep-v0` section and checks the zlib checksum before decoding up to 8 MiB of JSON.
A finding can include one path through each direct parent. The report marks omissions after 32 parents or 64 packages per path.
A missing or invalid inventory fails with SR6021. A valid inventory gives an SR6021 warning with the SHA-256 digest of the binary.
The warning marks incomplete coverage. The inventory can omit native libraries and cannot prove which objects the linker included.
The `packages` field counts only crates.io entries. The audit skips workspace rules and yanks. Vulnerabilities fail the check.

## Verify a Subrosa release

Use `subrosa-release-links.tar.gz` when the release includes it. The verification checks the executable and its embedded tracers without running them.
Use an independently trusted `sr` that supports `audit --link-receipt`.
Obtain the public verifier and toolchain digest through a trusted channel outside the bundle.

1. [Check the signature and provenance](../install.md#check-an-archive-by-hand) of the platform archive and receipt bundle. Use the same tag for both.
2. Extract both archives into an empty directory. Match your platform checksum against the line in `receipts/sha256.sum`.
3. Use the verified source checkout for that tag. Run `sr audit --refresh` there to check the project policy.
4. Set `target` to the exact release triple. Set `binary` to the extracted executable. Set `receipts` to the extracted `receipts` directory.
5. Set `verifier` to the trusted public verifier and `pin` to the toolchain manifest SHA-256 in lowercase hexadecimal.
6. Run this command from the checkout with Python 3. On Windows, use Git Bash and select `sr.exe`.

```sh
python3 .github/verify-release-links --sr "$(command -v sr)" --binary "$binary" \
  --directory "$receipts/$target" --target "$target" --verifier "$verifier" --toolchain "$pin"
```

Require exit status zero. Check each `supply-chain` record for the artifact digest and input count.
Expect three records for a Linux archive and two for macOS or Windows.
The verifier checks that the executable contains the exact signed tracer bytes.
Keep the workspace audit because link-time optimization can combine several packages in one object.

## Check the final link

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
6. After the final change to the executable, run `sr audit --binary app --sign-link release.note` in the linker's working directory.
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

### Add compiler evidence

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

## Next

- [Require package reviews](reviews.md)
- [Check the workspace](../supply-chain.md)
