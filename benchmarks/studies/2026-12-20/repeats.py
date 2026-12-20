"""Alternate the native lab arms, with a private home per revision and workload."""

import json

import benchmark as lab


def pairs(p, variants, out, suites):
    """Keep a private checkout per arm for each sequence. Compare all three results before saving a trial."""
    steps = {s["comparison"]: s for s in p.p["steps"]}
    p.ready = set()
    for suite, rounds in suites:
        lab.require(1 <= rounds <= 30, "Invalid sample count")
        phases = suite.split(",")
        for trial in range(rounds):
            root = p.work / ("trial-" + phases[0] + "-" + str(trial))
            root.mkdir()
            for phase in phases:
                repeat = 30 if phase == "settled" else 1
                step = steps["warm-build" if phase == "settled" else phase]
                for r in range(repeat):
                    turn = trial * repeat + r + (5 if phase == "build" and "leaf" in phases else 0)
                    token = 1700000000000000000 + turn * 100 + list(steps).index(step["comparison"])
                    row = {"phase": phase, "trial": turn, "nonce": token, "status": "pass"}
                    order = list(variants)
                    if turn % 2:
                        order.reverse()
                    row["order"] = order
                    ref = None
                    for name in order:
                        binary = variants[name]
                        arm = "sr" if binary else "cargo"
                        if binary:
                            p.host.sr = binary
                        folder = out / phase / str(turn) / name
                        group = root / name
                        probe = group / arm / ("probe-" + step["comparison"] + "-0")
                        if probe.exists():
                            lab.discard(probe)
                        run = {"nonce": token}
                        actual = p.run_arm(arm, step, folder, group, run)
                        if ref is None:
                            ref = actual
                        elif ref != actual:
                            raise RuntimeError(f"{phase} {turn} {name} mismatch {str(ref)[:450]} {str(actual)[:450]}")
                        row[name] = run[arm]
                        if arm == "sr":
                            events = [
                                json.loads(l)
                                for l in (folder / arm / "0.stdout").read_text().splitlines()
                                if l.startswith("{")
                            ]
                            row[name]["counts"] = [
                                e
                                for e in events
                                if e.get("type") in ("build", "tests", "case") and e.get("outcome") != "filtered"
                            ]
                    path = out / phase / str(turn) / "result.json"
                    lab.save(path, row)
                    print(phase, turn, *(f"{n} {row[n]['wall_ns'] / 1e6:.3f}" for n in variants), flush=True)
            lab.discard(root)
            p.run(["git", "worktree", "prune", "--expire", "now"], p.stock)
