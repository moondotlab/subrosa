//! Offline structural policy on a checkout that cannot type check.

use super::{Scratch, json::Json, records};

/// The policy must report each authored match once. A type error, a comment and a macro body cannot change the ranges.
#[test]
fn native_lint_checks_unbuilt_source() {
    let scratch = Scratch::new("native-lint");
    scratch.write(
        "subrosa.toml",
        "[package]\nname='fixture'\n[lints]\n'workspace::a'='deny'\n",
    );
    scratch.write("src/lib.rs", "#[allow(dead_code)]\nfn a() {}\n#[expect(dead_code)]\nfn b() { missing(); }\n// #[allow(dead_code)]\nmacro_rules! m { () => { #[allow(dead_code)] fn f() {} }; }\n");
    scratch.write("subrosa.rules", "v1 workspace::a attribute allow => Use an expectation.\nv1 workspace::b attribute expect without(reason) => Give a reason.\n");
    let args = ["lint", "--offline", "--format", "json"];
    let (code, out) = scratch.sr_in("native", &args);
    assert_eq!(code, Some(1), "{out}");
    let lines = records(&out, "lint");
    let [line] = lines.as_slice() else { panic!("{out}") };
    let result = Json::parse(line);
    let [file] = result.get("files").items() else {
        panic!("{out}")
    };
    assert_eq!(file.get("path").text(), "src/lib.rs");
    assert_eq!(
        file.get("findings"),
        &Json::parse(
            r#"[{"rule":"workspace::a","level":"deny","start":0,"end":19},{"rule":"workspace::b","level":"warn","start":30,"end":50}]"#
        )
    );
    assert_eq!(scratch.sr_in("native", &args), (code, out));
    let (code, out) = scratch.sr_in(
        "native",
        &[
            "lint",
            "src/lib.rs",
            "--example",
            "workspace::a",
            "--expect",
            "0..19",
            "--offline",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, Some(0), "{out}");
    let (code, out) = scratch.sr_in(
        "native",
        &[
            "lint",
            "src/lib.rs",
            "--example",
            "workspace::a",
            "--offline",
            "--format",
            "json",
        ],
    );
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("SR8104"), "{out}");
}

/// An expectation on a module must consume only the child's match. A child edit must invalidate the parent report.
#[test]
fn native_lint_links_module_expectations() {
    let scratch = Scratch::new("lint-links");
    scratch.write("subrosa.toml", "[package]\nname='fixture'\n");
    scratch.write(
        "subrosa.rules",
        "v1 workspace::a attribute allow => Use an expectation.\n",
    );
    scratch.write(
        "src/lib.rs",
        "#[cfg_attr(any(), expect(workspace::a, reason = \"case\"))]\nmod child;\n",
    );
    scratch.write("src/child.rs", "#[allow(unused)] fn f() {}");
    let args = ["lint", "--offline", "--format", "json"];
    let (code, out) = scratch.sr_in("native", &args);
    assert_eq!(code, Some(0), "{out}");
    let result = Json::parse(&out);
    let [child, parent] = result.get("files").items() else {
        panic!("{out}")
    };
    assert_eq!(child.get("path").text(), "src/child.rs");
    assert_eq!(parent.get("path").text(), "src/lib.rs");
    assert!(
        child.get("findings").items().is_empty() && parent.get("findings").items().is_empty(),
        "{out}"
    );
    scratch.write("src/child.rs", "fn f() {}");
    let (code, out) = scratch.sr_in("native", &args);
    assert_eq!(code, Some(0), "{out}");
    assert_eq!(
        Json::parse(&out).get("files").items()[1].get("findings"),
        &Json::parse(
            r#"[{"rule":"sr::unfulfilled_expectation","level":"warn","start":0,"end":57,"expected":"workspace::a"}]"#
        )
    );
}

/// Cargo trials must check source without probing rustc. A second process must reuse the completed check.
#[test]
fn native_lint_trial_never_selects_a_build_toolchain() {
    let scratch = Scratch(super::scratch::Scratch::new("lint-trial").unwrap());
    scratch.write(
        "Cargo.toml",
        "[package]\nname='sample'\nversion='1.0.0'\nedition='2024'\n",
    );
    scratch.write("src/lib.rs", "pub fn f() { missing(); }\n");
    let trace = scratch.0.parent().unwrap().join("lint-trace.json");
    let check = || {
        let (code, out) = scratch.sr_in(
            "native",
            &[
                "lint",
                "--format",
                "json",
                "--offline",
                "--trace",
                trace.to_str().unwrap(),
            ],
        );
        assert_eq!(code, Some(0), "{out}");
        let log = std::fs::read_to_string(&trace).unwrap();
        assert!(!log.contains(r#""cat":"process""#), "{log}");
        (out, log.contains(r#""name":"NativeLint","cat":"query""#))
    };
    let (out, ran) = check();
    let result = Json::parse(&out);
    assert_eq!(result.get("complete"), &Json::Bool(true));
    assert_eq!(result.get("files").items()[0].get("path").text(), "src/lib.rs");
    assert!(ran);
    assert_eq!(check(), (out, false));
}

/// A return expression from an included file is valid Rust. Removing the call must invalidate that grammar choice.
#[test]
fn native_lint_uses_the_expression_at_an_include_site() {
    let scratch = Scratch(super::scratch::Scratch::new("lint-expression").unwrap());
    scratch.write(
        "Cargo.toml",
        "[package]\nname='sample'\nversion='1.0.0'\nedition='2024'\n",
    );
    scratch.write("src/lib.rs", "fn value() -> Option<u8> { include!(\"value.rs\") }");
    scratch.write("src/value.rs", "Some(1)");
    let args = ["lint", "--format", "json", "--offline"];
    let (code, out) = scratch.sr_in("native", &args);
    assert_eq!(code, Some(0), "{out}");
    assert_eq!(
        Json::parse(&out).get("files").items()[1].get("path").text(),
        "src/value.rs"
    );
    scratch.write("src/lib.rs", "// include!(\"value.rs\")\nfn value() {}");
    let (code, out) = scratch.sr_in("native", &args);
    assert_eq!(code, Some(1), "{out}");
    let diagnostics = records(&out, "diagnostic");
    let [line] = diagnostics.as_slice() else {
        panic!("{out}")
    };
    assert_eq!(
        Json::parse(line).get("message").text(),
        "src/value.rs at 0..4 — expected item"
    );
}
