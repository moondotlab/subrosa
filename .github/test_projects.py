"""Exercise the same selection and report paths that Actions uses."""
import gzip
import json
from pathlib import Path
import tempfile
import unittest

from projects import assigned, collect, matrix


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


if __name__ == "__main__":
    unittest.main()
