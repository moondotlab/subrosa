# Reproduce the study

Use a dedicated host. Keep one physical machine for each set of three commands.
Follow the [lab instructions](../../../benches/README.md) for the host, source cache, reviews and Linux controller.
Set `plan` to a new file outside the checkout. Use the project revisions and compiler hashes in [inputs.csv](inputs.csv).
[systems.json](systems.json) gives the host, release executable and driver identities.

1. Check out `e7b5c2ae7a267d7e741bf4b4701fd4cd5fa08ed7` in a clean directory.
2. Preview the native work. Remove `--plan` and output redirection to run the native lab.

```sh
cargo xtask lab run ripgrep session,agents,warm-build macos-arm64 --local --against all --plan
cargo xtask lab run tokio tree-2,tree-edit,tree-edit-again macos-arm64 --local --plan
cargo xtask lab run oxc check macos-arm64 --local --plan
phases=tree-2,tree-edit,tree-edit-again,check,warm-check,edit-check,fail-check,fix-check,build,warm-build,leaf,deep,test,warm-test,doc,warm-doc,release,locked,update
cargo xtask lab run ripgrep "$phases" linux-x64 --local --plan > "$plan"
```

3. Save the driver, its Python files and `target/debug/xtask`. Build the base with `cargo xtask dist build`.
   Keep its executable. Use a separate clean clone for the candidate.
   Recreate the unsigned measurement commit from the integrated patch in that clone.

```sh
patch=dc45f453b0341fe50fd1502f6235b2082fef6c07
git switch --detach e7b5c2ae7a267d7e741bf4b4701fd4cd5fa08ed7
export GIT_COMMITTER_NAME="$(git show -s --format=%an "$patch")"
export GIT_COMMITTER_EMAIL="$(git show -s --format=%ae "$patch")"
export GIT_COMMITTER_DATE="$(git show -s --format=%ai "$patch")"
git cherry-pick --no-gpg-sign "$patch"
test "$(git rev-parse HEAD)" = d54e994f2cbd122ceb8c2283f04989b8b96e27d1
cargo xtask dist build
```

4. Check the source and each archive digest. Keep the same driver, machine and compiler for both releases.
5. Use the lab's `Project.prepare` once. Copy the prepared source homes for each trial. Give each arm its own store and targets.
6. For each phase, call `Project.run_arm` for Cargo, the base and the candidate. Reverse that order on odd trials.
7. For each arm, keep the same checkout and home through the phases of one sequence. Discard them after that sequence.
8. Compare the returned product, diagnostic, test or graph signatures. Exclude the whole triple on disagreement.

Use the following sequences. Start with empty outputs on each line. Leave the compiler, features, linker and job counts at the lab settings.

- Run `build tree-2 tree-edit tree-edit-again` five times.
- Run `check warm-check edit-check fail-check fix-check` five times.
- Run `locked` 30 times and `update` five times in separate checkouts.
- Run `build warm-build`, repeat `warm-build` 30 times, then run `leaf deep`. The extra repeats have the label `settled`.
- Run `test warm-test`, `doc warm-doc` and `release` once each.

Each short command gets a new process. The lab checks output outside each command timer.
The extra cold build before the settled repeats contributes one more cold sample.
The nonce for an edit is 1700000000000000000 plus 100 times the trial number plus the zero-based step index in the plan.
The lab appends the client number. This gives all three tools identical inputs.

The base always runs second. Reversing each triple alternates which release runs first against the other.
This design cannot separate every effect of the middle position. The [Windows order data](windows-order.csv) give the preceding Subrosa executable.

## Time a session directly

The lab times commands separately. [session.py](session.py) adds the missing continuous clock and concurrent editor.
It uses the original lab's project setup, edits, native sampler and output checks.

Run the following from the base checkout on Unix. On Linux, use the delegated cgroup from the lab controller.
Set `study` to this study directory.  Use absolute paths for the plan, saved driver, both release executables and a new results directory.
Use the phase list above with ripgrep and one local host.

To replay the individual commands, use [repeats.py](repeats.py) in place of the two `workflow` calls below.
Keep the driver checkout clean. Put the study files and outputs outside it.

```sh
PYTHONPATH=.github python3 -B - "$study/session.py" "$plan" "$xtask" "$base" "$candidate" "$out" <<'PY'
from pathlib import Path
import runpy,sys,tempfile
import benchmark as lab

case,plan,xtask,base,candidate,out=map(Path,sys.argv[1:7])
host=runpy.run_path('.github/benchmark-host.py')
workflow=runpy.run_path(str(case))['workflow']
out.mkdir()
scope=lab.read(plan)['hosts'][0]
h=lab.Host(xtask,out,45)
with host['exclusive'](), tempfile.TemporaryDirectory(dir='/tmp',prefix='sr-') as tmp:
    h.temp=Path(tmp)
    lab.save(out/'host-run.json',host['preflight'](h,scope))
    h.sr=base
    host['observe'](h)
    p=lab.Project(h,scope['projects'][0],h.temp/'work')
    p.libraries=host['requirements'](h,p.p)
    p.work.mkdir()
    p.prepare()
    variants={'cargo':None,'base':base,'next':candidate}
    workflow(p,variants,out/'session',5)
    workflow(p,variants,out/'agents',1,(1,2,8))
PY
```

For individual commands, replace the two calls with these lines. On Windows, omit the Unix `workflow` import.
Use the drive root as the parent of the temporary directory on Windows.

```python
    pairs=runpy.run_path(str(case.with_name('repeats.py')))['pairs']
    pairs(p,variants,out/'ripgrep',[
        ('build,tree-2,tree-edit,tree-edit-again',5),
        ('check,warm-check,edit-check,fail-check,fix-check',5),
        ('locked',30), ('update',5), ('build,warm-build,settled,leaf,deep',1),
        ('test,warm-test',1), ('doc,warm-doc',1), ('release',1),
    ])
```

Prepare a first checkout with the lab's `build`, `check` and `test` commands. Keep it open.
Use a new `xtask lab sample` process for the whole sequence. Include the driver, Git, edits, checks of outputs and branch setup.

Use a 300-second deadline. Set `CARGO_NET_OFFLINE=true`. Keep the same home within each arm. The test is `ripgrep::integration::feature::f1_sjis`.

1. Run `git worktree add --detach` at the pinned revision. Copy the lab lock, probes and any native import. Build and run the product.
2. Apply the lab's leaf edit and `fail-check` to the same file. Start the check with text diagnostics.
3. Record the first matching error on standard error. Require the expected exit code and source location.
4. Restore the edited file. Run the check, build and named test. Verify the search label, test identity, result and lock.
5. Append `b` to the label. Undo the edit and redo it. Build and check the label after each write.
6. Make two commits in the disposable checkout with labels ending in `b` and `c`. Check out the first commit.
7. Switch to the second commit and back. Build and verify the label after each switch.

The diagnostic and verification clocks start before worktree creation. The outer wall clock includes worker startup and exit.
The phase counters use monotonic timestamps and child CPU time. The aggregate uses the native lab counters.
A recovered build after a failed check and a direct first edit exercise different compiler state. Report them separately.

Prepare the first build and check. Start one, two or eight builders and one editor together.
Give each client a new Git worktree and a distinct label. Each builder runs the leaf build. The editor runs the edited check.

Use four, two or one jobs per client respectively. Nine clients share eight host CPUs in the last case.

Record the last builder exit separately from the end of all product checks.
For the Linux x64 follow-up, run five rounds at each count in the order `8, 0, 2, 1`. Zero selects a single session.
Stop at the host deadline. Count only complete triples.

## Additional controls

Use a separate `oxc check` plan on the Mac for the stable comparison. Keep the original Rust 1.100.1 toolchain.
Use the command driver above with `[('check',1)]` and the Oxc project.
Start with Cargo, the base and the candidate. Keep the trial with the admission delay separate.
Reverse the order for one new trial on a host with available build capacity.

- In a separate run, add `--trace` and run `sr why rebuild rg --offline`. Durations of nested or concurrent spans can overlap.
- Add `rustfilt = '0.2'` under `[tools]` in the native ripgrep manifest. Lock and run `sr install --locked -j 2`.
  Prepare the legacy link with `sr tool install --offline -j 2`. Check the program version.

  Sample `tool install`, `tool run rustfilt --locked -- --version`, `update --tool rustfilt` and `install --locked` offline.
  Alternate the two releases 30 times. Use two jobs except for the update. Compare identities, modification times and digests of files.

  Record fetch, solve and validation times in microseconds. Keep the lock for a scoped update.
  In a separate copy, remove `subrosa.lock` and run `sr lock --offline` with the same sources and index.
  Parse both results with `tomllib`. Compare the tool tables and the sets of application package keys and versions. Time that comparison separately.
- Use private homes for personal installs. Install `rustfilt@0.2.2`, repeat offline and repeat in a new worktree.
  Run two requests at once. Install `rustfilt@=0.2.1`, roll back offline and request both versions together.

  Use `cargo install rustfilt --version =0.2.2 --root "$root" -j 2` and the corresponding exact version for each Cargo run.
  Reinstall 0.2.2 for the Cargo rollback comparison. Repeat with a persistent `CARGO_TARGET_DIR`.

  Repeat the first four phases for `ripgrep@=16.0.0` and `bat@=0.26.0`. Check the installed programs with `--version`.
  Compare each compiled Cargo package name and version with the Subrosa selection. Exclude different graphs.
- Build `tests/fixtures/portable` with `sr build --release --offline -j 2 --target` and each target in [portable.csv](portable.csv).
  Verify ELF machine and symbol versions with `llvm-readobj --file-headers --needed-libs --version-info`. Compare digests on return.
- For the storage run, use the `grep-cli` library test `escape::tests::nothing_simple` in ripgrep.
  Give it a distinct suffix and an escape assertion each cycle. Run the named test after each edit, undo and switch to another commit and back.
  Use `sr test --locked --offline -j 2 -p grep-cli kind:lib test:escape::tests::nothing_simple` with the current suffix.

  Read `sr store stats` each cycle. Use `cargo xtask lab footprint` on the entire directory at checkpoints.
  Run normal collection. Then run `sr store gc --offline --set store-size=148MiB` during a test in a separate worktree.
  Check the store with `sr store verify --offline` and run the test again.
- For the history control, prepare `sr check -p grep-cli --locked --offline -j 2`.
  Measure a first repeat and 30 separate processes. Check 16 additional worktrees in the same store.
  Repeat the original command on the original files. Compare trace counts separately from time.
