"""Compare the Cargo view of a disposable checkout before import and after export."""
import json
import tomllib

from benchmark import graph


def metadata(text, tree):
    data = json.loads(text)
    members = set(data["workspace_members"])
    result = {"members": sorted(members), "defaults": sorted(data["workspace_default_members"])}
    for package in data["packages"]:
        if package["id"] not in members:
            continue
        key = package["id"]
        for field in ("publish", "edition", "rust_version", "links", "features"):
            result[key + "/" + field] = package[field]
        for field in ("targets", "dependencies"):
            result[key + "/" + field] = sorted(package[field], key=lambda item: json.dumps(item, sort_keys=True))
    for package, bindings in graph(data, tree).items():
        result[package + "/bindings"] = bindings
    return result


def workspaces(tree):
    """Include nested workspace roots, even when the outer workspace excludes them."""
    manifests = sorted(tree.rglob("Cargo.toml"))
    roots = []
    for file in manifests:
        if file.parent == tree:
            roots.append(tree)
            continue
        try:
            manifest = tomllib.loads(file.read_text(encoding="utf-8"))
        except ValueError:
            # Ask Cargo about a malformed nested manifest separately. Preserve the other workspace results.
            roots.append(file.parent)
        else:
            if "workspace" in manifest:
                roots.append(file.parent)
    if not roots:
        roots = [file.parent for file in manifests]
    if not roots:
        raise ValueError("No Cargo.toml in the selected project")
    return roots


def migrate(tree, cargo, sr, execute):
    results = []
    for root in workspaces(tree):
        item = {"workspace": root.relative_to(tree).as_posix(), "issues": []}
        results.append(item)
        issues = item["issues"]

        def invoke(stage, command, *, with_status=False):
            try:
                return execute(command, root, with_status=with_status)
            except (OSError, RuntimeError) as error:
                if isinstance(error, OSError):
                    item["unavailable"] = True
                issues.append({"stage": stage, "error": str(error)})
                return None

        def native(stage, args, manifest):
            result = invoke(stage, [*sr, "--format", "json", *args], with_status=True)
            if result is None:
                return False
            status, text = result
            events = [json.loads(line) for line in text.splitlines() if line]
            rejected = False
            for event in events:
                if event["type"] == "diagnostic" and event["severity"] in ("error", "warning"):
                    issues.append({"stage": stage, "diagnostic": event})
                    rejected |= event["severity"] == "error"
            if rejected:
                return False
            if status:
                issues.append({"stage": stage, "error": f"sr exited {status} without an error diagnostic"})
                return False
            if not any(event["type"] == stage and event["file"] == manifest for event in events):
                issues.append({"stage": stage, "error": "Missing root manifest in the command result"})
                return False
            return True

        args = [cargo, "metadata", "--format-version", "1", "--all-features"]
        locked = (root / "Cargo.lock").is_file()
        original = invoke("baseline", [*args, "--locked"] if locked else args)
        item["imported"] = native("import", ["import"], "subrosa.toml")
        if not item["imported"]:
            continue
        item["exported"] = native("export", ["export", "--locked"], "Cargo.toml")
        if not item["exported"]:
            continue
        exported = invoke("read export", [*args, "--locked"])
        if original is None or exported is None:
            continue
        before, after = metadata(original, root), metadata(exported, root)
        changes = [{"field": key, "before": before.get(key), "after": after.get(key)}
                   for key in sorted(before.keys() | after.keys())
                   if key not in before or key not in after or before[key] != after[key]]
        item["equivalent"] = not changes
        if changes:
            issues.append({"stage": "compare", "changes": changes})
    return results
