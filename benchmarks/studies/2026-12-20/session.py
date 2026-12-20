"""The December 20 ripgrep case for the Unix lab. The native sampler starts this file as its child."""

import concurrent.futures
import json
import resource
import subprocess
import sys
import time
from pathlib import Path

if __name__ == "__main__":
    sys.path.insert(0, sys.argv[1])
import benchmark as lab


def workflow(p, variants, out, rounds, counts=(0,)):
    """Use one prepared lab project. Keep its source seed and give each trial fresh outputs."""
    worker = Path(__file__).resolve()
    lab.require(p.p["project"] == "ripgrep" and p.jobs == 8, "Use the eight-job ripgrep plan")
    lab.require(1 <= rounds <= 30 and set(counts) <= {0, 1, 2, 8}, "Invalid sample count")
    out.mkdir(exist_ok=True)
    for count in counts:
        for turn in range(rounds):
            order = list(variants)
            if turn % 2:
                order.reverse()
            ref = None
            for arm in order:
                data = trial(p, out, worker, variants, arm, turn, count)
                actual = [x["verified"] for x in data["rows"]] if count else [data["case"], data["location"]]
                if ref is None:
                    ref = actual
                else:
                    lab.require(ref == actual, "Different tests or diagnostics")


def trial(p, out, worker, variants, arm, turn, count):
    sr = arm != "cargo"
    binary = variants[arm] if sr else p.cargo
    root = p.work / f"run-{count}-{turn}-{arm}"
    folder = out / f"{count}-{turn}-{arm}"
    folder.mkdir(parents=True)
    home = root / "home"
    tree = root / "original"
    if sr:
        p.host.sr = binary
    lab.snapshot(p.seed / ("sr" if sr else "cargo"), home)
    env = p.environment(home) | {"CARGO_NET_OFFLINE": "true"}
    p.copy(p.native if sr else p.stock, tree)
    for phase in ["build", "check"] if count else ["build", "check", "test"]:
        command = [*p.tool(home, sr), *lab.build_args(p.p, phase, sr, p.jobs, "")]
        text = p.run(command, tree, extra=env, seconds=200, log=folder / (phase + ".prepare"))
        lab.inspect_build(p.p, phase, sr, text, tree, "", "", folder / (phase + "-pre"), p.rustc, p.host, folder)
    before = p.host.footprint([root])
    token = f"v{1700000000000000000 + turn:019}_0"
    config = folder / "settings.json"
    lab.save(
        config,
        {
            "xtask": str(p.host.xtask),
            "jobs": p.jobs,
            "binary": str(binary),
            "tmp": str(p.host.temp),
            "job": p.p,
            "work": str(p.work),
            "probes": p.probes,
            "rustc": str(p.rustc),
            "cargo": str(p.cargo),
            "trust": p.trust,
        },
    )
    sample = [p.host.xtask, "lab", "sample", folder, 300, "on", root, "--", root, "--"]
    child = [sys.executable, "-B", worker, lab.ROOT / ".github", config, arm, root, folder, token, count]
    p.run([*sample, *child], seconds=330, extra=env)
    m = lab.read(folder / "measurement.json")
    lab.require(m["status"] == ["ok"], (folder / "0.stderr").read_text()[-1300:])
    data = lab.read(folder / "phases.json")
    m.update(
        lab.read(folder / "allocation.json"),
        initial_bytes=before,
        retained_bytes=p.host.footprint([root]),
        **data,
    )
    m.update(binary=p.host.digest(binary)[0], token=token, arm=arm, turn=turn, agents=count)
    lab.save(folder / "total.json", m)
    lab.discard(root)
    p.run(["git", "worktree", "prune", "--expire", "now"], p.stock)
    return data


def restore(info):
    opts = lab.read(info)
    h = lab.Host(Path(opts["xtask"]), info.parent, 8)
    h.jobs = opts["jobs"]
    h.sr = Path(opts["binary"])
    h.temp = Path(opts["tmp"])
    p = lab.Project(h, opts["job"], Path(opts["work"]))
    p.probes = opts["probes"]
    p.modules = []
    p.rustc, p.cargo = map(Path, (opts["rustc"], opts["cargo"]))
    p.original = (p.stock / "Cargo.lock").read_bytes()
    p.trust = opts["trust"]
    return p


def session(p, arm, root, out, token):
    sr = arm != "cargo"
    env = p.host.env | p.environment(root / "home") | {"CARGO_NET_OFFLINE": "true"}
    tree = root / "next"
    rows = []
    tool = p.tool(root / "home", sr)

    def point():
        r = resource.getrusage(resource.RUSAGE_CHILDREN)
        return time.monotonic_ns(), int((r.ru_utime + r.ru_stime + time.process_time()) * 1e9)

    start = last = point()

    def mark(name, **extra):
        nonlocal last
        now = point()
        rows.append(
            dict(
                phase=name, wall_ns=now[0] - last[0], cpu_ns=now[1] - last[1], elapsed_ns=now[0] - start[0], **extra
            )
        )
        last = now

    p.copy(p.native if sr else p.stock, tree)
    mark("worktree")

    def step(name, verb, leaf=""):
        cmd = [*tool, *lab.build_args(p.p, verb, sr, p.jobs, "")]
        result = subprocess.run(cmd, env=env, cwd=tree, capture_output=True, timeout=180, check=False)
        (out / (name + ".stdout")).write_bytes(result.stdout)
        (out / (name + ".stderr")).write_bytes(result.stderr)
        lab.require(result.returncode == 0, (result.stderr + result.stdout)[-1600:])
        mark(name, command=list(map(str, cmd)))
        text = result.stdout.decode()
        actual, rebuilt = lab.inspect_build(
            p.p, verb, sr, text, tree, leaf, "", out / (name + "-probe"), p.rustc, p.host, out
        )
        rows[-1].update(rebuilt=rebuilt)
        if sr:
            events = (json.loads(line) for line in text.splitlines() if line.startswith("{"))
            rows[-1]["events"] = [
                e for e in events if e.get("type") in ("build", "tests", "case") and e.get("outcome") != "filtered"
            ]
        lab.require((tree / "Cargo.lock").read_bytes() == p.original, "lock drift")
        mark("verify-" + name)
        return actual

    step("second-build", "build")
    edit = tree / p.p["leaf"]
    lab.apply(p.p, tree, "leaf", token)
    valid = edit.read_bytes()
    fault = "error_" + token
    lab.apply(p.p, tree, "fail-check", fault)
    mark("write-error")
    cmd = [*(tool[:-2] if sr else tool), *lab.build_args(p.p, "fail-check", sr, p.jobs, "")]
    with subprocess.Popen(cmd, cwd=tree, env=env, stderr=subprocess.PIPE, stdout=subprocess.DEVNULL) as proc:
        lines = []
        for line in proc.stderr:
            if line.strip() == ("error: " + fault).encode():
                mark("diagnostic", command=list(map(str, cmd)))
            lines.append(line)
        lab.require(proc.wait(timeout=120) == (1 if sr else 101), b"".join(lines)[-1500:])
    lab.require(rows[-1]["phase"] == "diagnostic", "missing diagnostic timestamp")
    mark("failed-exit")
    errors = b"".join(lines)
    (out / "diagnostic.stderr").write_bytes(errors)
    (_, location), _ = lab.inspect_build(
        p.p, "fail-check", sr, errors.decode(), tree, fault, "", out / "probe", p.rustc, p.host, out
    )
    edit.write_bytes(valid)
    mark("correct")
    step("check", "check")
    step("first-edit", "build", token)
    case = step("test", "test")
    verified = rows[-1]["elapsed_ns"]
    for name, old, new in [
        ("follow-up", token, token + "b"),
        ("undo", token + "b", token),
        ("redo", token, token + "b"),
    ]:
        lab.replace(edit, old, new)
        mark("write-" + name)
        step(name, "build", new)
    # Both commits change the search label.
    commit = ["git", "-c", "user.name=Lab", "-c", "user.email=lab@localhost", "commit", "-qm"]
    p.run([*commit, "Original", "--", p.p["leaf"]], tree)
    lab.replace(edit, token + "b", token + "c")
    p.run([*commit, "Other", "--", p.p["leaf"]], tree)
    p.run(["git", "switch", "--detach", "HEAD^"], tree)
    mark("prepare-branches")
    for name, ref, new in [("away", "-", token + "c"), ("back", "HEAD^", token + "b")]:
        p.run(["git", "switch", "--detach", ref], tree)
        mark("switch-" + name)
        step("build-" + name, "build", new)
    lab.save(
        out / "phases.json",
        {"arm": arm, "token": token, "location": location, "case": case, "verified_ns": verified, "rows": rows},
    )


def agents(p, arm, root, out, token, count):
    sr = arm != "cargo"
    home = root / "home"
    env = p.host.env | p.environment(home) | {"CARGO_NET_OFFLINE": "true"}
    tool = p.tool(home, sr)
    start = time.monotonic_ns()

    def run(i):
        name = str(i)
        sub = root / name
        p.copy(p.native if sr else p.stock, sub)
        edit = token + "_" + name
        verb = "edit-check" if i == count else "leaf"
        lab.apply(p.p, sub, verb, edit)
        # At eight builders the editor shares the host CPU budget.
        cmd = [*tool, *lab.build_args(p.p, verb, sr, max(1, 8 // (count + 1)), "")]
        ready = time.monotonic_ns()
        result = subprocess.run(cmd, cwd=sub, env=env, timeout=180, capture_output=True, check=False)
        done = time.monotonic_ns()
        text = result.stdout.decode()
        lab.require(result.returncode == 0, result.stderr[-960:])
        value, built = lab.inspect_build(
            p.p, verb, sr, text, sub, edit, "", out / (name + "-probe"), p.rustc, p.host, out
        )
        lab.require((sub / "Cargo.lock").read_bytes() == p.original, "lock changed")
        return {
            "client": i,
            "operation": verb,
            "ready_ns": ready - start,
            "end_ns": done - start,
            "command": list(map(str, cmd)),
            "rebuilt": built,
            "verified": value,
        }

    with concurrent.futures.ThreadPoolExecutor(count + 1) as pool:
        rows = list(pool.map(run, range(count + 1)))
    lab.save(
        out / "phases.json",
        {
            "rows": rows,
            "last_agent_ns": max(x["end_ns"] for x in rows[:-1]),
            "verified_ns": time.monotonic_ns() - start,
        },
    )


if __name__ == "__main__":
    info, arm, root, out, token, count = sys.argv[2:]
    args = restore(Path(info)), arm, Path(root), Path(out), token
    if int(count):
        agents(*args, int(count))
    else:
        session(*args)
