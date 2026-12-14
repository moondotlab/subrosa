"""Collect the Rust lab inventory and retain the website's release contract."""
import argparse
from collections import Counter
import csv
from datetime import datetime, timezone
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
from benchmark import ROOT, coverage, read, require, save

LABELS = {"linux-x64": "Linux x64", "linux-arm64": "Linux Arm64",
          "windows-x64": "Windows x64", "macos-arm64": "macOS Arm64"}
METRICS = ("wall_ns", "cpu_ns", "peak_bytes", "read_bytes", "write_bytes",
           "initial_bytes", "workspace_peak_bytes", "retained_bytes", "growth_bytes")
ORDER = ("cold", "edits", "trees", "resolve", "warm")
VALID = ("pass", "missing counters")


def verdict(a, b):
    return "tie" if 10 * abs(b - a) <= a else "faster" if b < a else "slower"


def target(phase, a, b):
    if phase in ("leaf", "deep", "tree-edit"):
        return "parity missed" if b > a else "parity met"
    return "slower" if b > a else ""


def difference(row, metric):
    a, b = (row[side].get(metric) for side in ("cargo", "sr"))
    if a is None or b is None:
        return a, b, None, None
    return a, b, b - a, 100 * (b - a) / a if a > 0 else None


def collect(folder):
    plan = read(folder / "plan.json")
    host = plan["host"]
    rows = []
    run = read(folder / "host-run.json") if (folder / "host-run.json").exists() else None
    require(host in LABELS, f"Unknown host in {folder}")
    if run:
        require(re.fullmatch("[a-f0-9]{40}", run["driver"]) and re.fullmatch("[a-f0-9]{40}", run["source"])
                and re.fullmatch("sha256:[0-9a-f]{64}", run["driver_sha256"])
                and run["jobs"] == plan["jobs"] and run["host"] == host and run["machine"] == read(folder / "host.json")
                and run["candidate"] == read(folder / "binaries.json")["candidate"]
                and run["candidate"]["revision"] == run["source"]
                and f"({run['source']})" in run["candidate"]["version"]
                and all(re.fullmatch("sha256:[0-9a-f]{64}", run["candidate"][key])
                        for key in ("exe_sha256", "archive_sha256")), f"Mismatched {host} receipt")
    for p in plan["projects"]:
        out = folder / p["project"]
        complete = coverage(out, p)
        require(run or not complete, f"No host receipt for {out}")
        for step in p["steps"]:
            if not step["score"]:
                continue
            name = step["comparison"]
            result = out / name / "result.json"
            if result.exists():
                row = read(result)
                require(row["step"] == step, f"Wrong inventory in {result}")
            elif (out / "failure.json").exists():
                row = read(out / "failure.json")
            elif (folder / "failure.json").exists() and not run:
                row = read(folder / "failure.json")
            else:
                row = {"status": "unfinished"}
            row.update(host=host, project=p["project"], step=step)
            if row["status"] in VALID:
                a, b = row["cargo"], row["sr"]
                require(name in complete, f"No accepted measurements for {name}")
                for method, value in (("cpu_counter", "cpu_ns"), ("memory", "peak_bytes"),
                                      ("io_method", "read_bytes"), ("disk_interval_ns", "workspace_peak_bytes"),
                                      ("sample_interval_ns", "peak_bytes")):
                    if None not in (a[value], b[value]):
                        require(a.get(method) == b.get(method), f"Mixed {method} for {name}")
                row["verdict"] = verdict(a["wall_ns"], b["wall_ns"])
                row["target"] = target(name, a["wall_ns"], b["wall_ns"])
            rows.append(row)
    return run, rows


def tables(dest, rows):
    keys = {(r["host"], r["project"], r["step"]["comparison"]) for r in rows}
    require(len(keys) == len(rows) <= 760, "Duplicate or excess benchmark pairs")
    if len(keys) == 760:
        plan = json.loads(subprocess.check_output(
            ["cargo", "xtask", "lab", "run", "all", "all", "all", "--plan"], cwd=ROOT, timeout=180))
        expected = {(h["host"], p["project"], s["comparison"]) for h in plan["hosts"]
                    for p in h["projects"] for s in p["steps"] if s["score"]}
        require(keys == expected, "The release inventory differs from the full plan")
    valid = [r for r in rows if r["status"] in VALID]
    complete = sum(r["status"] == "pass" for r in rows)
    with (dest / "commands.csv").open("w", newline="", encoding="utf-8") as stream:
        writer = csv.writer(stream)
        writer.writerow(["host", "project", "group", "comparison", "status", "reason", "reproduce"])
        for r in rows:
            s = r["step"]
            writer.writerow([r["host"], r["project"], s["group"], s["comparison"], r["status"],
                             r.get("reason", ", ".join(r.get("missing", []))), s["reproduce"]])
    with (dest / "report.md").open("w", encoding="utf-8") as stream:
        def line(text=""):
            print(text, file=stream)

        line("# Coverage\n")
        line(f"{len(valid)}/{len(rows)} requested pairs passed verification. "
             f"{complete}/760 have all counters. " +
             ("Full coverage." if complete == len(rows) == 760 else "Coverage is partial."))
        line("\nEach pair gives one observation. It gives no estimate of variation. Cold commands start with sources ready.")
        line("Each cell shows Cargo, Subrosa, the absolute change and the percentage change from Cargo.")
        line("The units are nanoseconds and bytes. A dash means unavailable. A tie includes both 10% boundaries.")
        line("\n[Command status and reasons](commands.csv)\n")
        line("The build comparisons measure the build command. The hd-lang workflow targets include additional commands.")
        line("Bun covers only the Rust workspace libraries. See each measurement for its native counter methods.\n")
        for group in ORDER:
            subset = [r for r in rows if r["step"]["group"] == group]
            if not subset:
                continue
            line(f"## {group}\n")
            line("| Host | Project | Comparison | Status | Elapsed | Result | Target | Reproduce |")
            line("|---|---|---|---|---|---|---|---|")
            for row in subset:
                s = row["step"]
                values = delta(row, "wall_ns") if row["status"] in VALID else "—"
                line(f"| {row['host']} | {row['project']} | {s['comparison']} | {row['status']} | {values} | "
                     f"{row.get('verdict','—')} | {row.get('target','')} | `{s['reproduce']}` |")
            line()
            samples = [r for r in subset if r["status"] in VALID]
            if not samples:
                continue
            for metric in METRICS:
                line(f"### {metric}\n")
                line("| Host | Project | Comparison | Cargo / Subrosa / change / % | Extra seconds | Reproduce |")
                line("|---|---|---|---|---|---|")
                for r in sorted(samples, key=lambda r: difference(r, metric)[2] or 0, reverse=True):
                    s = r["step"]
                    extra = difference(r, "wall_ns")[2] / 1e9
                    line(f"| {r['host']} | {r['project']} | {s['comparison']} | {delta(r, metric)} | {extra:+.9f} | "
                         f"`{s['reproduce']}` |")
                line()
    print(f"{len(valid)}/{len(rows)} verified pairs, {complete}/760 with complete counters. {dest / 'report.md'}")


def delta(row, metric):
    a, b, change, rate = difference(row, metric)
    return " / ".join("—" if n is None else str(n) for n in
                      (a, b, None if change is None else f"{change:+}", None if rate is None else f"{rate:+.3f}%"))


def website(report, run, rows):
    name = LABELS[run["host"]]
    machine = run["machine"]
    memory = int(machine["memory_bytes"]) if "memory_bytes" in machine else int(re.search(r"\d+", machine["memory"])[0]) * 1024
    report["machines"].append([name, machine["cpu"], machine["cores"], f"{memory/2**30:.1f} GiB", f"{run['jobs']} jobs"])
    platform = {"name": name, "samples": [], "disk": []}
    results = Counter()
    for row in rows:
        if row["status"] not in VALID:
            continue
        results[row["verdict"]] += 1
        s = row["step"]
        label = row["project"] + (" Rust libraries only" if row["project"] == "bun" else "") + " " + s["comparison"]

        def pair(key, scale):
            values = [row[side].get(key) for side in ("cargo", "sr")]
            return " / ".join("—" if n is None else f"{n/scale:.9f}" for n in values)

        platform["samples"].append([s["group"], label, "cargo", "1", pair("wall_ns", 1e9), pair("cpu_ns", 1e9),
                                    pair("peak_bytes", 2**20), row["verdict"]])
        platform["disk"].append([label, "cargo", "—", pair("retained_bytes", 2**20)])
    report["coverage"].append([name, f"{sum(results.values())}/{len(rows)}",
                               *(str(results[k]) for k in ("faster", "tie", "slower"))])
    report["platforms"].append(platform)


def publish(args):
    require(re.fullmatch(r"v\d+\.\d+\.\d+", args.release) and re.fullmatch("[a-f0-9]{40}", args.sha),
            "Use a version and a full candidate commit")
    subprocess.run(["git", "merge-base", "--is-ancestor", args.sha, "HEAD"], check=True, timeout=20)
    version = args.release.removesuffix(".0")
    base = Path("benchmarks/raw")
    target = base / version
    require(not target.exists() and not (base / args.release).exists(), "A report directory already exists")
    # These separate studies keep their original revisions. They contribute no pairs to this release.
    old = read(ROOT / "benchmarks/raw/v0.2/report.json")
    report = dict(version=version, tag="subrosa-" + args.release, revision=args.sha, machines=[], platforms=[],
                  date=datetime.now(timezone.utc).strftime("%B %d, %Y").replace(" 0", " "),
                  coverage=[], hero=[], retainedWorktrees=[])
    for study in ("resolution", "compatibility", "distribution"):
        report[study] = old[study]
    report["summary"] = {
        "en": ["Each verified pair measures both tools once. The tie band is 10% of Cargo’s elapsed time.",
               "See the coverage table for incomplete comparisons and unavailable counters."],
        "zh": ["每组已验证的比较对两种工具各测量一次。耗时与 Cargo 相差不超过 10% 时计为持平。",
               "覆盖表列出了未完成的比较与缺失的计数器。"],
    }
    with tempfile.TemporaryDirectory(dir=base) as tmp:
        dest = Path(tmp) / version
        dest.mkdir()
        rows = []
        hosts = set()
        driver = None
        for folder in args.runs:
            run, data = collect(folder)
            require(run and run["source"] == args.sha and run["host"] not in hosts and
                    (not driver or run["driver"] == driver), f"Mixed revisions or duplicate host in {folder}")
            driver = run["driver"]
            hosts.add(run["host"])
            website(report, run, data)
            rows.extend(data)
            output = dest / run["host"]
            for file in folder.rglob("*.json"):
                if not any("-incomplete-" in part for part in file.parts):
                    save(output / file.relative_to(folder), read(file))
        require(any(p["samples"] for p in report["platforms"]), "No verified measurement to publish")
        tables(dest, rows)
        save(dest / "report.json", report)
        dest.rename(target)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release")
    parser.add_argument("--sha")
    parser.add_argument("--summary", type=Path)
    parser.add_argument("runs", nargs="*", type=Path)
    args = parser.parse_args()
    if args.summary:
        tables(args.summary, collect(args.summary)[1])
    elif args.release and args.sha and args.runs:
        publish(args)
    else:
        parser.error("Supply --summary DIR or --release VERSION --sha SHA HOST_DIR...")
