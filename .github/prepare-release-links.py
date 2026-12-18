"""Match the retained link outputs to the rehearsal. Keep the private objects out of the upload."""

import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

from release_links import MAP_LIMIT, inventory_row, size, visit_images


def unpack(target, remaining):
    # Accept data files only. Never restore links, permissions or duplicate paths.
    owner = target.replace("-linux-musl", "-linux-gnu")
    bundle = Path("private") / ("link-inputs-" + owner) / (target + ".tar.gz")
    with tarfile.open(bundle, "r|gz") as archive:
        for index, member in enumerate(archive):
            if index >= 1 << 20:
                raise ValueError("too many files in the link inputs")
            if member.isdir():
                continue
            path = Path(member.name)
            if not member.isfile() or path.parts[:1] != (target,) or ".." in path.parts:
                raise ValueError("expected regular files below the link input directory")
            if not 0 <= member.size <= remaining:
                raise ValueError("the link inputs exceed 8 GiB")
            remaining -= member.size
            dest = Path("inputs") / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            with archive.extractfile(member) as source, dest.open("xb") as copy:
                shutil.copyfileobj(source, copy)
    return remaining


def inventory(source, origins):
    rows = []
    for row in source.read_text(encoding="ascii").splitlines():
        key, kind, digest, _, _, _, library, _ = row.split(" ")
        if kind == "unknown":
            info = origins.get(digest)
            if info is None and library != "-":
                info = origins.get(library)
            if info is None:
                raise ValueError(f"missing reviewed source for {digest} in SUBROSA_LINK_ORIGINS")
            row = inventory_row(key, digest, *info)
        rows.append(row)
    return ("\n".join(rows) + "\n").encode("ascii")


def match(target, release, origins):
    private = Path("inputs") / target
    public = Path("links") / target
    public.mkdir()
    top = "subrosa-" + target
    windows = target.endswith("-windows-msvc")
    binary = private / ("sr.exe" if windows else "sr")
    archive = Path("publish") / (top + (".zip" if windows else ".tar.gz"))
    line = subprocess.check_output(
        ["tools/xtask", "sha256", archive], text=True, timeout=60
    )
    digest = line.split()[0].removeprefix("sha256:")
    checksum = archive.with_name(archive.name + ".sha256")
    if checksum.read_text() != f"{digest}  {archive.name}\n":
        raise ValueError(f"archive checksum mismatch for {target}")

    with (zipfile.ZipFile(archive) if windows else tarfile.open(archive, "r:gz")) as data:
        entry = data.open if windows else data.extractfile
        with entry(top + "/RELEASE") as record:
            if record.read(128) != release:
                raise ValueError(f"wrong release for {target}")
        with entry(top + "/" + binary.name) as image, binary.open("rb") as original:
            for _ in range(0, size(binary, 4 << 30), 1 << 20):
                if image.read(1 << 20) != original.read(1 << 20):
                    raise ValueError(f"the retained executable differs for {target}")
            if image.read(1):
                raise ValueError(f"the retained executable is short for {target}")

    def stage(name, limit):
        source = private / name
        size(source, limit)
        # Preserve the original map, including runner and SDK paths. Reject personal home directories.
        if name.endswith(".map") and re.search(
            rb"[/\\](?:users|home)[/\\](?!(?:runner|runneradmin|ubuntu|administrator|public)[/\\])",
            source.read_bytes(),
            re.IGNORECASE,
        ):
            raise ValueError(f"unexpected user directory in {name}")
        if name.endswith(".inventory"):
            (public / name).write_bytes(inventory(source, origins))
        else:
            shutil.copyfile(source, public / name)
        return source

    def plan(file, name, triple):
        for suffix in (".map", ".inventory", ".calls"):
            evidence = name + ".note" + suffix
            if suffix != ".calls" or (private / evidence).exists():
                stage(evidence, MAP_LIMIT if suffix == ".map" else 32 << 20)
        print(target, file.name, name, triple)

    visit_images(binary, target, stage, plan)


if __name__ == "__main__":
    if any(key.endswith(("_SIGNING_KEY", "_TRANSPORT_KEY")) for key in os.environ):
        sys.exit("keep keys out of link preparation")
    origins = json.loads(os.environ.get("SUBROSA_LINK_ORIGINS") or "{}")
    remaining = 8 << 30
    Path("inputs").mkdir()
    Path("links").mkdir()
    for target in (
        "aarch64-apple-darwin",
        "aarch64-unknown-linux-gnu",
        "aarch64-unknown-linux-musl",
        "x86_64-unknown-linux-gnu",
        "x86_64-unknown-linux-musl",
        "x86_64-pc-windows-msvc",
    ):
        remaining = unpack(target, remaining)
        match(target, (sys.argv[1] + "\n").encode(), origins)
