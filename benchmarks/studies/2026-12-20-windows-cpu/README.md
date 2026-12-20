# Windows CPU time after the first edit

The 19% increase in first-edit CPU time did not repeat on Windows x64.
Across 12 pairs, the candidate used less CPU than the base 7 times and more 5 times.
Differences ranged from -343.75 to +156.25 ms. The paired median changed by -8.6%. Total CPU across these edits changed by -6.3%.
None of the four median CPU changes against the base exceeded the lab’s 10% tie band.

The [original five trials](../2026-12-20/README.md#individual-commands) put the base second every time. The candidate used 250 ms more CPU in the median pair.
We rotated the order to check whether the result depended on position.

## Timed builds of ripgrep

The cold build starts with prepared sources and empty outputs. The three tool columns give medians.
The final columns give the median difference and median percentage change within pairs.
Positive changes mean that the candidate used more than the base. Job CPU includes work across threads. Elapsed time measures the developer's wait.

| Measure | Trials | Cargo | Base | Candidate | Difference | Change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Cold build CPU, ms | 12 | 38,726.56 | 40,984.38 | 41,140.62 | +296.88 | +0.7% |
| Second build CPU, ms | 12 | 39,171.88 | 2,351.56 | 2,367.19 | +46.88 | +2.0% |
| First edit CPU, ms | 12 | 1,406.25 | 1,578.12 | 1,445.31 | -132.81 | -8.6% |
| Next edit CPU, ms | 12 | 1,398.44 | 1,390.62 | 1,445.31 | +39.06 | +2.8% |
| First edit elapsed, ms | 12 | 1,360.10 | 1,197.28 | 1,211.56 | +3.15 | +0.3% |
| First edit peak, MiB | 12 | 213.75 | 208.31 | 208.40 | +0.09 | +0.0% |

Each block covered all six orders. First-edit CPU changed by -2.8% in the first block and -10.7% in the reverse block.
With the base second, the candidate used more CPU in 2 of 4 pairs.
This comparison does not isolate the cause of the original increase.

Against Cargo, the candidate finished the first edit earlier in 12 of 12 pairs. The paired median saving was 151.74 ms (11.1%).
The paired CPU change was +62.50 ms (+4.2%).
CPU exceeded the [110% target](../../../benches/README.md#resource-targets) in 3 pairs against Cargo and 2 against the base.

The candidate used 6.4% more CPU than Cargo for a cold build and 94.0% less for the second build in the median pair.
For the next edit it used 5.9% more. It exceeded the CPU target in five of those 12 pairs.

Both Subrosa releases showed the same transfer pattern. Median first-edit reads fell from 75.70 to 26.59 MB.
Writes fell from 73.82 to 24.71 MB. Cargo read 5.53 MB and wrote 24.05 MB in the second block.
The candidate exceeded the read target in 12 pairs against Cargo and the write target in 6.

The difference of 49.11 MB each way matches the [earlier observation](../2026-12-20/windows-order.csv).
Both blocks switched releases. Separate profiling between blocks could affect the lifetime of the [helper copy](../../../src/sys/rt/machine/windows.rs).
Job transfers include other I/O. We lack file events that prove the cause. We subtracted nothing.

## Where the CPU went

We profiled six additional pairs. The first edit used between 375 ms less and 250 ms more job CPU on the candidate.
In the same pairs, counted cycles changed by less than 0.8% in either direction. The median paired change was +0.01%.
These counters measure different quantities. We cannot infer the cause of every CPU time difference.

The Subrosa parent accounted for a median 6.7% of observed cycles across 12 profiled first edits.
Its reported CPU time rose in five of six profiles. The paired median rose 31.25 ms, two steps of the CPU counter.
Its cycle count fell 0.35% in the median pair. Treat the parent time increase as unresolved.

We identified the compiler and linker in four first edits.
The median cycle shares were 54.2% for `rustc`, 37.4% for `rust-lld` and 6.6% for Subrosa.
In trial 15 the candidate used 375 ms less job CPU.
Compiler CPU fell 109.375 ms and linker CPU fell 218.75 ms. Total observed cycles fell only 0.28%.

## Release decision

Keep the patch that avoids unchanged lock writes. These measurements support neither a rollback nor a Windows CPU speed claim.
Compiler and linker work dominate this edit. The parent time and excess transfers still need investigation before claiming resource parity.

## Reproduce the comparison

Use the [original protocol](../2026-12-20/protocol.md) to reconstruct the measured releases and prepare the native lab.
[Machine and build identities](machine.json) include the executable, sampler, source and compiler digests.
We used one Windows Server x64 host with eight virtual CPUs, 16 GiB of RAM and eight build jobs.
Both release executables matched the earlier executables byte for byte. The new sampler came from the same source revision but had a different digest.
All tools in this run shared one sampler. We kept the two studies separate.
We checked all 118 earlier Windows comparisons against the native logs. CPU, elapsed time, peak memory and transfers matched.

1. Preview the native work on the Windows host.

```sh
cargo xtask lab run ripgrep build,tree-2,tree-edit,tree-edit-again windows-x64 --local --plan
```

2. Use the saved driver from `e7b5c2ae7a267d7e741bf4b4701fd4cd5fa08ed7` for both builds.
   The candidate is `d54e994f2cbd122ceb8c2283f04989b8b96e27d1`. Keep later editor and installation changes outside this comparison.
3. Call `Project.prepare` once. Give each tool a fresh source cache copy and private outputs for each trial.
4. Use `Project.run_arm` for each phase in plan order. Run all three arms in a phase before starting the next phase.
   Keep the same order through the four phases. Each tool keeps its checkouts until the end of the trial.
5. The order uses C for Cargo, B for the base and N for the candidate. Run the six orders below, then reverse the list for trials 6 to 11.
   Preserve the original edit labels with the four step numbers below.
6. Keep the lab's locked, offline builds, diagnostic comparison, lock checks and executable probes. Reject the whole comparison on disagreement.

To replay the timed sequence, use the [individual command example](../2026-12-20/protocol.md#time-a-session-directly).
Use only `('build,tree-2,tree-edit,tree-edit-again',12)`. Load the [study driver](../2026-12-20/repeats.py) in the clean base checkout.
Replace the order selection in a private copy. Insert this code inside the loop over trials.

```python
orders = ["cbn", "nbc", "bnc", "cnb", "ncb", "bcn"]
arms = {"c": "cargo", "b": "base", "n": "next"}
order = [arms[k] for k in (orders + orders[::-1])[trial]]
```

In the nonce expression, replace `list(steps).index(step["comparison"])` with `[0, 4, 5, 6][phases.index(phase)]`.

[Samples](samples.csv) use nanoseconds and bytes. The `arm` column uses `next` for the candidate.
Only rows with `kind=timed` enter the [summary](summary.csv). Each ratio divides the candidate by the reference.
The paired difference subtracts the reference from the candidate within each trial.
`median_ratio` gives the median of those paired ratios. `total_ratio` divides the two sums. Empty fields mean unavailable.

The timed runs use job CPU accounting, peak committed job memory and job transfers. The lab did not report the filesystem type.
For each metric, `n` counts complete pairs. The `missing` column counts incomplete pairs. Some short commands had no workspace peak sample.
For resource targets, `over` counts increases above 10% and includes increases from zero. The `from_zero` column also counts those increases separately.
Elapsed time and storage growth have no resource target. We omit ratios for a nonpositive reference.

## Process profiles

Run profiles between the two timed blocks. Keep the same build preparation.
For each edit, start the same build command in its worktree. Attach a private Windows Job Object immediately after process creation.
Sample its process list at intervals of about 4 ms. Hold a query handle to each observed process through command exit.

Read the [job totals](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_accounting_information) and each process's [CPU time](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes).
Record [processor cycles](https://learn.microsoft.com/en-us/windows/win32/api/realtimeapiset/nf-realtimeapiset-queryprocesscycletime) separately. Keep cycles in their original units.
Compare the number of captured handles with the job's total process count. Compare the sum of process CPU times with the job total.

Trials 12 and 13 used CBN and NBC. Trials 14 through 17 used BN, NB, NB and BN.
All first edits and follow-up edits rebuilt only `rg`. Each Subrosa build of the edit reused 62 units.
Each profiled Subrosa edit had five processes. The profiler captured all five handles. One helper was still active when the parent exited.
The sum of process times differed from the job total by at most one observed 15.625 ms step. Later helper costs are outside the measurement.

[Process records](processes.csv) identify the parent from the command. Windows did not return names for children that had already exited.
In trials 14 and 15 a second observer recorded live names for `sr.exe`, `rustc.exe` and `rust-lld.exe`.
It sampled the Windows process list about every 14 ms during edits and kept query handles until the processes exited.
We joined each [live observation](live.csv) by trial, phase and exact final cycle count. Each of the 24 keys matched once.
We left other unknown names unresolved. This observer stopped before the second timed block.

After the timed runs, trial 18 repeated the sequence in BN order with `--trace` on both edits.
The [trace spans](trace.csv) show one compiler launch and 36 queries for each first edit.
Compiler time, including linking, took 1,001.29 ms on the base and 1,001.48 ms on the candidate.
These elapsed times overlap other spans. Keep them separate from CPU totals.
