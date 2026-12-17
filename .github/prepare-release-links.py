"""Match the retained link outputs to the rehearsal. Keep the private objects out of the upload."""

import os
import re
import shutil
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

from release_links import size, visit_images


def unpack():
    # Accept data files only. Never restore links, permissions or duplicate paths.
    Path("inputs").mkdir()
    remaining = 8 << 30
    with tarfile.open("inputs.tar.gz", "r|gz") as archive:
        for index, member in enumerate(archive):
            if index >= 1 << 20:
                raise ValueError("too many files in the link inputs")
            if member.isdir():
                continue
            path = Path(member.name)
            if not member.isfile() or path.is_absolute() or ".." in path.parts:
                raise ValueError("expected regular files below the link input directory")
            if not 0 <= member.size <= remaining:
                raise ValueError("the link inputs exceed 8 GiB")
            remaining -= member.size
            dest = Path("inputs") / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            with archive.extractfile(member) as source, dest.open("xb") as copy:
                shutil.copyfileobj(source, copy)


def match(target, release):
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
        # The published map must keep its original bytes. Reject absolute and parent paths.
        if name.endswith(".map") and re.search(
            rb"(?:^|\s)(?:[A-Za-z]:)?[/\\]|(?:^|[\s/\\])\.\.[/\\]", source.read_bytes()
        ):
            raise ValueError(f"expected relative paths within the link directory in {name}")
        shutil.copyfile(source, public / name)
        return source

    def plan(file, name, triple):
        for suffix in (".map", ".inventory", ".calls"):
            evidence = name + ".note" + suffix
            if suffix != ".calls" or (private / evidence).exists():
                stage(evidence, 32 << 20)
        print(target, file.name, name, triple)

    visit_images(binary, target, stage, plan)


if __name__ == "__main__":
    if any(key.endswith("_SIGNING_KEY") for key in os.environ):
        sys.exit("keep signing keys out of link preparation")
    unpack()
    Path("links").mkdir()
    for target in (
        "aarch64-apple-darwin",
        "aarch64-unknown-linux-gnu",
        "aarch64-unknown-linux-musl",
        "x86_64-unknown-linux-gnu",
        "x86_64-unknown-linux-musl",
        "x86_64-pc-windows-msvc",
    ):
        match(target, (sys.argv[1] + "\n").encode())
