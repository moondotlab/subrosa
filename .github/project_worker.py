"""Run project comparisons in private directories. Keep diagnostics only for unsuccessful commands."""
from concurrent.futures import ThreadPoolExecutor, as_completed
import gzip
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile
import tomllib

from benchmark import stop
from benchmark_checks import EXE, ROOT
from migration import migrate

INDEX = "https://github.com/rust-lang/crates.io-index.git"
XTASK = Path(os.environ.get("XTASK", ROOT / "target/debug" / ("xtask" + EXE)))
CHANNEL = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
# The worker never passes workflow tokens, control files or compiler overrides to a project.
ENV = {k: v for k, v in os.environ.items() if k.upper() in {
    "PATH", "HOME", "USER", "USERPROFILE", "SYSTEMROOT", "COMSPEC", "PATHEXT", "TMPDIR", "TMP", "TEMP",
    "LOCALAPPDATA", "APPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)", "PROGRAMDATA", "RUSTUP_HOME",
    "LANG", "LC_ALL", "SDKROOT", "DEVELOPER_DIR", "INCLUDE", "LIB", "LIBPATH",
}}
ENV.update(RUSTUP_TOOLCHAIN=CHANNEL, RUSTUP_AUTO_INSTALL="0", CARGO_TERM_COLOR="never",
           GIT_TERMINAL_PROMPT="0", GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")


def execute(command, cwd=ROOT, seconds=900, env=ENV):
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err, subprocess.Popen(
        command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=out, stderr=err, start_new_session=os.name != "nt"
    ) as proc:
        try:
            proc.wait(timeout=seconds)
        except subprocess.TimeoutExpired as exc:
            stop(proc)
            raise TimeoutError(f"{Path(command[0]).name} exceeded {seconds} seconds") from exc
        except BaseException:
            stop(proc)
            raise
        if proc.returncode:
            stream = err if err.tell() else out
            stream.seek(max(0, stream.tell() - 8192))
            raise RuntimeError(f"{Path(command[0]).name} exited {proc.returncode}\n{stream.read().decode(errors='replace')}")
        if out.tell() > 256 * 1024**2:
            raise RuntimeError(f"{Path(command[0]).name} exceeded the 256 MiB output limit")
        out.seek(0)
        return out.read().decode().strip()


def checkout(url, commit, dest):
    execute(["git", "init", "-q", dest])
    execute(["git", "fetch", "-q", "--depth=1", "--no-tags", url, commit], dest, 1800)
    execute(["git", "checkout", "-q", "--detach", "FETCH_HEAD"], dest, 600)
    if execute(["git", "rev-parse", "HEAD"], dest) != commit:
        raise ValueError("Git returned another revision")


def source(plan, project, work):
    tree = work / "project"
    if "local" in plan:
        shutil.copytree(plan["local"], tree, symlinks=True, ignore=shutil.ignore_patterns(".git", "target"))
    elif "repository" in plan:
        checkout(plan["repository"], project.split()[-1], tree)
    else:
        execute([XTASK, "compat", "unpack", *project.split(), work])
        # The registry store protects its contents. Only this disposable copy can change.
        for file in tree.rglob("*"):
            if not file.is_symlink():
                file.chmod(file.stat().st_mode | stat.S_IWUSR)
    for file in tree.rglob("*"):
        if file.is_symlink() and not file.resolve().is_relative_to(tree):
            raise ValueError(f"Link leaves the project at {file.relative_to(tree)}")
    return tree


def build(row, tree, cargo, sr, env, cutoff):
    lock = tree / "Cargo.lock"
    if not lock.exists():
        execute([cargo, "-Zunstable-options", "generate-lockfile", "--publish-time", cutoff], tree, env=env)
    row["lock"] = execute([XTASK, "sha256", lock]).split()[0]
    native = tree.with_name("native")
    shutil.copytree(tree, native, symlinks=True)
    for tool, command, directory in (("cargo", [cargo], tree), ("sr", sr, native)):
        try:
            execute([*command, "build", "--locked"], directory, 1800, env)
            row[tool] = "pass"
        except TimeoutError as error:
            row[tool] = "timeout"
            row["issues"].append({"stage": tool, "error": str(error)})
        except (OSError, RuntimeError) as error:
            row[tool] = "failed" if isinstance(error, RuntimeError) else "unavailable"
            row["issues"].append({"stage": tool, "error": str(error)})


def compare(plan, operation, project, sysroot, jobs):
    row = {"project": project, "issues": []}
    try:
        with tempfile.TemporaryDirectory() as temp:
            work = Path(temp).resolve()
            tree = source(plan, project, work)
            cargo = sysroot / "bin" / ("cargo" + EXE)
            env = ENV | {"PATH": str(cargo.parent) + os.pathsep + ENV["PATH"], "CARGO_HOME": str(work / "home"),
                         "CARGO_BUILD_JOBS": str(jobs), "SUBROSA_JOBS": str(jobs)}
            sr = [ROOT / "target/debug" / ("sr" + EXE), "--set", f"store={work / 'store'}", "--set", "dist=",
                  "--set", f"toolchains.stable={sysroot}", "--set", f"toolchains.{CHANNEL}={sysroot}"]
            if operation == "build":
                build(row, tree, cargo, sr, env, plan["published"])
            else:
                # Import reports Cargo and rustup overrides as project settings. Give both tools a private
                # default home. The explicit sysroot above still supplies the pinned compiler.
                home = work / "home"
                home.mkdir()
                env["CARGO_HOME"] = str(home / ".cargo")
                native = {k: v for k, v in env.items() if not k.startswith(("CARGO_", "RUSTUP_", "SUBROSA_"))}
                native.update(HOME=str(home), USERPROFILE=str(home))

                def run(command, cwd):
                    return execute(command, cwd, env=env if command[0] == cargo else native)

                results = migrate(tree, cargo, sr, run)
                for stage in ("imported", "exported", "equivalent"):
                    row[stage] = all(item.get(stage, False) for item in results)
                row["issues"] = [item for item in results if item["issues"]]
            # Temporary checkout paths do not identify the input on another host.
            row = json.loads(json.dumps(row).replace(json.dumps(str(work))[1:-1], "<work>"))
    except (ValueError, RuntimeError, OSError) as error:
        row["unavailable"] = True
        row["issues"].append({"stage": "prepare", "error": str(error)})
    return row


def packages(plan, operation, projects, out):
    execute(["cargo", "build", "--locked", "--quiet", "--workspace", "--bin", "xtask", "--bin", "sr"], seconds=1800)
    sysroot = Path(execute(["rustc", "--print", "sysroot"]))
    cores = os.cpu_count() or 1
    workers = min(len(projects), max(1, cores // 2), 8)
    unavailable = 0
    with (out / "rows.jsonl").open("w", encoding="utf-8") as log, ThreadPoolExecutor(workers) as pool:
        pending = [pool.submit(compare, plan, operation, project, sysroot, cores // workers) for project in projects]
        for count, future in enumerate(as_completed(pending), 1):
            row = future.result()
            unavailable += int(row.get("unavailable", False))
            print(json.dumps(row, separators=(",", ":")), file=log, flush=True)
            if count % 25 == 0 or count == len(projects):
                print(f"{operation} completed {count} of {len(projects)}", flush=True)
    if unavailable:
        raise RuntimeError(f"Cannot prepare {unavailable} projects. See the report for the affected inputs.")


def resolution(plan, out):
    tool = ROOT / "tools/resolve-compare"
    execute(["cargo", "build", "--quiet", "--locked", "--release"], tool, 3600)
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        index = work / "index"
        checkout(INDEX, plan["index"], index)
        args = [tool / "target/release/resolve-compare", "campaign", index, work, "--differences",
                "--threads", str(min(16, os.cpu_count() or 1)), "--bound", "10", "--minutes", "600"]
        if plan["projects"]:
            roots = work / "selected.txt"
            roots.write_text("".join(project + "\n" for project in plan["projects"]), encoding="utf-8")
            args += ["--roots", roots]
        try:
            execute(args, seconds=11 * 3600)
        finally:
            if (work / "summary.json").is_file():
                shutil.copyfile(work / "summary.json", out / "summary.json")
                with (work / "differences.jsonl").open("rb") as src, gzip.open(out / "differences.jsonl.gz", "wb") as dst:
                    shutil.copyfileobj(src, dst)
