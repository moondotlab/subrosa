"""Exercise the same selection and report paths that Actions uses."""
from contextlib import redirect_stdout
import gzip
import json
from pathlib import Path
import tempfile
import unittest

from project_report import assigned, collect, label, report
from projects import matrix


LOCK = "sha256:" + "a" * 64


def selection(operation, hosts):
    return dict(projects=["a 1.0.0", "b 2.0.0"], selection="top:2", revision="1234567" + "0" * 33,
                toolchain="stable", jobs=matrix(operation, hosts, 2))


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
            problem = dict(stage="cargo", diagnostic=dict(severity="error", message="unused dependency"))
            first = json.dumps(dict(project="a 1.0.0", cargo="failed", sr="pass", lock=LOCK, issues=[problem])) + "\n"
            path = part / "rows.jsonl"
            path.write_text(first)
            result = collect(plan, jobs, root, root / "out")
            self.assertFalse(result["complete"])
            self.assertEqual(result["missing"], ["b 2.0.0"])
            self.assertEqual((root / "out/results.csv").read_text(), f"project,cargo,sr,lock\na 1.0.0,failed,pass,{LOCK}\n")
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
            plan = selection("build", ["linux-x64"])
            part = root / "part-build-linux-x64-0"
            part.mkdir()
            problem = dict(stage="sr", diagnostic=dict(severity="error", message="compiler error"))
            first = dict(project="a 1.0.0", cargo="pass", sr="failed", lock=LOCK, issues=[problem])
            second = dict(project="b 2.0.0", cargo="timeout", sr="pass", unavailable=True, issues=[dict(stage="cargo", error="deadline")])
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

    def test_resolution_identity(self):
        """A repeated or foreign root must not replace another difference of the same class."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            plan = selection("resolution", ["linux-x64"])
            part = root / "part-resolution-linux-x64-0"
            part.mkdir()
            (part / "summary.json").write_text(json.dumps(dict(
                selected=2, completed=2, complete=True, counts={"cargo fails": 2})))
            for other in ("a 1.0.0", "c 1.0.0"):
                with gzip.open(part / "differences.jsonl.gz", "wt") as stream:
                    for project in ("a 1.0.0", other):
                        print(json.dumps({"root": project, "class": "cargo fails", "cargo_error": "bad lock",
                                          "sr_error": None}), file=stream)
                with self.assertRaisesRegex(ValueError, "unexpected resolution root"):
                    collect(plan, plan["jobs"], root, root / "out")
            with gzip.open(part / "differences.jsonl.gz", "wt") as stream:
                print(json.dumps({"root": "a 1.0.0", "class": "cargo fails", "cargo_error": None,
                                  "sr_error": "wrong tool"}), file=stream)
            with self.assertRaisesRegex(ValueError, "inconsistent resolution error"):
                collect(plan, plan["jobs"], root, root / "out")

    def test_build_evidence(self):
        """Two successful tools still need a lock digest. Identical reports must not repeat the CSV."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            plan = selection("build", ["linux-x64", "windows-x64"])
            self.assertEqual(label(plan), "build_top-2_linux-x64+windows-x64_1234567")
            rows = [dict(project=p, cargo="pass", sr="pass", issues=[]) for p in plan["projects"]]
            for job in plan["jobs"]:
                part = root / ("part-" + job["id"])
                part.mkdir()
                (part / "rows.jsonl").write_text("\n".join(map(json.dumps, rows)))
            with self.assertRaisesRegex(ValueError, "lock digest"):
                collect(plan, plan["jobs"][:1], root, root / "out")
            for part in root.glob("part-*"):
                (part / "rows.jsonl").write_text("\n".join(json.dumps(r | dict(lock=LOCK)) for r in rows))
            with redirect_stdout(None):
                report(plan, root, root / "out")
            summary = json.loads((root / "out/summary.json").read_text())
            self.assertNotIn("migration_failures", summary)
            self.assertEqual(summary["results"]["build-windows-x64"]["files"], ["build-linux-x64/results.csv"])
            self.assertEqual([p.name for p in (root / "out").rglob("*") if p.is_file() and p.suffix != ".md"
                              and p.suffix != ".json"], ["results.csv"])

    def test_warning_and_blocked_export(self):
        """A warning on an equivalent export must not hide a second project's failed export."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            plan = selection("migration", ["linux-x64"])
            part = root / "part-migration-linux-x64-0"
            part.mkdir()
            rows = [
                dict(project="a 1.0.0", imported=True, exported=True, equivalent=True, workspaces=["."],
                     issues=[dict(workspace=".", issues=[dict(stage="import", diagnostic=dict(severity="warning", message="Untranslated setting"))])]),
                dict(project="b 2.0.0", imported=True, exported=False, equivalent=False, workspaces=["."],
                     issues=[dict(workspace=".", issues=[dict(stage="export", diagnostic=dict(severity="error", message="Missing lock"))])]),
            ]
            (part / "rows.jsonl").write_text("\n".join(map(json.dumps, rows)))
            with redirect_stdout(None):
                report(plan, root, root / "out")
            summary = json.loads((root / "out/summary.json").read_text())
            self.assertEqual((summary["complete"], summary["findings"], summary["migration_failures"]), (True, 2, 1))
            retained = [json.loads(line) for line in (root / "out/issues.jsonl").read_text().splitlines()]
            self.assertEqual(retained, [rows[1], rows[0]])
            text = (root / "out/summary.md").read_text()
            self.assertLess(text.index("Missing lock"), text.index("Untranslated setting"))


if __name__ == "__main__":
    unittest.main()
