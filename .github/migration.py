"""Check one pinned Cargo project in a disposable checkout, without benchmark edits or timing."""
import json
import os
from pathlib import Path
import shlex
import sys
import tempfile
import tomllib

from benchmark import Host, Project, build_args, check_update, graph, read, resolve_args, save
from benchmark_checks import ROOT, Incorrect, check_cases, require, verify_build


def metadata(text, tree):
    data = json.loads(text)
    members = set(data["workspace_members"])
    packages = {}
    for package in data["packages"]:
        if package["id"] in members:
            targets = sorted((t["name"], t["kind"], t["crate_types"], t["test"], t["doctest"])
                             for t in package["targets"])
            packages[package["id"]] = {"publish": package["publish"], "targets": targets}
    return {
        "members": data["workspace_members"],
        "defaults": data["workspace_default_members"],
        "packages": packages,
        "graph": graph(data, tree),
    }


def compare(project):
    p, tree, out = project.p, project.stock, project.out
    lock = tree / "Cargo.lock"
    deny = tree / "deny.toml"
    policy = deny.read_bytes() if deny.is_file() else None
    env = project.environment(project.work)

    def run(stage, native, args, **extra):
        command = [*project.tool(project.work, native), *args]
        with (out / "commands.txt").open("a") as commands:
            print(stage, shlex.join(map(str, command)), file=commands)
        print(stage, flush=True)
        return project.run(command, tree, extra=env | extra, log=out / (stage + ".log"), seconds=900)

    def cargo_graph(stage):
        data = metadata(run(stage, False, ["metadata", "--locked", "--offline", "--format-version", "1"]), tree)
        save(out / (stage + ".json"), data)
        return data

    def product(stage, native):
        # Neither Cargo build can reuse the other build or an output from Subrosa.
        target = tree / "target" if native else project.work / stage
        extra = {} if native else {"CARGO_TARGET_DIR": str(target)}
        run(stage + "-build", native, build_args(p, "build", native, project.jobs, ""), **extra)
        result = verify_build(p, target / "debug", tree, "", "", project.work / (stage + "-probe"),
                              project.cargo.with_name("rustc"), project.run)
        text = run(stage + "-test", native, build_args(p, "test", native, project.jobs, ""), **extra)
        events = [json.loads(line) for line in text.splitlines() if line.startswith("{")]
        tests = check_cases(p, native, events, text, "")
        save(out / (stage + ".json"), {"product": result, "tests": tests})
        return result, tests

    def update(stage, native):
        args = resolve_args(p, "update", native)
        args.remove("--offline")
        run(stage, native, args)
        if native:
            run(stage + "-export", True, ["export", "--locked"])
        check_update(project.original, lock.read_bytes(), p["unicode_ident"])
        run(stage + "-fetch", False, ["fetch", "--locked"])
        return cargo_graph(stage + "-graph")

    run("baseline-fetch", False, ["fetch", "--locked"])
    original = cargo_graph("baseline-graph")
    expected = product("baseline", False)
    updated = update("baseline-update", False)
    lock.write_bytes(project.original)
    project.run(["git", "diff", "--exit-code", "HEAD"], tree)

    run("import", True, ["import"])
    require(lock.read_bytes() == project.original, "Import changed Cargo.lock")
    run("native-fetch", True, ["fetch", "--locked"])
    settings = tomllib.loads((tree / "subrosa.toml").read_text()).get("policy", {})
    required = "supply-chain" in settings.get("required", [])
    if policy is not None:
        supply = settings.get("supply-chain", {})
        require(required and supply.get("scope") == "full-lock", "Import lost the required full-lock policy")
        require(supply.get("cargo-policy", {}).get("deny.toml", "").encode() == policy,
                "Import lost the original deny.toml")

    # Collect both diagnostics when an unreviewed exception blocks audit and export.
    failures = []
    if required:
        try:
            run("policy", True, ["audit"])
        except RuntimeError as error:
            failures.append(f"Policy failed. {error}")
    try:
        text = run("import-export-check", True, ["export", "--check", "--offline"])
        require(any(r["type"] == "export-check" and r["applies"] for r in map(json.loads, text.splitlines())),
                "The export check covered no tracked file")
    except (RuntimeError, Incorrect) as error:
        failures.append(f"Export check failed. {error}")
    if failures:
        raise RuntimeError("\n".join(failures))

    require(product("native", True) == expected, "The native product or named test differs from Cargo")
    run("export", True, ["export", "--locked", "--offline"])
    project.run(["git", "diff", "HEAD"], tree, log=out / "export.patch")
    run("export-check", True, ["export", "--check", "--offline"])
    require(lock.read_bytes() == project.original, "Export changed Cargo.lock")
    if policy is not None:
        require(deny.read_bytes() == policy, "Export changed deny.toml")
    require(cargo_graph("export-graph") == original, "Export changed Cargo metadata")
    require(product("returned", False) == expected, "The exported product or named test differs from Cargo")
    require(update("native-update", True) == updated, "The exported dependency update differs from Cargo")


def main(out):
    scope, = read(out / "plan.json")["hosts"][0]["projects"]
    host = Host(ROOT / "target/debug/xtask", out, 60)
    host.sr = ROOT / "target/debug/sr"
    host.jobs = min(4, len(os.sched_getaffinity(0)))
    host.env = {k: v for k, v in host.env.items() if not k.startswith(("GITHUB_", "ACTIONS_", "RUNNER_"))}
    with tempfile.TemporaryDirectory(dir=os.environ["RUNNER_TEMP"]) as work:
        project = Project(host, scope, Path(work))
        project.cargo = Path(host.run(["rustup", "which", "--toolchain", scope["compiler"], "cargo"]).strip())
        project.inputs = dict(candidate=host.run(["git", "rev-parse", "HEAD"]).strip(), scope=scope,
                              cargo=host.run([project.cargo, "-V"]).strip(), jobs=host.jobs)
        project.checkout()
        save(project.out / "inputs.json", project.inputs)
        compare(project)
        print(f"Cargo migration passed for {scope['project']} at {scope['revision']}")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
