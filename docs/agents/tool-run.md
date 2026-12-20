# sr tool run

Execute a trusted host tool with `sr --format json tool run NAME --locked -- ARGS...`.

1. Verify `NAME` in root `[tools]` and its `[tool.NAME]` record in `subrosa.lock`.
   An undeclared name can trigger a separate resolution, even with `--locked`. Stop if the task requires a project pin.
2. Select `NAME@VERSION` for an exact version. `--bin NAME` chooses the executable.
   A path tool needs a Cargo package. Its source can change without a version change.
   `version-from` requires exactly one locked library of that name.
3. The tool builds separately in the host release profile. Arguments after `--` go to the tool.
   Check [program output and exit status](run.md). Treat the tool's writes and network access as separate effects.

On `SR6008`, inspect the declaration, requested version and [lock](lock.md). On `SR4006`, check the binary name.
