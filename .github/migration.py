"""Compare the Cargo view of a disposable checkout before import and after export."""
from collections import Counter
import json
from pathlib import Path

from benchmark import graph


def metadata(data, tree):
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
    for package, (features, bindings) in graph(data, tree).items():
        result[package + "/enabled"] = features
        result[package + "/bindings"] = bindings
    return result


def differences(before, after):
    """For sorted collections, retain additions and removals with their multiplicity."""
    for field in sorted(before.keys() | after.keys()):
        left, right = before.get(field), after.get(field)
        if field in before and field in after and left == right:
            continue
        if isinstance(left, dict) and isinstance(right, dict):
            keys = {k for k in left.keys() & right.keys() if left[k] == right[k]}
            left, right = ({k: v for k, v in side.items() if k not in keys} for side in (left, right))
        elif isinstance(left, list) and isinstance(right, list) and not field.endswith("/publish"):
            a, b = (Counter(json.dumps(item, sort_keys=True) for item in side) for side in (left, right))
            left, right = ([json.loads(item) for item in side.elements()] for side in (a - b, b - a))
        yield {"field": field, "before": left, "after": right}


def workspaces(tree, cargo, run, results):
    """Ask Cargo which manifests each workspace owns. Account for every remaining manifest."""
    manifests = sorted(tree.rglob("Cargo.toml"), key=lambda p: (len(p.parts), p))
    if not manifests:
        raise ValueError("No Cargo.toml in the selected project")
    if len(manifests) == 1 and manifests[0].parent == tree:
        return [tree]
    roots, members = set(), set()
    for manifest in manifests:
        if manifest in members:
            continue
        issues = []
        try:
            data = run([cargo, "metadata", "--no-deps", "--format-version", "1"], manifest.parent, "discover", issues)
            if data is not None:
                root = Path(data["workspace_root"]).resolve()
                owned = {Path(p["manifest_path"]).resolve() for p in data["packages"]}
                if not root.is_relative_to(tree) or (manifest.parent != root and manifest.resolve() not in owned):
                    raise ValueError("Cargo did not identify a workspace in the checkout for this manifest")
                roots.add(root)
                members.update(owned)
                members.add(root / "Cargo.toml")
                continue
        except (OSError, ValueError, KeyError) as error:
            issues.append({"stage": "discover", "error": str(error)})
        results.append(dict(workspace=manifest.parent.relative_to(tree).as_posix(), unavailable=True, issues=issues))
    return sorted(roots)


def migrate(tree, cargo, sr, run):
    results = []
    for root in workspaces(tree, cargo, run, results):
        item = {"workspace": root.relative_to(tree).as_posix(), "issues": []}
        results.append(item)
        issues = item["issues"]

        def invoke(stage, command):
            try:
                return run(command, root, stage, issues)
            except (OSError, ValueError, KeyError) as error:
                item["unavailable"] = True
                issues.append({"stage": stage, "error": str(error)})
                return None

        def native(stage, args, manifest):
            events = invoke(stage, [*sr, "--format", "json", *args])
            if events is None:
                return False
            if not any(event.get("type") == stage and event.get("file") == manifest for event in events):
                item["unavailable"] = True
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
        changes = list(differences(metadata(original, root), metadata(exported, root)))
        item["equivalent"] = not changes
        if changes:
            issues.append({"stage": "compare", "changes": changes})
    return results
