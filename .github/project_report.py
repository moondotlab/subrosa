"""Validate each worker result and write the comparison report."""
from collections import Counter
import csv
import gzip
import json
import os
import shutil

SHARD = 1000


def assigned(plan, job):
    return plan["projects"][job["start"]:job["start"] + SHARD]


def collect(plan, jobs, parts, out):
    operation = jobs[0]["operation"]
    out.mkdir(parents=True, exist_ok=True)
    if operation == "resolution":
        part = parts / ("part-" + jobs[0]["id"])
        summary = json.loads((part / "summary.json").read_text())
        if not summary["selected"] or (plan["projects"] and summary["selected"] != len(plan["projects"])):
            raise ValueError("The resolver used another selection")
        counts = summary["counts"]
        total = sum(value for key, value in counts.items() if key not in ("index reader", "candidate"))
        if total != summary["completed"] or (summary["complete"] and total != summary["selected"]):
            raise ValueError("The resolution counts disagree with the selection")
        findings = {key: value for key, value in counts.items() if key != "equal"}
        summary["affected"] = sum(findings.values())
        summary["resolution_differences"] = sum(
            value for key, value in findings.items()
            if key not in ("both fail", "both reject the root", "index reader", "candidate", "not compared")
        )
        path = part / "differences.jsonl.gz"
        with gzip.open(path, "rt", encoding="utf-8") as stream:
            actual = Counter(json.loads(line)["class"] for line in stream)
        if actual != findings:
            raise ValueError("The resolution findings disagree with the summary")
        shutil.copyfile(path, out / path.name)
        return summary

    rows = {}
    for job in jobs:
        path = parts / ("part-" + job["id"]) / "rows.jsonl"
        expected = set(assigned(plan, job))
        if not path.is_file():
            continue
        with path.open(encoding="utf-8") as stream:
            for line in stream:
                row = json.loads(line)
                project = row["project"]
                if project in rows or project not in expected:
                    raise ValueError(f"Duplicate or unexpected result for {project}")
                if operation == "build":
                    states = ("pass", "failed", "timeout", "unavailable") if row.get("unavailable") else ("pass", "failed")
                    tools = [row.get(tool, "unavailable") for tool in ("cargo", "sr")]
                    if any(value not in states for value in tools):
                        raise ValueError(f"Incomplete tool result for {project}")
                    if "failed" in tools and not row["issues"]:
                        raise ValueError(f"Missing build failure for {project}")
                if operation == "migration" and not row["issues"] and not all(
                    row.get(stage) is True for stage in ("imported", "exported", "equivalent")
                ):
                    raise ValueError(f"Missing migration result for {project}")
                rows[project] = row
    missing = sorted(set(plan["projects"]) - rows.keys())
    summary = dict(selected=len(plan["projects"]), completed=len(rows), complete=not missing)
    if missing:
        summary["missing"] = missing
    issues = [row for row in rows.values() if row["issues"]]
    summary["affected"] = len(issues)
    unavailable = [row["project"] for row in rows.values() if row.get("unavailable")]
    if unavailable:
        summary.update(complete=False, unavailable=unavailable)
    if operation == "build":
        overrides = {p: row["toolchain_files"] for p, row in sorted(rows.items()) if row.get("toolchain_files")}
        if overrides:
            summary["toolchain_overrides"] = overrides
        with gzip.open(out / "results.csv.gz", "wt", newline="", encoding="utf-8") as stream:
            table = csv.writer(stream)
            table.writerow(["project", "cargo", "sr", "lock"])
            outcomes = Counter()
            for project, row in sorted(rows.items()):
                cargo, sr = (row.get(key, "unavailable") for key in ("cargo", "sr"))
                table.writerow([project, cargo, sr, row.get("lock", "")])
                outcomes[f"cargo {cargo}, sr {sr}"] += 1
            summary["counts"] = dict(outcomes)
        summary["cargo_only"] = outcomes["cargo pass, sr failed"]
        with gzip.open(out / "failures.jsonl.gz", "wt", encoding="utf-8") as stream:
            for row in issues:
                print(json.dumps(row), file=stream)
    else:
        for stage in ("imported", "exported", "equivalent"):
            summary[stage] = sum(bool(row.get(stage)) for row in rows.values())
        summary["migration_failures"] = sum(
            not row.get("equivalent") and not row.get("unavailable") for row in rows.values()
        )
        with (out / "issues.jsonl").open("w", encoding="utf-8") as stream:
            for row in issues:
                print(json.dumps(row), file=stream)
    return summary


def report(plan, parts, out, *, actions=False):
    groups = {}
    for job in plan["jobs"]:
        groups.setdefault(job["operation"] + "-" + job["platform"], []).append(job)
    summaries = {}
    for group, jobs in groups.items():
        try:
            summaries[group] = collect(plan, jobs, parts, out / group if len(groups) > 1 else out)
        except (OSError, EOFError, ValueError, KeyError, TypeError) as error:
            summaries[group] = {"complete": False, "error": str(error)}
    out.mkdir(parents=True, exist_ok=True)
    summary = {key: value for key, value in plan.items() if key != "jobs"}
    summary["results"] = summaries
    summary["complete"] = all(item["complete"] for item in summaries.values())
    counters = ("migration_failures", "resolution_differences", "cargo_only")
    for key in counters:
        summary[key] = sum(item.get(key, 0) for item in summaries.values())
    summary["findings"] = sum(item.get("affected", 0) for item in summaries.values())
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    lines = ["| Check | Completed | Selected | Findings | Outcomes |", "|---|---:|---:|---:|---|"]
    for name, item in summaries.items():
        counts = item.get("counts", {key: item[key] for key in ("imported", "exported", "equivalent") if key in item})
        text = ", ".join(f"{key} {value}" for key, value in counts.items())
        if not item["complete"]:
            text = "Incomplete. See summary.json"
        lines.append(f"| {name} | {item.get('completed', 0)} | {item.get('selected', '?')} | {item.get('affected', '?')} | {text} |")
    print("\n".join(lines), out, sep="\n")
    if actions and "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as stream:
            print("\n".join(lines), file=stream)
    if actions and "GITHUB_OUTPUT" in os.environ:
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
            for key in ("complete", "findings", *counters):
                print(f"{key}={json.dumps(summary[key])}", file=stream)
    if not summary["complete"]:
        raise ValueError("Incomplete comparison. Keep the evidence and rerun failed jobs.")
