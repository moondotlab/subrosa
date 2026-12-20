# sr tool run

Run `sr --format json tool run NAME[@VERSION] --locked [--bin BINARY] --plan` in a trusted native workspace.

1. Match the root `[tools]` requirement, source and binary against `[tool.NAME]` in the lock.
   An explicit version must be exact.
   `--locked` rejects undeclared tools, version mismatches and conflicting declared binaries (`SR6008`). Recheck incomplete locks (`SR6007`).
2. Inspect `tool-plan` with `scope=workspace`, `effect=run` and `package`.
   `version=resolve` and `bin=default` leave choices open. `acquisition` describes policy. A preview cannot prove a cache hit.
3. Replace `--plan` with `-- ARGS...`. Subrosa checks the selection again and runs the verified executable independently of `PATH`.
   Check [child output and exit](run.md). On `SR4006`, inspect the available binaries.
   `--offline` limits acquisition. The child can still use the network.

With an explicit [team verifier](store-publish.md), eligible Apple Silicon tools can use signed builds.
A miss can permit a source build. Stop on signature or digest failure (`SR5080`).

Outside a checkout, use `sr tool run NAME[@VERSION] -- ARGS...` without `--locked`. User policy applies.
For a preview, replace `-- ARGS...` with `--plan`. Check `scope=disposable`, `effect=run`, `package`, `bin` and `acquisition`.

For `NAME@1.2.3`, expect `requirement` to be `=1.2.3` and `version=1.2.3`.
Without a version, expect `requirement=*` and `version=resolve`.
Use [sr install](install-tools.md) to keep a personal executable.
