//! The campaign rejects invalid worker counts before it changes a report.

use std::{fs, process::Command};

/// A campaign needs at least one worker. Its slots must fit in a Rust slice.
/// Zero workers used to report success. An oversized count could erase a previous report before failing.
#[test]
fn invalid_worker_counts_fail_before_a_worker_starts() {
    let root = std::env::temp_dir().join(format!("sr-campaign-layout-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let index = root.join("index");
    fs::create_dir(&index).unwrap();
    fs::write(
        index.join("app"),
        r#"{"name":"app","vers":"1.0.0","deps":[],"features":{},"cksum":"0000000000000000000000000000000000000000000000000000000000000000","yanked":false}
"#,
    )
    .unwrap();
    for (length, reason) in [
        (0, "a campaign needs at least one worker"),
        (isize::MAX as usize / 32 + 1, "shared mapping exceeds the address space"),
        (usize::MAX / 32 + 2, "shared mapping exceeds the address space"),
    ] {
        let output = root.join(length.to_string());
        fs::create_dir(&output).unwrap();
        let report = output.join("roots.jsonl");
        fs::write(&report, b"previous report\n").unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_resolve-compare"))
            .arg("campaign")
            .arg(&index)
            .arg(&output)
            .args(["--threads", &length.to_string()])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert_eq!(
            String::from_utf8(result.stderr).unwrap().trim_end(),
            format!("resolve-compare: {reason}")
        );
        assert_eq!(fs::read(&report).unwrap(), b"previous report\n");
        assert!(!output.join("summary.txt").exists());
    }
    fs::remove_dir_all(root).unwrap();
}

/// The compact report covers older non-yanked versions and keeps only differences.
/// A latest-only selection would hide the unsatisfied dependency of the oldest release.
#[test]
fn compact_report_preserves_an_old_failure_and_excludes_the_yanked_release() {
    use serde_json::{Value, json};

    let root = std::env::temp_dir().join(format!("sr-campaign-versions-{}", std::process::id()));
    let index = root.join("index");
    fs::create_dir_all(&index).unwrap();
    let package = |version: &str, yanked: bool, deps: Value| {
        json!({
            "name": "app", "vers": version, "deps": deps, "features": {},
            "cksum": "0".repeat(64), "yanked": yanked
        })
    };
    let missing = json!([{
        "name": "absent", "req": "^1", "features": [], "optional": false,
        "default_features": true, "target": null, "kind": "normal"
    }]);
    let old = package("1.0.0", false, missing.clone());
    let yanked = package("1.0.1", true, missing);
    let current = package("1.0.2", false, json!([]));
    fs::write(index.join("app"), format!("{old}\n{yanked}\n{current}\n")).unwrap();
    let out = root.join("report");
    let run = Command::new(env!("CARGO_BIN_EXE_resolve-compare"))
        .arg("campaign")
        .arg(&index)
        .arg(&out)
        .args(["--differences", "--threads", "1"])
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(0), "{}", String::from_utf8_lossy(&run.stderr));
    let read = |name| serde_json::from_slice::<Value>(&fs::read(out.join(name)).unwrap()).unwrap();
    let summary = read("summary.json");
    assert_eq!(summary["counts"], json!({"equal": 1, "both fail": 1}));
    assert_eq!(summary["complete"], true);
    let failure = read("differences.jsonl");
    assert_eq!(failure["root"], "app 1.0.0");
    assert_eq!(failure["class"], "both fail");
    for tool in ["sr_error", "cargo_error"] {
        assert!(failure[tool].as_str().unwrap().contains("absent"), "{failure}");
    }
    assert!(!out.join("roots.jsonl").exists());
    // An exact selection still needs the renamed development dependency. An unrelated invalid line must stay out.
    fs::write(index.join("unrelated"), "invalid\n").unwrap();
    let mut consumer = package("1.0.0", false, old["deps"].clone());
    consumer["name"] = json!("consumer");
    consumer["deps"][0]["kind"] = json!("dev");
    consumer["deps"][0]["package"] = json!("app");
    consumer["deps"][0]["req"] = json!("=1.0.2");
    fs::write(index.join("consumer"), consumer.to_string()).unwrap();
    let selection = root.join("selected.txt");
    fs::write(&selection, "consumer 1.0.0\n").unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_resolve-compare"))
        .arg("campaign")
        .arg(&index)
        .arg(&out)
        .args(["--differences", "--roots"])
        .arg(selection)
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(0), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(read("summary.json")["counts"], json!({"equal": 1}));
    assert_eq!(fs::read(out.join("differences.jsonl")).unwrap(), b"");
    fs::remove_dir_all(root).unwrap();
}
