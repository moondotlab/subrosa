# sr publish

Obtain approval for the exact packages, versions and registry. This command can publish workspace dependencies first.

1. Apply [package selection and verification](package.md). Run `sr --format json publish -p PACKAGE --registry REGISTRY`.
   `--package` also selects a package. `--no-verify` skips the build and still sends archives.
2. Use a credential provider or protected environment. `CARGO_REGISTRY_TOKEN` (crates.io) or `CARGO_REGISTRIES_<NAME>_TOKEN` overrides the provider.
   Uppercase the registry name and replace hyphens with underscores. `--token` overrides both and exposes the token in arguments.
3. Match each `publish` record to the approved `name`, `version`, `registry` and `package.sha256`.
   Inspect `warnings` and diagnostics even on exit 0. Keep each outcome on partial failure.

| Signal | Action |
| --- | --- |
| `outcome=published` | Check `indexed` (microseconds). Null or `SR7012` requires index confirmation before dependent releases. |
| `outcome=present` | The index already lists matching bytes. Null `indexed` is normal. |
| `unknown` or `SR7011` | Stop automated retries. Check the index. An authorized unchanged retry checks it before sending. |
| `SR7009` | Different bytes already exist. Stop and review the version. |
| `SR7005`, `SR7008`, `SR7010` | Resolve credentials, missing registry API or explicit refusal before retrying. |
| `SR7015` | Report failed token revocation. Seek revocation and review activity. |

Require exit 0 and confirmation for every package. `publish-wait` defaults to `60s`. `0s` disables waiting.
A [yank](yank.md) cannot replace published bytes.
