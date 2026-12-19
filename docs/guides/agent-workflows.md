# Run Subrosa from a coding agent

Read JSON Lines from `sr` and use its process exit status to decide whether a task succeeded.

## Select the workspace mode

A checkout with only Cargo manifests supports a trial. Run `sr --format json build` or `sr --format json test` there.
The checkout's build scripts and tests still execute. A command that requires a native manifest reports `SR1010`.
Use `sr import --check` for a preview. Apply an import only when the project owner wants the Cargo files rewritten.

## Check dependency policy without running project code

Run `sr audit --format json` at the workspace root. Read each `diagnostic` and check the exit status.
A `supply-chain` record describes the evidence. A later diagnostic can still fail the check.
Use [`--deny-exit-code`](supply-chain/comparison.md#migrate-automation) for cargo-deny exit codes. Read each `SR6020` before decoding the exit status.

| Code | What the agent should do |
| --- | --- |
| `SR3003` | Report the unsupported setting and its file. Keep the existing policy check. |
| `SR6019` | Check the pin and expiry. For missing or stale refresh data, use the [trusted refresh job](supply-chain/advisories.md#refresh-rustsec-in-ci). |
| `SR6020` | Report the package, version, rule and proposed fix. Check the revised lock against the same policy. |
| `SR6021` | Read the severity. An error stops the binary audit. A warning limits coverage to the embedded Rust inventory. |

Use `--file` only when the task requires registry advisories alone. It skips workspace policy and yanks.
This example used a copy of Subrosa's Cargo lock and a store with the December 11, 2026 RustSec index.

```console
$ sr audit --offline --file Cargo.lock --format json
{"type":"supply-chain","snapshot":"7dc458cfadfe71196a4d2fcbf2d8461a7e24a9bc2f4735f4f2a6cc892f357bc7","packages":47,"stored_bytes":169126,"acquisition_us":0,"parse_us":0,"check_us":363}
```

The command exited with status zero. The `snapshot` field identifies the archive by its SHA-256 digest.
The `packages` field counts the 47 registry packages in this lock. Times in microseconds vary by run.
Both `acquisition_us` and `parse_us` were zero because the store already held the index.
See [dependency policy](supply-chain.md) for the scope of each audit.

## Check a Cargo workspace before import

Run `sr --format json ci --locked` from the workspace root with a committed `Cargo.lock`.
Read one JSON object per line from standard output. Each `case` record identifies a test and its outcome.
A successful Cargo trial ends with these two records.

```jsonl
{"type":"obligation","name":"check","status":"passed"}
{"type":"obligation","name":"test","status":"passed"}
```

Use the process exit code for the job result. A lockfile error can end CI before it emits an `obligation` record.
[CI setup and test policy](ci.md#try-ci-on-a-cargo-workspace)

## Import a project

Install the bundled skill from the checkout. This example starts with no root agent instructions.

```console
$ sr --offline --format json skill install
{"type":"skill","path":".agents/skills/subrosa-migrate","instructions":["AGENTS.md"],"status":"installed"}
```

After a successful exit, check the registration in each file listed in `instructions`. Read `SKILL.md` under `path`.
A repeat install reports `unchanged` when the bundle and registrations match.
Ask the agent to assess the repository or migrate the entire project. [Migration skill and Claude Code instructions](migrate.md#use-the-migration-skill)

1. Run `sr import --check` in the Cargo workspace.
2. Read the report. Check each unsupported setting against the way the project uses it.
3. Account for the installer files in the worktree. Run `sr import` and review the manifest and lockfile changes.

[Migrate from Cargo](migrate.md) explains the report.

## Read build and test results

1. Run `sr --format json test` from the workspace. Read one JSON object per line from standard output.
2. Read each `case` record. Use its package, crate, target kind, and name to identify the test.
3. Read the `tests` record for the counts of passed, failed, ignored, filtered, and unstarted tests.
4. Check the process exit code. A build failure can stop the command before any test runs.
5. After an edit, run the same command again. The `build` record gives the counts of compiled and reused actions.

A reused case identifies its origin in `reused.origin`. An executed case has `reused: null`.
Read the `reuse` object for each selected case. Filtered cases have `reuse: null`.

| Field | What it tells you |
| --- | --- |
| `recorded` | The saved evidence, either `pass`, `realtime-clock` or `host-entropy`. The field is `null` without a validated record. |
| `previous` | Whether the previous result qualified, or the first check that prevented reuse. |
| `execution` | Why Subrosa executed the case, or `reused` for a saved pass. |
| `result` | Whether the result qualifies for a future check. Only `eligible` can supply a pass. |
| `input` | The observed path or variable name for a change, when available. Subrosa omits variable values. |
| `verification` | `not-requested`, `excluded`, `not-run`, `unconfirmed`, `matched` or `differed`. |

This `reuse` object comes from a run after the test fixture changed.

```json
{
  "previous": "file-changed",
  "execution": "file-changed",
  "result": "eligible",
  "verification": "not-requested",
  "recorded": "realtime-clock",
  "input": "util/mode"
}
```

The stored trace recorded a clock read. The change to `util/mode` required a process. The new pass can qualify on the next check.
A case with `realtime-clock` in `previous` and `untraced` in `execution` ran without a new trace.
Subrosa checked the inputs of the earlier clock read. It cannot prove a new clock read.

Run `sr --format json why reuse` for the last recorded selection. Each `reuse` record includes the operation, profile, case identity and decision fields.
The final `reuse-summary` record gives the totals. A selector returns just one `reuse` record.
Use `package:`, `crate:`, `kind:` and `test:` terms to resolve an ambiguous name.
Save the original stream if you need decisions from more than one run.
The report has a 64 MiB limit. `SR5082` identifies a missing report or a write failure.
Use the identifiers in the stream. Human descriptions can change.

| Reason identifiers | What to check |
| --- | --- |
| `missing-history`, `invalid-history`, `no-result`, `missing-result`, `invalid-result` | Look for a previous run in this workspace, profile and store. Missing evidence requires execution. |
| `context-changed`, `seed`, `timeout`, `shared-process` | Compare the binary, runner, arguments, seed, timeout and process settings. |
| `file-changed`, `directory-changed`, `metadata-changed`, `program-changed` | Inspect `input`. A program or library can contribute a file input. |
| `variable-changed`, `environment-changed` | The second identifier covers the environment as a whole. It cannot identify one variable. |
| `realtime-clock`, `host-entropy`, `external-socket`, `external-write` | Check the test's sources of time and randomness, connections and output paths. |
| `unobserved-child`, `process-leak`, `incomplete-trace` | Check child processes and the [observation limits](reference/support.md#limits). |
| `input-drift`, `recent-change` | Check concurrent edits. A recent change can affect a parent directory. |
| `observation-error`, `storage-error` | Check whether the input and the store are accessible. |
| `failed`, `flaky` | Check the failure output and the recorded seed. |
| `disabled`, `no-capture`, `coverage`, `draft`, `affected`, `execution-mode`, `verification` | Check the requested execution policy before you change the test. |

The `tests` record reports `selected`, `reused`, `executed` and `executed_by_reason`.
In `executed_by_reason`, `failed` counts cases that ran because the previous run failed.
Use the top-level `failed` count for failures in this run.
Run `sr --format json test --verify-reuse` to compare eligible passes with fresh executions.

| Count | Meaning during verification |
| --- | --- |
| `candidates` | Passes that qualified before execution. |
| `fresh` | Candidates that ran. |
| `verified` | Completed comparisons, equal to `matched` plus `differed`. |
| `unconfirmed` | Candidates with no completed comparison, including candidates that did not start. |
| `excluded` | Selected cases with no eligible pass. |

For zero candidates, inspect `executed_by_reason` and the ignored, omitted and unstarted counts.
Each `SR5076` diagnostic identifies a difference and gives the paths to both outputs.
[How Subrosa checks a pass](concepts/reuse.md#when-a-test-can-reuse-a-pass)

In a trial or a native workspace, run `sr --format json why rebuild <crate>`.
First check `compiled` in the command's `build` record.
A build that starts no action can leave the previous event log in place.
Read `end` in each `rebuild` record to distinguish execution from reuse.
For a build script, use `build-script-build` as the crate name.
When `reason` is `impure`, read `input` for the observation that prevented reuse.
Check the [Rust consumer separately](concepts/reuse.md#check-a-macos-build-script).
Run `sr explain <code>` for a diagnostic such as `SR5018`.

## Report a bug in Subrosa

1. Run `sr --format json report <code>`, with the code of the failure. Read the `report` record.
2. Draft one issue for `rebasedinc/subrosa`: the command, what you expected, what happened, `rustc -V`, and the record
   in a `json` code block.
3. Remove each private path and name from the draft. Show the draft to the developer.
4. After approval, run `gh issue create --repo rebasedinc/subrosa --title <title> --body-file <draft>`.

Put this line in the agent instructions of a project: "For a bug in Subrosa, follow `Report a bug in Subrosa` in the
Subrosa agent guide."

## Run a program

1. Run `sr --format json run` from the workspace. The build records come first. A failed build starts no program.
2. Read each `stdout` and `stderr` record. Each one holds up to 16 KiB of its stream, as UTF-8 in `text` or as
   `base64`. Join the chunks of each stream in order.
3. Read the last record, `exit`. It gives the exit `code` of the program, or its Unix `signal`.

This program writes one line and exits:

```jsonl
{"type":"stdout","text":"Hello, world!\n"}
{"type":"exit","code":0}
```

## Check a candidate edit

1. Run `sr --format json check --edits edits.jsonl` from the workspace.
2. Read the `candidate` record for the base and content digest of each edit and the compiler verdict.
3. Match the result to the edit set that the client still requests.

The command checks a private copy of the workspace. A compile or a build script that reads the saved workspace
outside the copy gives `SR5038`. Give that input a path relative to the project.

`sr test --edits edits.jsonl` also tests the draft. On macOS, it runs the native tests of the draft. A test that writes
a saved file, or a saved file with a hard link, gives `SR5038` and no verdict. On Linux and Windows, a draft runs no
native test and gives `SR5038`. When the developer wants to apply the edit, use a separate worktree with
`sr check --edits edits.jsonl --accept`, then run `sr test` there.

## Next

- [Command reference](reference/commands.md)
- [Diagnostic codes](reference/codes.md)
