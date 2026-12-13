"""Collect native benchmark artifacts for the release importer in subrosa-web."""
import argparse
from collections import Counter
import csv
from datetime import datetime
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile


HOSTS = {("linux", "x86_64"): ("linux-x64", "Linux x64"),
         ("linux", "aarch64"): ("linux-arm64", "Linux Arm64"),
         ("windows", "x86_64"): ("windows", "Windows x64"),
         ("macos", "aarch64"): ("macos", "macOS Arm64")}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def lines(path):
    return map(json.loads, path.read_text(encoding="utf-8").splitlines())


def save(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def pair(values, scale, places):
    return " / ".join("—" if n is None else f"{n / scale:.{places}f}" for n in values)


def attempt(folder, run, inventory):
    steps = list(lines(folder / "steps.jsonl"))
    by_name = {s["step"]: s for s in steps}
    require(len(by_name) == len(steps) and sorted(set(inventory) - by_name.keys()) == run["unreached"],
            f"Duplicate or missing steps in {folder}")
    passed = {cmd for cmd in inventory if cmd in by_name and by_name[cmd]["status"] == 0}
    count = f"Completed {len(passed)} of {len(inventory)} commands."
    require(count in (folder / "raw/report.md").read_text(encoding="utf-8"), f"Wrong completion count in {folder}")
    raw, = (folder / "raw").glob("*/lab.jsonl")
    trials = []
    for row in lines(raw):
        name = row["command"]
        if name.startswith("lab fresh-tests --against ") and name.endswith(" uv"):
            cmd = "fresh-uv"
            row["command"] = "lab fresh-tests --against baseline-sr uv"
        else:
            require(name.startswith("lab quick "), f"Unexpected command in {folder}")
            cmd = name.removeprefix("lab quick ")
        require(cmd in passed and row["revision"] == run["driver"], f"Unexpected measurement in {folder}: {cmd}")
        trials.append((cmd, row))
    return by_name, passed, read(raw.parent / "host.json"), trials


def save_run(path, run):
    run.pop("scratch", None)
    save(path, run)


def collect(folder, dest, report, commands, previous, listing):
    run = read(folder / "host-run.json")
    sha = report["revision"]
    require(run["source"] == run["driver"] == sha and run["workload"] == "all", f"Unexpected driver in {folder}")
    require((folder / "workloads.log").read_text() == listing, f"Different inventory in {folder}")
    binaries = read(folder / "binaries.json")
    for role, expected in [("candidate", sha), ("baseline", previous)]:
        receipt = binaries[role]
        require(receipt["revision"] == expected and f"({expected})" in receipt["version"]
                and all(re.fullmatch("[a-f0-9]{64}", receipt[k]) for k in ("archive_sha256", "exe_sha256")),
                f"Invalid {role} receipt in {folder}")
    require(run["baseline"] == previous and binaries["baseline"]["exe_sha256"] != binaries["candidate"]["exe_sha256"],
            f"Invalid baseline in {folder}")
    inventory = [line.split(": ")[0] for line in listing.splitlines()] + ["fresh-uv"]
    by_name, passed, host, trials = attempt(folder, run, inventory)
    key, name = HOSTS[host["os"], host["arch"]]
    arch = {"amd64": "x86_64", "arm64": "aarch64"}.get(run["arch"].lower(), run["arch"].lower())
    require(host["arch"] == arch and (key != "macos" or "AC Power" in host["power"]), f"Wrong host for {name}")
    target = dest / key
    target.mkdir()
    finished = max(step["finished_utc"] for step in by_name.values())
    for extra in sorted((folder / "recovered").glob("*")):
        cmd = extra.name
        retry = read(extra / "host-run.json")
        require(cmd in inventory and cmd not in passed and retry["workload"] == cmd
                and retry["source"] == sha and retry["baseline"] == previous
                and re.fullmatch("[a-f0-9]{40}", retry["driver"]) and (extra / "workloads.log").read_text() == listing,
                f"Unexpected recovery in {extra}")
        receipts = read(extra / "binaries.json")
        roles = ("candidate", "baseline") if cmd == "fresh-uv" else ("candidate",)
        require(all(receipts[k] == binaries[k] for k in roles), f"Different executables in {extra}")
        steps, accepted, machine, rows = attempt(extra, retry, [cmd])
        require(machine == host and accepted == {cmd}, f"Invalid recovery in {extra}")
        finished = max(finished, steps[cmd]["finished_utc"])
        save_run(target / f"{cmd}-run.json", retry)
        by_name[cmd] = steps[cmd]
        passed.add(cmd)
        trials.extend(rows)
    for cmd in inventory:
        step = by_name.get(cmd, {})
        state = "unreached" if not step else "failed" if step["status"] else "pass"
        commands.writerow([key, cmd, state, step.get("wall_seconds", ""), step.get("status", "")])
    count = f"{len(passed)}/{len(inventory)}"
    require(len({r["binaries_blake3"]["sr"] for _, r in trials}) == 1, f"Mixed binaries on {name}")
    platform = dict(name=name, samples=[], disk=[])
    seen, measured, retained, verdicts = set(), set(), set(), Counter()
    for cmd, r in trials:
        if cmd == "fresh-uv":
            require(r["versions"]["against"] == binaries["baseline"]["version"]
                    and r["binaries_blake3"]["against"] != r["binaries_blake3"]["sr"], "Invalid scheduling comparison")
        identity = (cmd, r["type"], r["measure"], r["base"])
        require(r["resource_scope"] == "workload"
                and r["versions"]["sr"] == binaries["candidate"]["version"] and identity not in seen,
                f"Invalid or duplicate trial on {name}: {identity}")
        seen.add(identity)
        base = "Subrosa v" + binaries["baseline"]["version"].split()[1] if cmd == "fresh-uv" else r["base"]
        if r["type"] == "disk":
            retained.add(cmd)
            platform["disk"].append([r["measure"], base, *[
                pair((r["base_" + k], r["sr_" + k]), 2**20, 2) for k in ("logical", "allocated")]])
            continue
        require(r["type"] == "measure", f"Unknown measurement on {name}")
        measured.add(cmd)
        turn, = r["turns"]
        a, b = turn["base"]["wall_ns"], turn["sr"]["wall_ns"]
        require(a > 0 and b > 0, f"Invalid time on {name}")
        verdict = "tie" if 10 * abs(a - b) <= a else "faster" if a > b else "slower"
        if cmd == "observer":
            verdict = "control"
        elif cmd != "fresh-uv":
            require(base.startswith("cargo"), f"Unexpected comparison with {base}")
            verdicts[verdict] += 1
        metrics = [pair((turn["base"][k], turn["sr"][k]), scale, n)
                   for k, scale, n in [("wall_ns", 1e9, 6), ("cpu_ns", 1e9, 6), ("peak_bytes", 2**20, 2)]]
        platform["samples"].append([cmd, r["measure"], base, "1", *metrics, verdict])
    require(measured == passed, f"Missing phases on {name}: {passed - measured}")
    require(retained == passed - {"observer"}, f"Missing disk measurements on {name}")
    report["platforms"].append(platform)
    report["coverage"].append([name, count, *(str(verdicts[k]) for k in ("faster", "tie", "slower"))])
    memory = int(host["memory_bytes"]) if key == "macos" else int(re.search(r"\d+", host["memory"])[0]) * 1024
    scheduling = "CPUs 2 to 7" if key.startswith("linux") else "Host scheduler"
    report["machines"].append([name, host["cpu"], host["cores"], f"{memory/2**30:.1f} GiB", scheduling])
    save(target / "host.json", host)
    save(target / "binaries.json", binaries)
    save_run(target / "host-run.json", run)
    with (target / "lab.jsonl").open("w", encoding="utf-8") as stream:
        for _, trial in trials:
            print(json.dumps(trial, separators=(",", ":"), ensure_ascii=False), file=stream)
    return finished


def publish(args):
    require(re.fullmatch(r"v\d+\.\d+\.\d+", args.release) and re.fullmatch("[a-f0-9]{40}", args.sha),
            "Use a release such as v0.3.0 and a full candidate commit")
    version = args.release.removesuffix(".0")
    base = Path("benchmarks/raw")
    target = base / version
    require(not target.exists() and not (base / args.release).exists(), "A report directory already exists")
    subprocess.run(["git", "merge-base", "--is-ancestor", args.sha, "HEAD"], check=True, timeout=20)
    previous = read(args.runs[0] / "host-run.json")["baseline"]
    require(re.fullmatch("[a-f0-9]{40}", previous) and previous != args.sha, "Invalid baseline commit")
    tag = subprocess.check_output(["git", "describe", "--exact-match", "--tags", "--match", "subrosa-v*", previous],
                                  text=True, timeout=20).strip()
    old = read(base / tag.removeprefix("subrosa-").removesuffix(".0") / "report.json")
    require(old["tag"] == tag and tag != "subrosa-" + args.release, "Wrong baseline report")
    report = dict(version=version, tag="subrosa-" + args.release, revision=args.sha, machines=[], platforms=[],
                  coverage=[], hero=[], retainedWorktrees=[])
    for study in ("resolution", "compatibility", "distribution"):
        report[study] = old[study]
    report["summary"] = {
        "en": ["Each phase has one run per tool. A difference within 10% of Cargo’s time counts as a tie.",
               "The scheduling tests compare two Subrosa releases. The Cargo totals exclude those tests and the observer controls."],
        "zh": ["每个阶段中，每种工具各运行一次。耗时与 Cargo 相差不超过 10% 时计为持平。",
               "调度测试比较两个版本的 Subrosa。与 Cargo 的比较统计不含调度测试和观测开销对照组。"],
    }
    listing = subprocess.check_output(["cargo", "xtask", "lab", "quick", "--list"], text=True, timeout=300)
    with tempfile.TemporaryDirectory(dir=base) as tmp:
        dest = Path(tmp) / version
        dest.mkdir()
        with (dest / "commands.csv").open("w", newline="", encoding="utf-8") as stream:
            commands = csv.writer(stream, lineterminator="\n")
            commands.writerow(["host", "command", "status", "seconds", "exit"])
            finished = [collect(folder, dest, report, commands, previous, listing) for folder in args.runs]
        report["date"] = datetime.fromisoformat(max(finished)).strftime("%B %d, %Y").replace(" 0", " ")
        save(dest / "report.json", report)
        with (dest / "README.md").open("w", encoding="utf-8") as stream:
            print(f"# Subrosa {version} candidate benchmarks\n", file=stream)
            print(f"Each host ran one pair per phase at `{args.sha}`.\n", file=stream)
            print("The counts compare elapsed time with Cargo. A tie covers differences within 10% of Cargo.\n", file=stream)
            print("| Host | Commands | Faster | Tie | Slower |\n| --- | ---: | ---: | ---: | ---: |", file=stream)
            for row in report["coverage"]:
                print("| " + " | ".join(row) + " |", file=stream)
            print("\n[Command status](commands.csv) · [All phases](report.md) · [Website data](report.json)\n", file=stream)
            print(f"The scheduling comparison uses `{tag}`. Observer controls use the candidate twice.", file=stream)
            print("The resolution, compatibility and archive studies retain their original revisions.", file=stream)
            print("The published records omit local scratch paths. One pair gives no estimate of variation.", file=stream)
        with (dest / "report.md").open("w", encoding="utf-8") as stream:
            subprocess.run(["cargo", "xtask", "bench", "report"], stdout=stream, check=True, timeout=300,
                           env=dict(os.environ, SUBROSA_BENCH_BASELINES=str(dest.resolve())))
        dest.rename(target)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("runs", nargs=len(HOSTS), type=Path, help="One complete driver directory per native platform")
    publish(parser.parse_args())
