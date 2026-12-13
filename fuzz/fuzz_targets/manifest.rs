//! Manifest fuzz target. The first byte decides the input's role. Below 0x80, the byte modulo 3 selects a native
//! manifest role. Zero selects a lone package root. One selects a workspace root. Two selects its one member. The
//! input stays whole. Each seed starts with a TOML byte: a tab for 0, `[` or a newline for 1, and `#` for 2. The
//! engine loads each file through the production manifest query. A high bit selects Cargo import.
//! Tags 0x81 and 0x82 select deny.toml and .cargo/audit.toml. Other Cargo tags select Cargo.toml.
//! Each diagnostic labels only spans inside its source, on character boundaries.

#![no_main]

use std::{fs, path::PathBuf, sync::LazyLock};

use subrosa::{
    diagnostic::Diagnostic,
    engine::Engine,
    ops::import::import,
    project::{self, Root},
    sys::rt::Runtime,
};

/// The new scratch project `kind` of this process for one input. The input removes it at its end.
fn scratch(kind: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sr-fuzz-manifest-{}-{kind}", std::process::id()));
    fs::create_dir_all(&dir).expect("scratch directory");
    dir
}

/// The runtime of each input of this process. Rust never drops a static. It drops a `thread_local!` value of the main
/// thread at the exit of the process. On Windows, that exit first ends each worker thread, so the drop waits for them
/// with no end.
static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().expect("fuzz runtime"));

fn run(data: &[u8]) {
    let diagnostics = match data.first() {
        Some(&byte) if byte >= 0x80 => cargo(byte, &data[1..]),
        first => native(first.map_or(0, |byte| byte % 3), data),
    };
    for diagnostic in &diagnostics {
        let Some(source) = &diagnostic.source else {
            assert!(diagnostic.labels.is_empty(), "labels without a source: {diagnostic:?}");
            continue;
        };
        for label in &diagnostic.labels {
            assert!(
                source.text.get(label.span.clone()).is_some(),
                "{} label {:?} is outside `{}` or splits a character",
                diagnostic.code,
                label.span,
                source.name
            );
        }
    }
}

fn native(role: u8, data: &[u8]) -> Vec<Diagnostic> {
    let dir = scratch("native");
    if role == 2 {
        fs::create_dir(dir.join("m")).expect("scratch directory");
        fs::write(dir.join("subrosa.toml"), "[workspace]\nmembers = [\"m\"]\n").expect("writable scratch");
        fs::write(dir.join("m/subrosa.toml"), data).expect("writable scratch");
    } else {
        fs::write(dir.join("subrosa.toml"), data).expect("writable scratch");
    }
    let root = Root {
        dir: dir.as_path().into(),
        workspace: role != 0,
        trial: None,
        deps: false,
    };
    let result = RUNTIME
        .run(async |context| project::load_in(context, &mut Engine::new(context, Default::default()), &root).await);
    fs::remove_dir_all(&dir).expect("removable scratch");
    result.err().unwrap_or_default()
}

fn cargo(role: u8, data: &[u8]) -> Vec<Diagnostic> {
    let dir = scratch("cargo");
    let manifest = if matches!(role, 0x81 | 0x82) {
        let policy = if role == 0x81 {
            "deny.toml"
        } else {
            fs::create_dir(dir.join(".cargo")).expect("scratch directory");
            ".cargo/audit.toml"
        };
        fs::write(dir.join(policy), data).expect("writable scratch");
        fs::write(dir.join("lib.rs"), []).expect("writable scratch");
        b"[package]\nname='app'\nversion='1.0.0'\nedition='2021'\n[lib]\npath='lib.rs'\n"
    } else {
        data
    };
    fs::write(dir.join("Cargo.toml"), manifest).expect("writable scratch");
    let set = [("index", ""), ("dist", ""), ("offline", "true")].map(|(key, value)| (key.to_owned(), value.to_owned()));
    let result = RUNTIME.run(async |context| import(context, &dir, &Default::default(), &set).await);
    fs::remove_dir_all(&dir).expect("removable scratch");
    result.map_or_else(|errors| errors, |imported| imported.report)
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| run(data));
