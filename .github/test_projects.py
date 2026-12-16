"""Exercise the same selection and report paths that Actions uses."""
from contextlib import redirect_stdout
import gzip
import json
from pathlib import Path
import tempfile
import unittest

from project_report import assigned, collect, report
from projects import matrix


class Projects(unittest.TestCase):
    def test_platform_coverage(self):
        """Each platform must build the exact selection once, including the last short batch."""
        projects = [f"package{i} 1.0.0" for i in range(10001)]
        hosts = ["linux-x64", "linux-arm64"]
        jobs = matrix("all", hosts, len(projects))
        for host in hosts:
            for operation in ("migration", "build"):
                parts = [assigned({"projects": projects}, job) for job in jobs
                         if job["operation"] == operation and job["platform"] == host]
                self.assertEqual([len(p) for p in parts], [1000] * 10 + [1])
                self.assertEqual([p for part in parts for p in part], projects)
        self.assertEqual([job["platform"] for job in jobs if job["operation"] == "resolution"], ["linux-x64"])

    def test_independent_results(self):
        """A Cargo failure must preserve a Subrosa success. A duplicate cannot hide a missing project."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            plan = {"projects": ["a 1.0.0", "b 2.0.0"]}
            jobs = matrix("build", ["linux-x64"], 2)
            part = root / "part-build-linux-x64-0"
            part.mkdir()
            first = json.dumps(dict(project="a 1.0.0", cargo="failed", sr="pass", issues=["Cargo error"])) + "\n"
            path = part / "rows.jsonl"
            path.write_text(first)
            result = collect(plan, jobs, root, root / "out")
            self.assertFalse(result["complete"])
            self.assertEqual(result["missing"], ["b 2.0.0"])
            with gzip.open(root / "out/results.csv.gz", "rt") as stream:
                self.assertEqual(stream.read(), "project,cargo,sr,lock\na 1.0.0,failed,pass,\n")
            path.write_text(first + first)
            with self.assertRaisesRegex(ValueError, "Duplicate"):
                collect(plan, jobs, root, root / "out")

    def test_public_build_hosts(self):
        """A build must never inherit the release environment or a caller-supplied runner label."""
        self.assertEqual(matrix("build", ["windows-x64"], 1)[0]["runner"], "windows-2025")
        large = matrix("build", ["linux-x64"], 10000, "disposable")
        self.assertEqual([(job["runner"], job["environment"]) for job in large],
                         [("subrosa-projects-linux-x64", "disposable")] * 10)
        for pool in ("rebased-ci", "test/env=rebased-ci"):
            with self.assertRaisesRegex(ValueError, "separate RunsOn"):
                matrix("build", ["linux-x64"], 1, pool)

    def test_build_signal(self):
        """Caller outputs must separate a Subrosa failure from an unavailable baseline."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            plan = {"projects": ["a 1.0.0", "b 2.0.0"], "jobs": matrix("build", ["linux-x64"], 2)}
            part = root / "part-build-linux-x64-0"
            part.mkdir()
            first = dict(project="a 1.0.0", cargo="pass", sr="failed", issues=["compiler error"])
            second = dict(project="b 2.0.0", cargo="timeout", sr="pass", unavailable=True, issues=["deadline"])
            (part / "rows.jsonl").write_text(json.dumps(first) + "\n" + json.dumps(second))
            with redirect_stdout(None), self.assertRaisesRegex(ValueError, "Incomplete comparison"):
                report(plan, root, root / "out")
            summary = json.loads((root / "out/summary.json").read_text())
            self.assertEqual((summary["complete"], summary["findings"], summary["cargo_only"]), (False, 2, 1))
            self.assertEqual(summary["results"]["build-linux-x64"]["unavailable"], ["b 2.0.0"])

    def test_resolution_evidence(self):
        """A complete summary cannot stand in for a lost graph difference."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            part = root / "part-resolution-linux-x64-0"
            part.mkdir()
            (part / "summary.json").write_text(json.dumps(dict(
                selected=1, completed=1, complete=True, counts={"other versions": 1})))
            with gzip.open(part / "differences.jsonl.gz", "wt") as stream:
                stream.write("")
            with self.assertRaisesRegex(ValueError, "findings disagree"):
                collect({"projects": []}, matrix("resolution", ["linux-x64"], 0), root, root / "out")

    def test_warning_and_blocked_export(self):
        """A warning on an equivalent export must not hide a second project's failed export."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            plan = {"projects": ["a 1.0.0", "b 2.0.0"], "jobs": matrix("migration", ["linux-x64"], 2)}
            part = root / "part-migration-linux-x64-0"
            part.mkdir()
            rows = [
                dict(project="a 1.0.0", imported=True, exported=True, equivalent=True, issues=["warning"]),
                dict(project="b 2.0.0", imported=True, exported=False, equivalent=False, issues=["blocked"]),
            ]
            (part / "rows.jsonl").write_text("\n".join(map(json.dumps, rows)))
            with redirect_stdout(None):
                report(plan, root, root / "out")
            summary = json.loads((root / "out/summary.json").read_text())
            self.assertEqual((summary["complete"], summary["findings"], summary["migration_failures"]), (True, 2, 1))
            self.assertEqual([json.loads(line) for line in (root / "out/issues.jsonl").read_text().splitlines()], rows)


if __name__ == "__main__":
    unittest.main()
