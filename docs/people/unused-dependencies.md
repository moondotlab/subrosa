# Check for unused dependencies

See which dependencies you can remove and where you need more evidence.

1. In a native workspace, read the existing results for your package. Replace `welcome` with its name.

   ```sh
   sr query invariants -p welcome
   ```

2. If the report says `unverified`, run `sr check --locked --all-contexts`.
   Subrosa checks the feature combinations that the project declares. Repeat the query even if Subrosa reports a violation.
3. Before you edit the manifest, review each finding. A test, documentation example or feature can still need the dependency.

| Finding | Decision |
| --- | --- |
| `SR4016` | Evidence is missing. Check the listed targets or contexts before removing anything. |
| `SR4017` | Review the proposed removal or move to `[test-deps]`. |
| `SR4019` | No required context enables this private feature. Decide whether to test it or remove it. |

If a feature lacks coverage, review the package's `[policy]` table.
Set `features = "each"` to check individual features. Repeat the check before you decide what to remove.

Review `sr fix` separately. It can change the manifest, lock and policy.
After an edit, check the affected feature combinations and run the package tests.

## Check public visibility

Set `unreachable_pub = "warn"` under `[lints]`. Repeat the checks.
`SR4024` identifies a public item that other crates cannot reach. You still decide which reachable items belong in the API.

[Trace a dependency](trace-a-dependency.md) · [Change a dependency](change-a-dependency.md)
