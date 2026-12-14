"""Run one native project from the Rust lab plan. Only the lab starts timed clients."""
import base64
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import tomllib

from benchmark_checks import (EXE, ROOT, Incorrect, apply, cases, check_cases, prepare_probe, require,
                              verify_build)


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


STREAMED = {"plan.json", "host.json", "host-run.json", "binaries.json", "receipt.json", "result.json"}


def transfer(folder, file):
    print("LAB", file.relative_to(folder).as_posix(), base64.b64encode(file.read_bytes()).decode(), flush=True)


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile("w", dir=path.parent, delete=False, encoding="utf-8") as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
        stream.write("\n")
        stream.flush()
        os.fsync(stream.fileno())
    os.replace(stream.name, path)
    if stream_root := os.getenv("SUBROSA_BENCH_STREAM"):
        root = Path(stream_root)
        if path.is_relative_to(root):
            if path.name == "result.json":
                for file in path.parent.glob("*/*.json"):
                    if file.name in ("measurement.json", "allocation.json"):
                        transfer(root, file)
            if path.name in STREAMED:
                transfer(root, path)


def bind(path, receipt):
    if path.exists():
        require(read(path) == receipt, f"Changed inputs in {path}. Use a separate result directory.")
    else:
        save(path, receipt)


class Refusal(RuntimeError):
    """The project policy stops work before compilation."""


def stop(proc):
    if os.name == "nt":
        subprocess.run(["taskkill", "/pid", str(proc.pid), "/t", "/f"], timeout=15, check=False)
    else:
        try:
            os.killpg(proc.pid, signal.SIGTERM)
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    proc.wait(timeout=15)


class Host:
    def __init__(self, xtask, out, minutes):
        self.xtask = xtask
        self.out = out
        self.minutes = minutes
        self.resume = {}
        self.deadline = time.monotonic() + 60 * minutes
        self.env = {k: v for k, v in os.environ.items()
                    if not k.startswith(("SUBROSA_", "RUST", "CARGO_", "DM_SOURCE_", "GIT_"))
                    and k not in {"CI", "MAKEFLAGS", "MFLAGS"}}
        self.env.update(RUSTC_WRAPPER="", RUSTC_WORKSPACE_WRAPPER="", RUSTUP_AUTO_INSTALL="0",
                        GIT_TERMINAL_PROMPT="0", GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1",
                        CARGO_TERM_COLOR="never", CARGO_TERM_PROGRESS_WHEN="never")
        if "SUBROSA_BENCH_CGROUP" in os.environ:
            self.env["SUBROSA_BENCH_CGROUP"] = os.environ["SUBROSA_BENCH_CGROUP"]

    def run(self, command, cwd=ROOT, *, seconds=120, extra=None, expected=0, error=False, log=None):
        seconds = min(seconds, self.deadline - time.monotonic())
        if seconds <= 0:
            raise TimeoutError("Host deadline reached")
        command = list(map(str, command))
        with subprocess.Popen(command, cwd=cwd, env=self.env | (extra or {}), stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=os.name != "nt") as proc:
            try:
                stdout, stderr = proc.communicate(timeout=seconds)
            except BaseException:
                stop(proc)
                raise
        if log:
            log.parent.mkdir(parents=True, exist_ok=True)
            log.write_bytes(stdout + stderr)
        if proc.returncode != expected:
            detail = (stderr or stdout)[-3200:].decode(errors="replace")
            raise RuntimeError(f"{command} exited {proc.returncode} in {cwd}\n{detail}")
        return (stderr if error else stdout).decode().replace("\r\n", "\n")

    def digest(self, *files):
        values = self.run([self.xtask, "sha256", *files]).splitlines()
        return [line.split()[0] for line in values]

    def inventory(self, root, files):
        files = sorted(files)
        result = {}
        for i in range(0, len(files), 64):
            batch = files[i:i + 64]
            for path, digest in zip(batch, self.digest(*batch), strict=True):
                result[path.relative_to(root).as_posix()] = digest
        return result

    def footprint(self, paths):
        try:
            return int(self.run([self.xtask, "lab", "footprint", *paths], seconds=300))
        except (OSError, RuntimeError, ValueError, subprocess.TimeoutExpired) as exc:
            print(f"Disk scan unavailable. {exc}", file=sys.stderr)
            return None


def build_args(p, phase, sr, jobs, token):
    verb = phase.removeprefix("warm-").removeprefix("edit-")
    if verb not in ("check", "test", "doc"):
        verb = "build"
    args = [verb, "--locked", "--offline", "-j", str(jobs)]
    if not sr:
        args.append("--message-format=json")
    if phase == "release":
        args.append("--release")
    if verb == "doc":
        args.append("--no-deps")
    if p["features"] and (verb != "test" or p["project"] != "oxc"):
        args += ["--features", p["features"]]
    if verb == "test":
        package, harness, case = p["test"]
        args += ["-p", package]
        if case != "*":
            case = cases(p, token)[0][2]
        if sr:
            args.append("kind:lib" if harness == "lib" else f"crate:{harness}")
            if case != "*":
                args.append("test:" + case)
        else:
            args += ["--lib"] if harness == "lib" else ["--test", harness]
            if case != "*":
                args += [case, "--", "--exact"]
    else:
        if p["packages"] == "*":
            args.append("--workspace")
        else:
            for package in p["packages"].split():
                args += ["-p", package]
        if p["project"] == "bun":
            args += ["--kind", "lib"] if sr else ["--lib"]
    return args


def resolve_args(p, phase, sr):
    if phase == "update":
        package = ["unicode-ident"] if sr else ["-p", "unicode-ident"]
        return ["update", "--offline", *package, "--precise", p["unicode_ident"]]
    if sr:
        return ["lock", "--offline"] + (["--locked"] if phase == "locked" else [])
    if phase == "locked":
        return ["metadata", "--offline", "--locked", "--format-version", "1"]
    return ["generate-lockfile", "--offline"]


def graph(metadata, tree):
    # The lock is independently loaded by Cargo. Keep source identities and dependency kinds.
    def clean(name):
        return name.replace(tree.resolve().as_uri(), "workspace:").replace(tree.as_uri(), "workspace:")
    nodes = {}
    for node in metadata["resolve"]["nodes"]:
        edges = sorted((edge["name"], clean(edge["pkg"]), json.dumps(edge["dep_kinds"], sort_keys=True))
                       for edge in node["deps"])
        nodes[clean(node["id"])] = [sorted(node["features"]), edges]
    return nodes


def check_update(original, changed, version):
    def entries(lock):
        packages = tomllib.loads(lock.decode())["package"]
        selected = [p for p in packages if p["name"] == "unicode-ident"]
        require(len(selected) == 1, "Expected one unicode-ident in the lock")
        return selected[0], sorted(json.dumps(p, sort_keys=True) for p in packages if p not in selected)
    old, before = entries(original)
    new, after = entries(changed)
    require(old["version"] != version and new["version"] == version and old["source"] == new["source"],
            "The requested version did not change")
    require(before == after, "Unrelated locked packages changed")


def diagnostics(events, tree):
    result = []
    for event in events:
        if event.get("reason") != "compiler-message":
            continue
        m = event["message"]
        if m["level"] in ("warning", "error"):
            locations = [(span["file_name"].replace(str(tree), "."), span["line_start"], span["column_start"])
                         for span in m["spans"] if span["is_primary"]]
            result.append((m["level"], (m["code"] or {}).get("code", ""), m["message"], locations))
    return sorted(result)


def inspect_build(p, phase, sr, text, tree, leaf, deep, scratch, rustc, host):
    events = [json.loads(line) for line in text.splitlines() if line.startswith("{")]
    rebuilds = [r["target"]["name"] for r in events if r.get("reason") == "compiler-artifact" and not r["fresh"]]
    if sr:
        rebuilds = [r["crate"] for r in events if r.get("event") == "end" and r.get("reason") == "ran"]
    warnings = diagnostics(events, tree)
    if phase.endswith("test"):
        output = check_cases(p, sr, events, text, leaf)
    elif phase.endswith("check"):
        if phase == "edit-check":
            require(any(leaf in message for _, _, message, _ in warnings), "Missing the edited diagnostic")
        require(any(r.get("type") == "build" or r.get("reason") == "build-finished" for r in events),
                "Missing check completion")
        output = None
    elif phase.endswith("doc"):
        root = tree / "target/doc"
        pages = host.inventory(root, root.rglob("*.html"))
        require(any(Path(page).name == "index.html" for page in pages), "Missing project documentation")
        output = pages
    else:
        root = tree / "target" / ("release" if phase == "release" else "debug")
        output = verify_build(p, root, tree, leaf, deep, scratch, rustc, host.run)
    return (warnings, output), rebuilds


def pending(steps, complete):
    """An accepted pair never returns as scored work. A missing descendant can need untimed preparation."""
    wanted = {s["comparison"] for s in steps if s["score"]} - complete
    deps = {p for s in steps if s["comparison"] in wanted for p in s["prerequisites"]}
    return {s["comparison"]: s | {"score": s["comparison"] in wanted}
            for s in steps if s["comparison"] in wanted | deps}


COUNTERS = ("cpu_ns", "peak_bytes", "read_bytes", "write_bytes", "initial_bytes",
            "workspace_peak_bytes", "retained_bytes")


def unavailable(row):
    return [f"{arm}.{key}" for arm in ("cargo", "sr") for key in COUNTERS if row[arm].get(key) is None]


def coverage(out, project):
    complete = set()
    for step in project["steps"]:
        name = step["comparison"]
        path = out / name / "result.json"
        if not step["score"] or not path.exists():
            continue
        row = read(path)
        if row["status"] in ("pass", "missing counters", "different graphs"):
            receipt = read(out / "receipt.json")
            require(row["step"] == step and row["receipt"] == receipt and receipt["scope"] == project
                    and receipt["host"] == read(out.parent / "host-run.json"), f"Invalid receipt for {name}")
            count = 8 if name == "tree-8" else 1
            for arm in ("cargo", "sr"):
                cost = row[arm]
                folder = path.parent / arm
                sample = read(folder / "measurement.json") | read(folder / "allocation.json")
                clients = sample["client_ns"]
                require(all(k in cost and cost[k] == v for k, v in sample.items())
                        and len(clients) == count and all(type(n) is int and n > 0 for n in clients)
                        and sample["wall_ns"] == max(clients) and sample["status"] == ["ok"] * count,
                        f"Missing or mismatched {name} measurement")
                for field in COUNTERS:
                    value = cost[field]
                    require(value is None or type(value) is int and value >= 0, f"Invalid {name} {field}")
                start, end = cost["initial_bytes"], cost["retained_bytes"]
                require(cost["growth_bytes"] == (None if None in (start, end) else end - start),
                        f"Inconsistent storage growth for {name}")
            missing = unavailable(row)
            require(sorted(row["missing"]) == sorted(missing), f"Incorrect counter inventory for {name}")
            if row["status"] == "different graphs":
                require(name == "lock", "Only a new lock can have two different graphs")
            else:
                require(row["status"] == ("missing counters" if missing else "pass"),
                        f"Incorrect coverage for {name}")
            complete.add(name)
    return complete


class Project:
    def __init__(self, host, p, work):
        self.host, self.p, self.work = host, p, work
        self.run = host.run
        self.out = host.out / p["project"]
        self.out.mkdir(exist_ok=True)
        self.seed = work / "sources"
        self.stock = work / "stock"
        self.native = work / "native"
        self.jobs = 2 if p["project"] == "hd-lang" else host.jobs
        self.state = {}

    def environment(self, home):
        env = {"RUSTUP_TOOLCHAIN": self.p["compiler"], "CARGO_HOME": str(home / "cargo"),
               "PATH": str(self.cargo.parent) + os.pathsep + self.host.env["PATH"]}
        if self.p["project"] == "helix":
            env["HELIX_DISABLE_AUTO_GRAMMAR_BUILD"] = "1"
        return env

    def tool(self, home, sr):
        if not sr:
            return [self.cargo]
        sysroot = self.cargo.parents[1]
        return [self.host.sr, "--set", f"store={home / 'store'}", "--set", "dist=",
                "--set", f"toolchains.stable={sysroot}", "--set", f"toolchains.{self.p['compiler']}={sysroot}",
                "--format", "json"]

    def checkout(self):
        p = self.p
        path = Path(os.getenv("SUBROSA_BENCH_DIR", Path.home() / ".cache/subrosa-bench")) / p["project"]
        self.run(["git", "init", "-q", self.stock])
        source = path if (path / ".git").exists() else p["url"]
        self.run(["git", "-c", "protocol.file.allow=always", "fetch", "--quiet", "--depth=1", source, p["revision"]],
                 self.stock, seconds=900)
        self.run(["git", "checkout", "--quiet", "--detach", p["revision"]], self.stock)
        self.run(["git", "submodule", "update", "--init", "--recursive", "--depth=1"], self.stock, seconds=600)
        self.modules = [line.split("\t", 1)[1] for line in self.run(
            ["git", "ls-files", "--stage"], self.stock).splitlines() if line.startswith("160000 ")]
        self.inputs["submodules"] = self.run(["git", "submodule", "status", "--recursive"], self.stock).splitlines()
        lock = ROOT / "benches/locks" / f"{p['project']}-{p['revision']}.lock"
        if lock.is_file():
            shutil.copyfile(lock, self.stock / "Cargo.lock")
        require(self.host.digest(self.stock / "Cargo.lock") == [p["lock"]], "Upstream lock digest changed")
        self.original = (self.stock / "Cargo.lock").read_bytes()
        if p["project"] == "bun":
            self.bun()
        prepare_probe(p, self.stock)
        self.copy(self.stock, self.native)

    def bun(self):
        study = read(ROOT / "benchmarks/bun/comparison.json")["workspace_codegen"]
        base = Path(os.environ["SUBROSA_BENCH_BUN"]).resolve()
        info = read(base / "inputs.json")
        require(info["revision"] == self.p["revision"] and info["codegen"] == study,
                "Bun requires its pinned WebKit, patched vendor libraries and generated Rust inputs")
        for name in ["vendor/lolhtml", "vendor/rust-argon2", study["output"]]:
            shutil.copytree(base / name, self.stock / name, symlinks=True, ignore=shutil.ignore_patterns(".git", "target"))
        files = [self.stock / study["output"] / f for f in study["generated"]]
        require(self.host.digest(*files) == info["digests"], "Bun generated inputs differ")
        self.inputs["bun"] = info

    def copy(self, source, dest):
        self.run(["git", "worktree", "add", "--quiet", "--detach", dest, self.p["revision"]], self.stock)
        # Copy just the pinned probe, lock and native import. Each target starts empty.
        for name in [self.p["leaf"], self.p["deep"], "Cargo.lock"]:
            shutil.copyfile(source / name, dest / name)
        if (source / "subrosa.toml").is_file():
            for name in ["subrosa.toml", "subrosa.lock", "subrosa.*.lock"]:
                for file in source.rglob(name):
                    if "target" not in file.relative_to(source).parts:
                        shutil.copyfile(file, dest / file.relative_to(source))
        if (dest / ".gitmodules").exists():
            for relative in self.modules:
                shutil.copytree(self.stock / relative, dest / relative, dirs_exist_ok=True, symlinks=True,
                                ignore=shutil.ignore_patterns(".git"))
        if self.p["project"] == "bun":
            for name in ["vendor", "build/debug/codegen"]:
                shutil.copytree(source / name, dest / name, symlinks=True)

    def prepare(self):
        p = self.p
        self.cargo = Path(self.run(["rustup", "which", "--toolchain", p["compiler"], "cargo"]).strip())
        self.rustc = self.cargo.with_name("rustc" + EXE)
        self.inputs = dict(host=read(self.host.out / "host-run.json"), scope=p, native=self.libraries,
                           rustc=self.run([self.rustc, "-vV"]), cargo=self.run([self.cargo, "-V"]),
                           compiler_digests=self.host.digest(self.rustc, self.cargo), jobs=self.jobs)
        self.checkout()
        timings = {}
        for sr, tree in [(False, self.stock), (True, self.native)]:
            home = self.seed / ("sr" if sr else "cargo")
            home.mkdir(parents=True)
            tool, env = self.tool(home, sr), self.environment(home)

            def setup(label, args, cwd=tree):
                started = time.monotonic_ns()
                try:
                    self.run([*tool, *args], cwd, extra=env, seconds=1800, log=self.out / f"{label}.log")
                finally:
                    timings[label] = time.monotonic_ns() - started
                    save(self.out / "setup-ns.json", timings)

            if sr:
                setup("import", ["import"])
            setup("sr-fetch" if sr else "cargo-fetch", ["fetch", "--locked"])
            if sr:
                manifest = tomllib.loads((tree / "subrosa.toml").read_text(encoding="utf-8"))
                if "supply-chain" in manifest.get("policy", {}).get("required", []):
                    try:
                        setup("policy", ["audit"])
                    except RuntimeError as failure:
                        raise Refusal(str(failure)) from failure
            # A locked fetch omits alternative versions and the index entries for a fresh resolution.
            # Let each resolver stage those inputs in a disposable checkout before we freeze its home.
            for step in p["steps"]:
                phase = step["comparison"]
                if phase not in ("lock", "update"):
                    continue
                label = ("sr-" if sr else "cargo-") + phase
                stage = self.work / label
                self.copy(tree, stage)
                if phase == "lock":
                    (stage / ("subrosa.lock" if sr else "Cargo.lock")).unlink()
                args = resolve_args(p, phase, sr)
                args.remove("--offline")
                setup(label + "-prepare", args, stage)
                setup(label + "-fetch", ["fetch", "--locked"], stage)
                if sr:
                    setup(label + "-export", ["export", "--locked", "--offline"], stage)
                    self.run([self.cargo, "fetch", "--locked"], stage, extra=self.environment(self.seed / "cargo"),
                             seconds=1800, log=self.out / (label + "-verify.log"))
            require((tree / "Cargo.lock").read_bytes() == self.original, "Setup changed Cargo.lock")
        self.inputs["sources"] = self.host.digest(self.stock / p["leaf"], self.stock / p["deep"],
                                                  self.native / "subrosa.toml", self.native / "subrosa.lock")
        # Fetch notes bind registry URLs to source digests. Parsed caches can differ for identical inputs.
        indexes = (f for pattern in ("cargo/cargo/registry/index/*/.cache/**/*", "sr/store/fetches-v*/*")
                   for f in self.seed.glob(pattern) if f.is_file())
        manifest = self.work / "index.json"
        save(manifest, self.host.inventory(self.seed, indexes))
        self.inputs["index"] = self.host.digest(manifest)[0]
        bind(self.out / "receipt.json", self.inputs)
        save(self.out / "index.json", read(manifest))

    def phase(self, step, folder, group, nonce):
        phase = step["comparison"]
        resolution = step["group"] == "resolve"
        count = 8 if phase == "tree-8" else 1
        jobs = 1 if count == 8 else self.jobs
        row = {"step": step, "receipt": read(self.out / "receipt.json"), "nonce": nonce}
        order = ["cargo", "sr"] if step["first"] == "cargo" else ["sr", "cargo"]
        outputs = {}
        changed = phase in ("leaf", "deep", "edit-check", "edit-test", "tree-8", "tree-edit")
        for arm in [*order, "clean"]:
            sr = arm == "sr"
            clean = arm == "clean"
            if clean and resolution:
                break
            private = group / arm
            home = private / "home"
            if not home.exists():
                shutil.copytree(self.seed / ("sr" if sr else "cargo"), home, symlinks=True)
            env = self.environment(home)
            env["CARGO_NET_OFFLINE"] = "true"
            trees = [private / str(i + (1 if phase in ("tree-2", "tree-edit") else 0)) for i in range(count)]
            tool = self.tool(home, sr)
            dest = folder / arm
            dest.mkdir(parents=True)
            for tree in trees:
                if not tree.exists():
                    self.copy(self.native if sr else self.stock, tree)
            paths = [home, *(t / "target" for t in trees)]
            if not clean:
                initial = self.host.footprint([path for path in paths if path.exists()])
            edits = []
            for index, tree in enumerate(trees):
                leaf = self.state.get(tree, "")
                deep = ""
                if changed:
                    token = f"v{nonce}_{index}"
                    source = apply(self.p, tree, phase, token)
                    if phase == "deep":
                        deep = token
                    else:
                        leaf = token
                    self.state[tree] = leaf
                    row["edit"] = source
                if phase == "lock":
                    (tree / "Cargo.lock").unlink()
                    if sr:
                        (tree / "subrosa.lock").unlink()
                edits.append((leaf, deep))
            args = resolve_args(self.p, phase, sr) if resolution else build_args(self.p, phase, sr, jobs, edits[0][0])
            command = [*tool, *args]
            limit = min(86400, step["deadline_seconds"])
            if clean or not step["score"]:
                for i, tree in enumerate(trees):
                    if clean and (tree / "target").exists():
                        shutil.rmtree(tree / "target")
                    self.run(command, tree, seconds=limit, extra=env, log=dest / f"{i}.stdout")
            else:
                self.run([self.host.xtask, "lab", "sample", dest, limit, "on", *paths, "--", *trees, "--", *command],
                         seconds=limit + 300, extra=env)
                cost = read(dest / "measurement.json")
                if cost["status"] != ["ok"] * count:
                    failed = next(i for i, status in enumerate(cost["status"]) if status != "ok")
                    detail = "".join((dest / f"{failed}.{name}").read_text(errors="replace")[-1600:]
                                     for name in ("stderr", "stdout"))
                    raise RuntimeError(f"{arm} failed {phase} in tree {failed}\n{detail}")
                retained = self.host.footprint([path for path in paths if path.exists()])
                cost.update(read(dest / "allocation.json"), initial_bytes=initial, retained_bytes=retained,
                            growth_bytes=None if None in (initial, retained) else retained - initial,
                            command=list(map(str, command)), rebuilt=[])
                row[arm] = cost
            outputs[arm] = []
            for i, tree in enumerate(trees):
                lock = tree / "Cargo.lock"
                if phase not in ("lock", "update"):
                    require(lock.read_bytes() == self.original, f"{arm} changed the upstream lock")
                if resolution:
                    if sr:
                        self.run([*tool, "export", "--offline", "--locked"], tree, extra=env,
                                 log=dest / "export.log")
                    if phase == "update":
                        check_update(self.original, lock.read_bytes(), self.p["unicode_ident"])
                    metadata = self.run([self.cargo, "metadata", "--offline", "--locked", "--format-version", "1"],
                                        tree, extra=self.environment(self.seed / "cargo"))
                    result = graph(json.loads(metadata), tree)
                    save(dest / "graph.json", result)
                else:
                    text = (dest / f"{i}.stdout").read_text(encoding="utf-8")
                    result, rebuilds = inspect_build(self.p, phase, sr, text, tree, *edits[i],
                                                     private / f"probe-{phase}-{i}", self.rustc, self.host)
                    if arm in row:
                        row[arm]["rebuilt"].append(rebuilds)
                outputs[arm].append(result)
        if resolution:
            different = outputs["cargo"] != outputs["sr"]
            require(phase == "lock" or not different, "Different locked graphs")
        else:
            different = False
            for arm in order:
                for i, (expected, result) in enumerate(zip(outputs["clean"], outputs[arm], strict=True)):
                    require(expected[0] == result[0], f"{arm} diagnostics differ in tree {i}. "
                            f"Expected {str(expected[0])[:800]}, received {str(result[0])[:800]}")
                    require(expected[1] == result[1], f"{arm} product differs from clean Cargo in tree {i}")
        if step["score"]:
            missing = unavailable(row)
            row["missing"] = missing
            row["status"] = "different graphs" if different else "missing counters" if missing else "pass"
            save(folder / "result.json", row)

    def execute(self, prior):
        ready = coverage(self.out, self.p)
        if prior:
            ready.update(prior[1])
        todo = pending(self.p["steps"], ready)
        if not todo and not prior:
            return ready
        self.prepare()
        if prior:
            require(self.host.digest(self.out / "receipt.json") == [prior[0]], "Different inputs on the new host")
        # Keep each cold root until its last dependent. A new root never sees another root's compiled files.
        roots = {}
        for phase, step in todo.items():
            root = next(iter(step["prerequisites"]), phase)
            roots.setdefault(root, []).append(phase)
        for selected in roots.values():
            with tempfile.TemporaryDirectory(dir=self.work, prefix="w") as trial:
                group = Path(trial)
                failed = {}
                for phase in selected:
                    step = todo[phase]
                    print(f"{self.p['project']} {phase} " + ("pair" if step["score"] else "prepare"), flush=True)
                    folder = self.out / phase if step["score"] else group / ("prepare-" + phase)
                    if folder.exists():
                        folder.rename(folder.with_name(f"{phase}-incomplete-{time.time_ns()}"))
                    try:
                        for dep in step["prerequisites"]:
                            if dep in failed:
                                raise RuntimeError(f"Prerequisite {dep} failed. {failed[dep]}")
                        if phase == "tree-2" and (group / "snapshot").exists():
                            for arm in ("cargo", "sr"):
                                shutil.rmtree(group / arm / "home")
                                (group / "snapshot" / arm).rename(group / arm / "home")
                        self.phase(step, folder, group, time.time_ns())
                        if phase == "build" and "leaf" in selected and "tree-2" in selected:
                            for arm in ("cargo", "sr"):
                                shutil.copytree(group / arm / "home", group / "snapshot" / arm, symlinks=True)
                    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as exc:
                        status = "incorrect" if isinstance(exc, Incorrect) else "failed"
                        if isinstance(exc, (TimeoutError, subprocess.TimeoutExpired)):
                            status = "unfinished"
                        failed[phase] = str(exc)
                        print(f"{phase} {status}. {exc}", file=sys.stderr)
                        save(folder / "result.json", dict(step=step, status=status, reason=str(exc)))
                    if time.monotonic() >= self.host.deadline:
                        raise TimeoutError("Host deadline reached")
        return ready
