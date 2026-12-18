"""Record the origin of each retained link input. Run without signing or transport credentials."""

import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from functools import cache
from pathlib import Path

from release_links import inventory_row, size, visit_images


def output(*args):
    return subprocess.check_output(args, text=True, timeout=90).strip()


def sha(path):
    tool = "target/debug/xtask" + (".exe" if os.name == "nt" else "")
    return output(tool, "sha256", path).split()[0].removeprefix("sha256:")


@cache
def manifest(file):
    with file.open("rb") as data:
        return tomllib.load(data)


def apple_stub(file, temp):
    sdk = next(p for p in file.parents if p.suffix == ".sdk")
    xcode = next(p for p in sdk.parents if p.suffix == ".app")
    settings = sdk / "SDKSettings.json"
    version = json.loads(settings.read_bytes())["Version"]
    version += ".0" * (2 - version.count("."))
    archive = temp / "stub.tar"
    with tarfile.open(archive, "w") as tar:
        for item in (file, settings, xcode / "Contents/Resources/en.lproj/License.pdf"):
            tar.add(item, str(item.relative_to(xcode)), recursive=False)
    return (
        "system", "Apple-Xcode/SDK/" + file.name, "apple-sdk", version,
        sha(archive), "LicenseRef-Apple-Xcode-SDK",
    )


def origin(name, file, member, rustlib, source, temp):
    if not member and file.name.startswith(name + ".") and file.name.endswith(".rcgu.o"):
        where = "." if name == "sr" else "tracer"
        package = manifest(Path(where) / "Cargo.toml")["package"]
        return "rust", where, package["name"], package["version"], source, package["license"]
    if not member and file.suffix == ".tbd" and sys.platform == "darwin":
        return apple_stub(file.resolve(strict=True), temp)
    if member and file.suffix == ".rlib":
        target = file.parent.parent.name
        expected = rustlib / target / "lib"
        # LLD stores a Windows path under the root of its reproduction archive, without the drive colon.
        if file.parent != expected and not (
            os.name == "nt" and file.parent.match(str(expected.relative_to(expected.anchor)))
        ):
            return None
        crate = file.name.removeprefix("lib").partition("-")[0]
        folder = "compiler-builtins/compiler-builtins" if crate == "compiler_builtins" else crate
        cargo = rustlib / "src/rust/library" / folder / "Cargo.toml"
        if not cargo.is_file():
            return None
        package = manifest(cargo)["package"]
        if not isinstance(package.get("license"), str):
            return None
        std = manifest(rustlib / "multirust-channel-manifest.toml")["pkg"]["rust-std"]
        component = std["target"][target]
        version = package["version"] if crate == "compiler_builtins" else std["version"].split()[0]
        return "system", component["xz_url"], crate, version, component["xz_hash"], package["license"]
    return None


def review_label(file, member):
    # Show the library and tool versions without publishing a runner's home or checkout path.
    parts = [
        part for part in file.parts
        if re.fullmatch(r"[0-9]+(?:[.][0-9]+)+|sysroot_linux-[\w.-]+|nightly-[0-9-]+", part)
    ]
    parts.append(file.name)
    if member:
        parts.append(Path(member).name)
    return re.sub(r"[^a-zA-Z0-9_.()+/-]", "_", "/".join(parts))[:256]


@cache
def library_digest(target, name, file, temp):
    if os.name != "nt" or file.is_absolute():
        return sha(file)
    # The COFF reader resolved this member inside LLD's reproduction archive.
    bundle = Path("target/dist") / target / (name + ".tar")
    size(bundle, 512 << 20)
    with tarfile.open(bundle, "r:") as archive:
        entry = archive.getmember(file.as_posix())
        if not entry.isfile() or not 0 < entry.size <= 256 << 20:
            raise ValueError("invalid library in the Windows link inputs")
        copy = temp / "library"
        with archive.extractfile(entry) as data:
            copy.write_bytes(data.read(entry.size))
        return sha(copy)


def collect(target, temp, rustlib, source):
    folder = Path("target/dist/inputs") / target
    missing = set()
    packages = set()

    def record(_, name, triple):
        index = folder / (name + ".inputs")
        size(index, 32 << 20)
        rows = []
        for line in index.read_text(encoding="utf-8").splitlines():
            key, digest, spelling = line.split("\t")
            path, member = spelling[:-1].rsplit("(", 1) if spelling.endswith(")") else (spelling, None)
            file = Path(path)
            info = origin(name, file, member, rustlib, source, temp)
            if info:
                rows.append(inventory_row(key, digest, *info))
                packages.add((triple, info[2], info[3], info[5]))
            else:
                library = library_digest(target, name, file, temp) if member else "-"
                rows.append(f"{key} unknown {digest} - - - {library} -")
                missing.add((triple, name, review_label(file, member), digest, library))
        (folder / (name + ".note.inventory")).write_bytes(("\n".join(rows) + "\n").encode("ascii"))

    def component(name, limit):
        path = folder / name
        size(path, limit)
        return path

    binary = folder / ("sr.exe" if target.endswith("-windows-msvc") else "sr")
    visit_images(binary, target, component, record)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as report:
        print(f"### Link sources for {target}", file=report)
        for item in sorted(packages):
            print("- " + " ".join(item), file=report)
        if missing:
            print("Review each input below. The last columns give the object and library SHA-256 digests.", file=report)
            for item in sorted(missing):
                print("- " + " ".join(item), file=report)
                print("Review link input", *item)
    dest = Path("target/dist/private")
    dest.mkdir(exist_ok=True)
    with tarfile.open(dest / (target + ".tar.gz"), "x:gz", compresslevel=1) as archive:
        archive.add(folder, target)


if __name__ == "__main__":
    if any(k.endswith(("_SIGNING_KEY", "_TRANSPORT_KEY")) for k in os.environ):
        sys.exit("keep credentials out of link collection")
    rustlib = Path(output("rustc", "--print", "sysroot")) / "lib/rustlib"
    with tempfile.TemporaryDirectory() as scratch:
        temp = Path(scratch)
        archive = temp / "source.tar"
        output("git", "archive", "--format=tar", "--output", archive, os.environ["GITHUB_SHA"])
        source = sha(archive)
        for target in sys.argv[1:]:
            collect(target, temp, rustlib, source)
