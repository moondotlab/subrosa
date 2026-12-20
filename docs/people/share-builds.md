# Share library builds between jobs

A team store lets a fresh job reuse a verified Rust library. The signing job decides which builds other jobs can trust.

1. In the signing environment, set `SUBROSA_REMOTE_SIGNING_KEY` from a private secret. Run `sr store publish --verifier ci`.
   Keep the seed in that job. Give other jobs only the public verifier.
2. Set `SUBROSA_REMOTE` to the storage endpoint, a space and the verifier.
   For a shared directory, the endpoint looks like `dir:/mnt/team`.
3. On a protected branch push, use the [Subrosa action](run-ci.md) with `run: build --release --locked`.
   Set a distinct `handoff` label for each producer.
4. After that job succeeds, run the same action in a separate signing job without checking out the project.
   Use `run: store publish`, the same label and [`actions: read`](https://docs.github.com/en/rest/actions/artifacts) to retrieve the files.
   Keep write credentials and the seed out of builds and [pull requests](https://docs.github.com/en/actions/reference/security/secure-use).
5. Build the same revision with an empty local store. Use `sr --format json build --release --locked`.
   Look for `remote-cache` with positive `hits`. Zero published records means the signer shared nothing.

The producer needs a locked compiler. Linux producers also need Landlock ABI 3 or later to restrict file access.
The store shares eligible native libraries. Binaries and test passes stay separate.
To run compiled tests on another host, [build a test bundle](test-bundle.md).
