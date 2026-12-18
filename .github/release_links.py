"""Visit the release executable and its distinct embedded tracers in receipt order."""

import base64
import mmap
import re
import stat

MAP_LIMIT = 128 << 20


def inventory_row(key, digest, kind, origin, package, version, archive, license_name):
    def encode(value):
        return base64.b64encode(value.encode()).decode("ascii")

    if (
        kind not in ("rust", "system", "native")
        or not re.fullmatch(r"[a-zA-Z0-9_-]+", package)
        or not re.fullmatch(r"[0-9a-f]{64}", archive)
    ):
        raise ValueError(f"invalid source metadata for {digest}")
    return " ".join(
        [key, kind, digest, encode(origin), package, encode(version), archive, encode(license_name)]
    )


def size(path, limit):
    info = path.lstat()
    if not stat.S_ISREG(info.st_mode) or not 0 < info.st_size <= limit:
        raise ValueError(f"expected a regular file of at most {limit} bytes at {path}")
    return info.st_size


def visit_images(binary, target, component, check):
    size(binary, 4 << 30)
    check(binary, "sr", target)
    tracers = [("tracer", target)]
    platform, _, abi = target.rpartition("-")
    if platform.endswith("-linux") and abi in ("gnu", "musl"):
        tracers = [("tracer", platform + "-gnu"), ("tracer-musl", platform + "-musl")]
    spans = []
    with (
        binary.open("rb") as f,
        mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as image,
    ):
        for name, target in tracers:
            file = component(name, 64 << 20)
            length = file.stat().st_size
            check(file, name, target)
            with (
                file.open("rb") as data,
                mmap.mmap(data.fileno(), 0, access=mmap.ACCESS_READ) as tracer,
            ):
                offset = image.find(tracer)
            if offset <= 0 or any(
                offset < end and start < offset + length for start, end in spans
            ):
                raise ValueError(
                    f"the release does not contain a distinct copy of {name}"
                )
            spans.append((offset, offset + length))
