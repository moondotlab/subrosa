# Subrosa and Cargo on December 20, 2026

Subrosa finished the ripgrep session faster than Cargo on both Linux hosts. The base already had that advantage.
The patch eliminated 30 redundant lock replacements in 30 unchanged tool updates. We found no clear improvement in session time.

**Keep the lock and query changes. Hold a general speed or efficiency claim.**
Cargo still won the first direct edit on Linux x64. Windows read transfers remain high.

We compared Cargo, Subrosa `e7b5c2ae7a267d7e741bf4b4701fd4cd5fa08ed7` and Subrosa `d54e994f2cbd122ceb8c2283f04989b8b96e27d1`.
The [protocol](protocol.md) reconstructs the candidate from the integrated patch `dc45f453b0341fe50fd1502f6235b2082fef6c07`.
We kept concurrent changes to the editor, documentation and tools out of the comparison.

## From worktree creation to a passing test

The clock includes creation of the new Git worktree. The original checkout already had a build, check and test.
Each arm produced the error at `crates/core/main.rs:498:1` and passed `feature::f1_sjis`.
The full session includes a follow-up edit, undo, redo and two switches between commits.
The arm names in the data are `cargo`, `base` and `next`. The last name identifies the candidate.

Each cell gives a median. The last two columns give medians of differences and ratios within each trial.
A positive difference means that the candidate took more time or space than the base. Treat single observations as exploratory.

| Linux Arm64 session | Trials | Cargo | Base | Candidate | Δ vs base | Cargo ÷ candidate |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First error, ms | 5 | 8,140.78 | 182.62 | 180.73 | -2.07 | 45.10× |
| Verified test, ms | 5 | 14,151.29 | 1,037.12 | 1,042.32 | -0.88 | 13.59× |
| Full session, ms | 5 | 19,572.87 | 2,709.85 | 2,725.61 | +14.69 | 7.18× |
| CPU, ms | 5 | 48,574.66 | 3,250.21 | 3,248.55 | +8.79 | 14.94× |
| Peak memory, MiB | 5 | 776.78 | 336.13 | 335.66 | -0.46 | 2.34× |
| Growth, MiB | 5 | 295.85 | 138.93 | 138.93 | +0.00 | 2.13× |

| Linux x64 session | Trials | Cargo | Base | Candidate | Δ vs base | Cargo ÷ candidate |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First error, ms | 5 | 7,971.31 | 171.49 | 174.68 | -0.08 | 45.79× |
| Verified test, ms | 5 | 12,693.79 | 955.69 | 961.48 | +9.72 | 13.19× |
| Full session, ms | 5 | 14,959.01 | 2,497.10 | 2,508.97 | +17.56 | 5.98× |
| CPU, ms | 5 | 48,869.66 | 3,297.18 | 3,279.33 | -18.64 | 14.88× |
| Peak memory, MiB | 5 | 720.97 | 311.93 | 312.52 | +0.43 | 2.31× |
| Growth, MiB | 5 | 297.09 | 137.93 | 137.94 | +0.02 | 2.15× |

The Arm64 median paired session increase was 14.69 ms. Two of five candidate sessions finished earlier.
Branch preparation alone added a median 5.55 ms. That phase runs Git and edits files outside Subrosa.
The candidate reached verified success 0.88 ms earlier in the median pair. This difference falls inside the noise band.

On Arm64, the session added 139 MiB against Cargo's 296 MiB. It wrote 208 MB against Cargo's 146 MB and missed the write target.

On x64, the candidate added a paired median 17.56 ms to the session and saved 18.64 ms of CPU.
The second build took longer in all five sessions. Its paired median rose 4.06 ms while CPU fell 0.48 ms.

Undo and redo took 0.99 and 0.84 ms longer. Both releases reused all 63 units at each step.
Redo CPU rose in all five pairs by a median 0.77 ms. The standalone second build moved in the opposite direction.
We cannot attribute the extra time to a compilation. The candidate wrote 213 MB against Cargo's 139 MB.

| Last builder exit, ms | Trials | Cargo | Base | Candidate | Δ vs base | Cargo ÷ candidate |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Linux Arm64, 1 + editor | 1 | 7,413.74 | 582.19 | 571.03 | -11.16 | 12.98× |
| Linux Arm64, 2 + editor | 1 | 12,271.46 | 634.57 | 645.47 | +10.90 | 19.01× |
| Linux Arm64, 8 + editor | 1 | 27,332.93 | 1,043.95 | 1,188.09 | +144.13 | 23.01× |
| Linux x64, 8 + editor | 5 | 31,983.14 | 1,381.43 | 1,376.04 | +0.40 | 23.25× |

In five Linux x64 trials, eight builders and an editor used 1.55 GB of peak memory on the candidate.
The base used 1.63 GB and Cargo used 2.81 GB. The paired median last exit changed by 0.40 ms.
The candidate grew by 3.28 MB less than the base in the median pair. It used 64 ms more CPU.

The host budget ended before the one-builder and two-builder x64 trials. The editor ran a check in each trial. On Arm64, eight builders used 1.82 GB of peak memory with the editor.
Cargo used 4.48 GB. The last candidate builder took 144 ms longer than the last base builder.

All nine Subrosa clients on Arm64 rebuilt the Git-sensitive script and `rg` for distinct edits. [Client times](clients.csv) include readiness, exit and rebuilt units.

## Individual commands

| ripgrep, ms | Trials | Cargo | Base | Candidate | Δ vs base | Cargo ÷ candidate |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Linux x64 build | 6 | 5,509.99 | 5,608.69 | 5,609.02 | +12.31 | 0.98× |
| Linux x64 check | 5 | 2,944.30 | 2,805.40 | 2,885.89 | +92.18 | 1.02× |
| Linux x64 second build | 5 | 5,503.38 | 70.60 | 63.88 | -3.44 | 86.78× |
| Linux x64 first edit | 5 | 423.69 | 469.95 | 465.78 | -5.59 | 0.91× |
| Linux x64 next edit | 5 | 435.76 | 449.04 | 450.77 | +0.48 | 0.96× |
| Linux x64 settled build | 30 | 53.65 | 13.95 | 13.65 | -1.10 | 3.87× |
| Linux Arm64 build | 6 | 5,862.69 | 5,297.19 | 5,251.09 | -43.90 | 1.11× |
| Linux Arm64 check | 5 | 2,808.65 | 2,666.94 | 2,669.84 | +13.23 | 1.04× |
| Linux Arm64 second build | 5 | 5,805.78 | 65.10 | 65.33 | -0.28 | 88.41× |
| Linux Arm64 first edit | 5 | 1,072.45 | 513.80 | 516.18 | +4.02 | 2.09× |
| Linux Arm64 next edit | 5 | 1,053.63 | 494.73 | 488.91 | -4.80 | 2.16× |
| Linux Arm64 settled build | 30 | 50.97 | 13.52 | 13.62 | +0.14 | 3.78× |
| Windows x64 build | 6 | 10,992.22 | 11,381.64 | 11,378.12 | +8.45 | 0.97× |
| Windows x64 check | 5 | 6,127.47 | 6,326.10 | 6,292.38 | -53.83 | 0.97× |
| Windows x64 second build | 5 | 9,861.22 | 2,405.34 | 2,383.82 | -24.29 | 4.10× |
| Windows x64 first edit | 5 | 1,336.39 | 1,205.81 | 1,197.07 | -17.81 | 1.12× |
| Windows x64 next edit | 5 | 1,331.19 | 1,206.03 | 1,211.66 | -5.64 | 1.09× |
| Windows x64 settled build | 30 | 134.40 | 19.34 | 19.22 | -0.17 | 6.96× |

The first edit after the second build differs from the first successful build after a failed check.
The direct edit compiled only `rg`. Subrosa reused 61 or 62 units, depending on the host. On the Mac, `rustc` took 5.56 of 6.09 seconds in a separate trace.

The [rebuild report](rebuild.csv) named the changed source for the direct edit. The deep edit invalidated `grep` and then `rg`.
Each candidate deep edit compiled two units across all three remote hosts. The second build reran the Git-sensitive build script on Linux.
On Windows, it also rebuilt `grep-searcher`, `grep-printer`, `grep` and `rg`. The patch keeps that observation and private writable compiler state.

It leaves compiler and linker settings intact. The trace includes link time in compiler time.
The Mac trace identifies compilation as the largest cost in this edit. It does not separate linker time or prove the same split on other hosts.

The ripgrep and Tokio runs used nightly. We lack a comparable stable edit run or an isolated procedural macro workload.

On Linux x64, four of five cold checks took longer than the base. The paired median rose 92 ms.
CPU increased 0.16% and peak memory fell 2.62%. A warm check added 0.89 ms while CPU fell 1.28%.
The Arm64 warm check moved in the other direction. The data do not isolate a common cause.

The warm Linux x64 and Windows tests each reused one result. Each cold test ran and passed. Each edited session ran the test again.

On Windows, the median cold check transferred 323.9 MB of reads against 20.1 MB for Cargo.
These counters include other I/O. The [separate profile](windows.csv) measured the parent process and counted digest queries.
Both releases requested digests over 130.4 MB of distinct files, including 43.3 MB for `libucrt.lib`.
Each trace showed 53 compiler launches and 11 build script launches. The additional transfer volume remains partly unattributed.

We kept input verification intact. The Windows guest now probes executable bit support before checking the Unix archive for changes.

The [run order](windows-order.csv) showed a consistent difference. Across both releases, four cold checks repeated the same executable.
They read 274.79 MB and wrote 61.46 MB at the median. Six checks after a switch read 323.90 MB and wrote 110.56 MB.
Single-package updates also transferred about 49.11 MB more each way after a switch.

The Windows [helper](../../../src/sys/rt/machine/windows.rs) copies its executable and removes inactive copies.
That behavior fits the difference. We lack a system call trace and did not subtract these bytes.

The first Windows edit used more CPU in all five pairs against the base. The paired median rose 250 ms or 19%.
The paired median elapsed time fell 17.81 ms. Both releases rebuilt only `rg`.
Median read and write transfers differed by less than 130 bytes each. Both grew by 36,511,744 bytes.

The next edit added 15.63 ms of CPU. So did lock validation. The [Windows job counter](../../../src/sys/process/windows.rs) advanced in 15.625 ms steps.
Both Linux hosts saw lower first-edit CPU in the median pair. We have no explanation for the Windows increase.

The Windows update of `unicode-ident` to `1.0.26` took 274 ms for Cargo, 513 ms for the base and 519 ms for the candidate.
The candidate lost four of five pairs against the base. The median increase was 46.56 ms. Order and timing varied.
On Linux x64 the respective medians were 66, 69 and 65 ms.

Only Linux x64 completed a release build. The candidate took 12.00 s against Cargo's 11.83 s in one trial.
The other remote hosts exhausted the time reserved for new sequences. Linux Arm64 also lacks separate cold test and documentation trials.

## Work removed

- The query engine decoded saved keys when no prefix needed removal. It also traversed dependencies when every record already qualified.
  The patch skips those passes. For [1,351 saved records](state.csv), the existing bit set needs 176 bytes. The old vector needed 1,351 bytes.
  These sizes describe only the heap allocation for the visited set.
- An offline tool update replaced an unchanged 15,226-byte lock. The patch skips staging and rechecks the base under the workspace lock.
  A conflict still undoes earlier writes. The regression test failed on the original file identity and passed after the fix.
  Both releases produced identical lock and executable bytes. The paired median update fell 1.92 ms in 30 trials.

  CPU fell 1.03 ms. The Mac still recorded a median 4,096 bytes written for both. File identity gives direct evidence of the avoided replacements.

Both releases made 139 resolver requests and 566 decisions per [offline update](resolve.csv).
The [trace](tool-trace.csv) showed 65 distinct index paths. Both releases kept three `SR6002` warnings.
The candidate spent a median 47.90 ms fetching cached metadata, 2.28 ms solving and 0.78 ms validating.

A fresh resolution agreed on tools but changed 10 application package keys. We excluded this comparison.
Parsing and comparing both locks separately took 4.36 ms once. See the [graph differences](graphs.csv).

Prepared tool runs, installs and legacy link requests launched no compiler and made no registry request in separate offline traces.
They kept artifact and link identities. The legacy install still wrote its temporary lock owner record.

Direct `rustfilt --version` took 3.96 ms. The candidate launcher with the same program took 14.29 ms.
Across the first 30 pairs, legacy link CPU time rose 5.52%. We reversed the starting order for [30 more pairs](confirmation.csv).
CPU time then fell 1.30% and elapsed time fell 0.88%. The first increase did not repeat.

A first switch between releases in one store rebuilt one unit. We prepared independent stores before timing hits.
The [history control](scale.csv) added 16 unrelated worktrees to one store. Both traces still showed 61 metadata probes for the original check.

## Storage and installation

The first direct edit grew the candidate directory by about 35 MiB on all three remote hosts.
Cargo shrank by about 1 MiB. The candidate still ended that command smaller on all three hosts.

Each release executed 400 tests in 100 cycles. Both stores grew 55.8 MiB.
Candidate output storage rose from 17.26 to 72.58 MiB. Incremental storage stayed near 11.2 MiB.

Pinned bytes stayed near 125.84 MiB from cycle 75 to cycle 100. Reclaimable storage grew from 29.75 to 39.12 MiB.
The store continued to grow by about 0.38 MiB per cycle. Normal collection under budget removed nothing.

With a 148 MiB budget, collection overlapped a live test and reclaimed 47.18 MiB. The store retained 118.20 MiB.
Verification and a subsequent test passed. The base retained 115.36 MiB after pressure. The two collections kept different numbers of trees.

The [collection records](collection.csv) include the overlap duration. The lab counts hard links and fully shared APFS clones once. Separate counts for fallback copies were unavailable.

For `rustfilt 0.2.2`, the candidate took 8.60 s to install and 6.91 ms to reinstall offline.
Default Cargo took 12.37 s and 98.72 ms. Cargo with a persistent target took 7.64 s and 74.75 ms.
The executables used 996,336 and 1,012,848 bytes respectively for Subrosa and Cargo. These figures describe one trial on a busy Mac.

We excluded the downgrade and mixed requests. Cargo selected `libc 0.2.192` and Subrosa kept `0.2.191`.
One of the two mixed requests on the base stopped with `SR5013`. Both finished on the candidate in one schedule.
This does not establish a fix. For all three tools, the two Subrosa releases produced identical executable digests at the initial version.

We excluded `ripgrep` and `bat` from speed comparisons. Subrosa's graph lacked 5 Cargo package versions for ripgrep and 139 for bat.
We stopped those comparisons after the same-version trials. The base refused an unlocked `cargo-nextest` install after 244.46 s.
The package required its published lock. We retained that check.

Both releases compiled once per glibc floor and reused the matching result on return.
The fixture used `x86_64-unknown-linux-gnu.2.17`, `x86_64-unknown-linux-gnu.2.44` and `wasm32-wasip1`.
Separate paths changed 104 bytes in the ELF string table for each floor. Fresh builds at one path matched byte for byte.

The WebAssembly files matched across paths. We checked headers and symbol versions. We did not execute these cross builds.
The machine already had the components. Component downloads and prebuilt installation remain unmeasured. We lack separate preparation and native dependency timings.

## Resource targets

The paired matrix contains 335 complete triples. The table counts individual candidate comparisons with Cargo.
[Resource checks](budget.csv) also flag 36 of 59 host and workload combinations above Cargo by more than 10% on at least one median.
A missing counter leaves the target open.

| Candidate vs Cargo | Over 110% | Of those, up from zero | Missing |
| --- | ---: | ---: | ---: |
| CPU | 45 | 0 | 0 |
| Peak memory | 2 | 0 | 0 |
| Read | 51 | 1 | 149 |
| Write | 87 | 22 | 149 |
| Retained storage | 6 | 0 | 0 |
| Workspace peak | 21 | 0 | 250 |

Each median uses observations where both Cargo and the candidate had that counter.
Counts with suffixes `_over`, `_from_zero` and `_missing` flag individual pairs. The first count includes the second.

Blank fields mean unavailable. A zero reports the counter reading. Windows sometimes reported zero CPU for a short process.
The [resource targets](../../../benches/README.md#resource-targets) exclude elapsed time and storage growth. We report both separately.

## Coverage and limits

- [Initial commands](commands.csv) give 88 verified comparisons. Only 27 had all counters.
  The Mac compared private sccache, Kache, mbx and Mitts configurations separately against the base. The counters exclude private service costs.

  In one eight-worktree cold run, Mitts took 54.68 s, sccache 75.27 s, the base 101.78 s and plain Cargo 128.62 s.
  That run used different starting conditions from the edited worktrees with an editor. We did not compare the candidate against these services.

  The remote images lacked Rust 1.100.1 for 15 Oxc commands.
  The [first Mac Oxc trial](admission.csv) includes a long admission wait during another build. We excluded it from speed comparisons.

  After the other gate finished, we reversed the order for one Oxc check with stable Rust 1.100.1.
  Cargo took 12.12 s, the base 14.23 s and the candidate 14.86 s. The candidate used 37.59 CPU seconds against Cargo's 33.17.
  Peak memory fell from 676 MB for Cargo to 608 MB for the candidate. The candidate read 266 MB against 20 MB for the base.
  The candidate ran first. One trial cannot separate the cache state from a regression.
- [Raw measurements](metrics.csv) give nanoseconds, bytes and counts. Each row identifies the counter method.
  [Medians and ranges](timings.csv) include paired differences. [Session phases](phases.csv) and [phase summaries](sessions.csv) separate the individual steps.
- [Inputs](inputs.csv) and [machines](systems.json) identify the driver, compiler, project, lock, CPU and memory budget.
  The [Mac replay](replay.csv) also checked the session and one builder with the editor.
  All local times are exploratory because the Mac shared capacity with other work. Remote filesystem types were unavailable.

  [Observer controls](controls.csv) timed `sr --version` with sampling off and on.
  Sampling added about 7 to 9 ms on Linux in these single observations. This matters for short commands. We made no subtraction.
  [Trace totals](trace.csv) come from separate runs. Nested spans overlap.

  We did not measure allocator calls, all file opens, independent linker CPU, each lock wait or every helper's cost.
  The correctness gate covered cancellation. The timing trials did not inject cancellations or prove fairness.
- [Offline trials](tools.csv), [offline summaries](offline.csv), [storage](storage.csv), [installs](install.csv) and [portable builds](portable.csv) use separate scopes.
  Installation archive bytes count retained archives where available. They do not measure total network traffic.
  The full 760-pair release matrix and the half-size storage target remain unqualified.

The Mac gate passed 297 corpus tests, 1,547 workspace tests and three registry tests.
It also checked formatting, lints, exports, documentation, dependencies and lockfiles.
The Windows first-edit CPU regression needs a process profile before release qualification. The Mac gate cannot establish a performance result.

We recalculated the [December 17](../2026-12-17/README.md) and [December 16](../2026-12-16/README.md) studies.
The [geometric means and counts](history.csv) matched the earlier estimates with the inclusive 10% tie band. Twelve fresh-lock graph mismatches stayed excluded.
Later commits changed test reuse, stable compiler facts and tool handling. We did not combine drivers or add command times to estimate a session.
