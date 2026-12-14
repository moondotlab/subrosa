"""Dispatch the Rust plan to native hosts. A host builds one candidate and runs one project at a time."""
import argparse
import base64
import contextlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import zipfile

sys.dont_write_bytecode = True
from benchmark import EXE, ROOT, Host, Project, Refusal, bind, coverage, read, require, save


def machine():
    os_name = {"Darwin": "macos", "Windows": "windows", "Linux": "linux"}[platform.system()]
    arch = {"x86_64": "x64", "amd64": "x64", "arm64": "arm64", "aarch64": "arm64"}[platform.machine().lower()]
    return f"{os_name}-{arch}"


def executable(host, revision):
    out = host.out
    binary = out / ("sr" + EXE)
    receipt = out / "binaries.json"
    if receipt.exists():
        saved = read(receipt)["candidate"]
        require(saved["revision"] == revision and host.digest(binary) == [saved["exe_sha256"]],
                "Candidate executable differs from its receipt")
    else:
        if "SUBROSA_BENCH_ARCHIVE" in os.environ:
            archive = Path(os.environ["SUBROSA_BENCH_ARCHIVE"]).resolve()
        else:
            require(host.run(["git", "rev-parse", "HEAD"]).strip() == revision,
                    "Supply SUBROSA_BENCH_ARCHIVE for a different candidate revision")
            host.run([host.xtask, "dist", "build"], seconds=3600, log=out / "dist.log")
            archive, = [f for f in (ROOT / "target/dist/release").iterdir() if f.name.endswith((".tar.gz", ".zip"))]
        name = archive.name.removesuffix(".tar.gz").removesuffix(".zip")
        digest, = host.digest(archive)
        require(Path(str(archive) + ".revision").read_text().strip() == revision and
                Path(str(archive) + ".sha256").read_text().split()[0] == digest.removeprefix("sha256:"),
                "Mismatched archive receipt")
        if archive.suffix == ".zip":
            with zipfile.ZipFile(archive) as bundle:
                binary.write_bytes(bundle.read(name + "/sr.exe"))
        else:
            with tarfile.open(archive, "r:gz") as bundle:
                with bundle.extractfile(name + "/sr") as source, binary.open("wb") as target:
                    shutil.copyfileobj(source, target)
        binary.chmod(0o755)
        saved = dict(revision=revision, archive=archive.name, archive_sha256=digest, exe_sha256=host.digest(binary)[0])
    version = host.run([binary, "--version"]).strip()
    require(f"({revision})" in version, f"Wrong executable revision. {version}")
    bind(receipt, {"candidate": saved | {"version": version}})
    return binary


def preflight(host, plan):
    info = json.loads(host.run([host.xtask, "lab", "machine"]))
    require(machine() == plan["host"], "Native host mismatch")
    if sys.platform == "darwin":
        require("AC Power" in info["power"], "The Mac requires AC power")
        ram = int(info["memory_bytes"])
    else:
        ram = int(re.search(r"\d+", info["memory"])[0]) * 1024
    require(ram >= (plan["minimum_ram_gib"] - 1) * 2**30, "Insufficient native RAM")
    require(int(info["cores"]) >= plan["jobs"], "Insufficient CPU allocation")
    if os.name == "nt":
        require("windows-msvc" in info["rustc"], "Windows requires MSVC")
    if sys.platform == "linux":
        require(os.environ.get("SUBROSA_BENCH_CGROUP"), "Linux requires a delegated workload cgroup")
    host.jobs = plan["jobs"]
    host.env["TMP" if os.name == "nt" else "TMPDIR"] = str(host.temp)
    if os.name == "nt":
        host.env["TEMP"] = str(host.temp)
    require(len(str(host.temp)) < 65, "Choose a shorter private temporary directory")
    return info


def requirements(host, p):
    if shutil.disk_usage(host.temp).free < p["disk_gib"] * 2**30:
        raise RuntimeError(f"{p['project']} needs {p['disk_gib']} GiB of free space")
    cargo = host.run(["rustup", "which", "--toolchain", p["compiler"], "cargo"]).strip()
    host.run([cargo, "-V"])
    if p["project"] == "bun" and "SUBROSA_BENCH_BUN" not in os.environ:
        raise RuntimeError("Bun needs its pinned vendor and codegen directory in SUBROSA_BENCH_BUN")
    if p["project"] == "hd-lang":
        host.run(["rustup", "which", "--toolchain", p["compiler"], "clippy-driver"])
    native = {}
    if sys.platform == "linux":
        for library in {"bevy": ["alsa", "libudev", "wayland-client"], "zed": ["xkbcommon", "fontconfig", "openssl"]}.get(p["project"], []):
            native[library] = host.run(["pkg-config", "--modversion", library]).strip()
    return native


@contextlib.contextmanager
def exclusive():
    # One driver owns a native host. The OS releases the lock on interruption.
    with (Path.home() / ".subrosa-lab.lock").open("a+b") as file:
        if os.name == "nt":
            import msvcrt
            msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(file, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield


def observe(host):
    path = host.out / "observer.json"
    if path.exists():
        return
    control = {}
    for mode in ("off", "on"):
        folder = host.out / "observer" / mode
        folder.mkdir(parents=True, exist_ok=True)
        host.run([host.xtask, "lab", "sample", folder, "30", mode, host.temp, "--", host.temp, "--",
                  host.sr, "--version"])
        control[mode] = read(folder / "measurement.json")
        require(control[mode]["status"] == ["ok"], "Observer control failed")
    save(path, control)


def native(host, plan, driver, candidate):
    out = host.out
    out.mkdir(parents=True, exist_ok=True)
    bind(out / "plan.json", plan)
    with exclusive(), tempfile.TemporaryDirectory(prefix="sr-", dir=ROOT.anchor if os.name == "nt" else "/tmp") as tmp:
        host.temp = Path(tmp)
        info = preflight(host, plan)
        bind(out / "host.json", info)
        accepted = []
        for p in plan["projects"]:
            try:
                accepted.append((p, requirements(host, p)))
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{p['project']} blocked. {error}", file=sys.stderr)
                save(out / p["project"] / "failure.json", {"status": "setup", "reason": str(error)})
        if not accepted:
            raise RuntimeError("No project passed preflight")
        host.sr = executable(host, candidate)
        bind(out / "host-run.json", dict(driver=driver, source=candidate, machine=info, host=plan["host"],
             jobs=host.jobs, minutes_budget=host.minutes, driver_sha256=host.digest(host.xtask)[0],
             candidate=read(out / "binaries.json")["candidate"]))
        observe(host)
        failed = len(accepted) != len(plan["projects"])
        for p, libraries in accepted:
            dest = out / p["project"]
            failure = dest / "failure.json"
            try:
                with tempfile.TemporaryDirectory(dir=host.temp) as scratch:
                    project = Project(host, p, Path(scratch))
                    project.libraries = libraries
                    project.execute()
                failure.unlink(missing_ok=True)
                expected = {s["comparison"] for s in p["steps"] if s["score"]}
                failed |= coverage(dest, p) != expected
            except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
                failed = True
                print(f"{p['project']} blocked. {error}", file=sys.stderr)
                save(failure, {"status": "policy" if isinstance(error, Refusal) else "setup", "reason": str(error)})
        if failed:
            raise RuntimeError(f"Incomplete coverage. See {out}")


def main(args):
    driver = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True, timeout=10).strip()
    dirty = subprocess.check_output(["git", "status", "--porcelain"], text=True, timeout=15)
    require(not dirty, f"Commit the driver and use a clean checkout. Changed files\n{dirty[:1600]}")
    candidate = os.getenv("SUBROSA_BENCH_CANDIDATE", driver)
    require(re.fullmatch("[0-9a-f]{40}", candidate), "Use a full candidate commit")
    subprocess.run(["git", "merge-base", "--is-ancestor", candidate, driver], check=True, timeout=10)
    selection = [args.projects, args.comparisons, args.hosts]
    plan = json.loads(subprocess.check_output([args.xtask, "lab", "run", *selection, "--plan"], timeout=30))
    base = Path(os.getenv("SUBROSA_BENCH_BASELINES", Path.home() / ".local/state/subrosa/qualification" / f"lab-{driver}")).resolve()
    targets = {p["host"]: p for p in plan["hosts"]}
    local = machine() if args.local or args.hosts == "macos-arm64" and machine() == args.hosts else None
    remote = set(targets) - {local}
    require(not args.local or local in targets, "The requested local platform does not match this machine")
    if "macos-arm64" in remote and not os.getenv("SUBROSA_BENCH_MAC"):
        raise RuntimeError("No configured macOS host. Include --local on an Arm64 Mac or set SUBROSA_BENCH_MAC.")
    if remote:
        lanes = ROOT / "scripts/remote/lanes.sh"
        require(lanes.is_file() and (Path.home() / "dev-machines/dev-machine").is_file(),
                "Remote hosts require the native lanes launcher and dev-machine")
        require(candidate == driver, "Remote native builds use a single clean candidate and driver revision")
    failures = []
    for name, entry in targets.items():
        minutes = int(os.getenv("SUBROSA_BENCH_MINUTES", entry["deadline_minutes"]))
        require(1 <= minutes <= 30 * 24 * 60, "Invalid host budget")
        out = base / name
        print(f"{name} results in {out}", flush=True)
        try:
            if name in remote:
                subprocess.run([lanes, driver, out, "lab", name, args.projects, args.comparisons, str(minutes)],
                               timeout=minutes * 60 + 600, check=True)
            else:
                host = Host(args.xtask, out, minutes)
                host.minutes = minutes
                native(host, entry, driver, candidate)
        except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as failure:
            failures.append(f"{name} {failure}")
            if not (out / "plan.json").exists():
                save(out / "plan.json", entry)
            if read(out / "plan.json") == entry and not (out / "host-run.json").exists():
                save(out / "failure.json", {"status": "setup", "reason": str(failure)})
        finally:
            if (out / "plan.json").exists():
                subprocess.run([sys.executable, ROOT / ".github/benchmark-report.py", "--summary", out],
                               check=True, timeout=120)
    if failures:
        raise RuntimeError("\n".join(failures))


def guest(projects, phases, host, minutes):
    # Windows ephemeral sessions do not export the Linux archive. Stream the same evidence on every host.
    base = ROOT / "benchmark_results/lab"
    env = dict(os.environ, SUBROSA_BENCH_BASELINES=str(base), SUBROSA_BENCH_MINUTES=minutes)
    try:
        return subprocess.call(["cargo", "xtask", "lab", "run", projects, phases, host, "--local"], env=env,
                               timeout=int(minutes) * 60)
    finally:
        folder = base / host
        for file in folder.rglob("*.json"):
            print("LAB", file.relative_to(folder).as_posix(), base64.b64encode(file.read_bytes()).decode(), flush=True)


def receive(folder):
    with (folder / "lane.log").open(encoding="utf-8", errors="replace") as log:
        for line in log:
            if line.startswith("LAB "):
                _, path, payload = line.split()
                require(re.fullmatch(r"[a-zA-Z0-9_-]+(?:/[a-zA-Z0-9_-]+)*[.]json", path), "Bad evidence path")
                bind(folder / path, json.loads(base64.b64decode(payload, validate=True)))
    require((folder / "plan.json").is_file(), "No native receipt. See " + str(folder / "lane.log"))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--guest"]:
        sys.exit(guest(*sys.argv[2:]))
    if sys.argv[1:2] == ["--receive"]:
        try:
            sys.exit(receive(Path(sys.argv[2])))
        except (OSError, ValueError) as failure:
            sys.exit(str(failure))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("xtask", type=Path)
    parser.add_argument("projects")
    parser.add_argument("comparisons")
    parser.add_argument("hosts")
    parser.add_argument("--local", action="store_true")
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    try:
        main(parser.parse_args())
    except KeyboardInterrupt:
        sys.exit("Comparison interrupted. The completed measurements remain in the result directory.")
    except (RuntimeError, ValueError, OSError, subprocess.SubprocessError) as failure:
        sys.exit(str(failure))
