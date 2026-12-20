# sr tool run

Use `sr --format json tool run NAME --locked --plan` in a trusted 0.4.0 workspace.
Check `tool-plan.scope`, `package`, `version`, `bin`, `effect` and `acquisition`. The actual run verifies the selection again.

1. Check root `[tools]` and the matching `[tool.NAME]` lock section. `NAME@VERSION` must match the selected version.
   `version-from` requires one locked version. A path source can change without a version change.
2. Use `sr tool run NAME --locked -- ARGS...`. Check [program output and exit status](run.md).
   On `SR6008`, review the declaration and [lock](lock.md). On `SR4006`, check the binary.
3. A missing trusted result can permit a source build. Stop on `SR5080` for a rejected signed result.
   `--offline` restricts Subrosa's acquisition. The child can still write files or use the network.

Outside a project, use `sr tool run NAME@VERSION -- ARGS...` for a disposable run.
This uses user policy without publishing an executable. Use [sr install](install-tools.md) for a personal copy.
On 0.3.0, reject undeclared tools yourself before invoking `--locked`.
