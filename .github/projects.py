"""Freeze one selection for local checks or Actions, then account for every expected result."""
from collections import Counter
import csv
import gzip
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile
import uuid

from benchmark_checks import ROOT
from project_worker import CHANNEL, INDEX, XTASK, execute, packages, resolution

HOSTS = {"linux-x64": "x86_64-unknown-linux-gnu", "linux-arm64": "aarch64-unknown-linux-gnu",
         "windows-x64": "x86_64-pc-windows-msvc", "macos-arm64": "aarch64-apple-darwin"}
HOSTED = {"linux-x64": "ubuntu-24.04", "linux-arm64": "ubuntu-24.04-arm",
          "windows-x64": "windows-2025", "macos-arm64": "macos-15"}
SHARD = 1000


def revision(url, ref):
    if re.fullmatch("[0-9a-f]{40}", ref):
        return ref
    refs = ["HEAD"] if ref == "HEAD" else [f"refs/heads/{ref}", f"refs/tags/{ref}", f"refs/tags/{ref}^{{}}"]
    found = dict(line.split()[::-1] for line in execute(["git", "ls-remote", url, *refs], seconds=90).splitlines())
    if ref != "HEAD" and refs[0] in found and refs[1] in found:
        raise ValueError("Branch and tag share a name. Give a full commit.")
    for name in reversed(refs):
        if name in found:
            return found[name]
    raise ValueError(f"Cannot find {ref} in {url}")


def matrix(operation, platforms, count, pool=""):
    if pool and (not re.fullmatch("[a-z0-9][a-z0-9-]{0,62}", pool) or pool == "rebased-ci"):
        raise ValueError("PROJECTS_RUNS_ON_ENV must name a separate RunsOn environment for public builds")
    operations = ["migration", "resolution", "build"] if operation == "all" else [operation]
    jobs = []
    for check in operations:
        # The resolver reads all target tables in one Linux process.
        if check == "resolution":
            hosts = [next((h for h in platforms if h.startswith("linux-")), "linux-arm64")]
        else:
            hosts = platforms
        for host in hosts:
            if host not in HOSTS:
                raise ValueError(f"Unknown platform {host}")
            runner, environment = HOSTED[host], ""
            if check == "resolution":
                # This job parses the public index with the repository's two resolvers. It runs no package code.
                runner, environment = f"subrosa-resolve-{host}", "rebased-ci"
            elif check == "build" and host != "macos-arm64" and pool:
                runner, environment = f"subrosa-projects-{host}", pool
            for start in range(0, 1 if check == "resolution" else count, SHARD):
                jobs.append(dict(id=f"{check}-{host}-{start // SHARD}", operation=check, platform=host,
                                 start=start, runner=runner, environment=environment, triple=HOSTS[host]))
    if not 1 <= len(jobs) <= 256:
        raise ValueError(f"Selection requires {len(jobs)} jobs. Select 1 to 256 jobs.")
    return jobs


def plan(operation, selection, platforms=None):
    if operation not in ("migration", "resolution", "build", "all"):
        raise ValueError("Select migration, resolution, build or all")
    if platforms is None:
        triple = execute(["rustc", "-vV"]).split("host: ")[1].splitlines()[0]
        hosts = [next(host for host, target in HOSTS.items() if target == triple)]
        if os.name == "nt" and operation in ("resolution", "all"):
            raise ValueError("The resolution comparison needs a Unix host")
    else:
        hosts = list(HOSTS) if platforms == "all" else [name.strip() for name in platforms.split(",")]
        if len(set(hosts)) != len(hosts) or not set(hosts) <= HOSTS.keys():
            raise ValueError("Select distinct platforms from " + ", ".join(HOSTS))
        if operation == "resolution" and (len(hosts) != 1 or not hosts[0].startswith("linux-")):
            raise ValueError("Select one Linux host for resolution")
    data = dict(revision=execute(["git", "rev-parse", "HEAD"]), toolchain=CHANNEL, selection=selection)
    git = re.fullmatch(r"(?:github:|https://github.com/)([\w.-]+/[\w.-]+)/?(?:@([\w./-]+))?", selection)
    if selection == "all":
        if operation != "resolution":
            raise ValueError("Use top:N or a crate list for a bounded build or migration")
        projects = []
    elif git and operation == "migration":
        owner, repo = git[1].removesuffix(".git").split("/")
        if not all(re.fullmatch(r"[a-zA-Z0-9_-][a-zA-Z0-9_.-]*", part) for part in (owner, repo)):
            raise ValueError("Invalid GitHub repository")
        url = f"https://github.com/{owner}/{repo}.git"
        data["repository"] = url
        projects = [f"github:{owner}/{repo} {revision(url, git[2] or 'HEAD')}"]
    elif operation == "migration" and platforms is None and (
        selection.startswith((".", "/", "~")) or Path(selection).is_absolute()
    ):
        data["local"] = str(Path(selection).expanduser().resolve(strict=True))
        projects = [data["local"]]
    else:
        selector = [XTASK] if platforms is None else ["cargo", "xtask"]
        cutoff, *projects = execute([*selector, "compat", "select", selection], seconds=2100).splitlines()
        data["published"] = cutoff
        if not projects or len(set(projects)) != len(projects):
            raise ValueError("The selector returned an empty or duplicate project list")
    if operation in ("resolution", "all"):
        data["index"] = revision(INDEX, "HEAD")
    pool = os.environ.get("PROJECTS_RUNS_ON_ENV", "") if platforms is not None else ""
    jobs = matrix(operation, hosts, len(projects), pool)
    if platforms is None:
        for job in jobs:
            job["platform"] = hosts[0]
    return data | dict(projects=projects, jobs=jobs)


def assigned(plan, job):
    return plan["projects"][job["start"]:job["start"] + SHARD]


def worker(plan, job, parts, *, local=False):
    if plan["revision"] != execute(["git", "rev-parse", "HEAD"]) or plan["toolchain"] != CHANNEL:
        raise ValueError("The worker does not match the plan")
    out = parts / ("part-" + job["id"])
    out.mkdir(parents=True)
    if job["operation"] == "resolution":
        resolution(plan, out)
    else:
        packages(plan, job["operation"], assigned(plan, job), out, local=local, hosted=not job["environment"])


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


def main(action, *args):
    if action == "local":
        data = plan(*args)
        base = ROOT / "benchmark_results/projects"
        base.mkdir(parents=True, exist_ok=True)
        out = Path(tempfile.mkdtemp(dir=base))
        with tempfile.TemporaryDirectory() as temp:
            for job in data["jobs"]:
                try:
                    worker(data, job, Path(temp), local=True)
                except (OSError, RuntimeError, ValueError) as error:
                    print(f"{job['id']} failed. {error}", file=sys.stderr)
            report(data, Path(temp), out)
        return
    if action == "plan":
        data = plan(*args)
        Path("plan.json").write_text(json.dumps(data), encoding="utf-8")
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
            print("jobs=" + json.dumps(data["jobs"]), file=stream)
            print("key=" + uuid.uuid4().hex, file=stream)
        return
    data = json.loads(Path("plan.json").read_text(encoding="utf-8"))
    if action == "worker":
        job, = [item for item in data["jobs"] if item["id"] == args[0]]
        worker(data, job, Path("parts"))
    elif action == "report":
        report(data, Path("parts"), Path("report"), actions=True)
    else:
        raise ValueError("Unknown project command")


if __name__ == "__main__":
    main(*sys.argv[1:])
