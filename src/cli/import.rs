//! `sr import`: writes native manifests and a lock for a Cargo workspace and prints the report.

use std::{
    fmt::Write as _,
    io::{self, IsTerminal, Read, Write},
    path::Path,
    time::{Duration, Instant},
};

use super::{
    EXIT_FAILED, Environment, Failed, Format,
    args::Parsed,
    lock,
    query::inputs,
    records,
    term::{count, duration},
};
use crate::{
    diagnostic::{Severity, and},
    format::json::Writer,
    ops::import,
    project::import::Class,
    sys::rt,
};

/// `sr import`. `sr import --check` writes nothing, and reports the copy that it imported into.
pub(super) async fn run(
    runtime: &rt::Context,
    parsed: &Parsed,
    format: Format,
    environment: Environment,
    (stdout, stderr): (&mut impl Write, &mut String),
) -> Result<(), Failed> {
    let started = Instant::now();
    let inputs = inputs(parsed)?;
    let timed = parsed.flag("trial");
    let check = timed || parsed.flag("check");
    let apply = parsed.flag("apply-fixes");
    if check && apply {
        let error = crate::diagnostic::Diagnostic::error("SR0004", "`--apply-fixes` requires a writable import")
            .help("run `sr import --apply-fixes` after the preview");
        return Err((vec![error], super::EXIT_USAGE));
    }
    let (imported, copied, trial) = match check {
        true => {
            let checked = import::preview(runtime, Path::new("."), &inputs.env, &inputs.set, timed).await;
            let checked = checked.map_err(|errors| (errors, EXIT_FAILED))?;
            (checked.imported, Some((checked.copied, checked.copy)), checked.trial)
        }
        false => {
            let choose: Option<fn(&[String]) -> bool> = if apply {
                Some(|_| true)
            } else if format == Format::Human
                && io::stdin().is_terminal()
                && io::stderr().is_terminal()
                && std::env::var_os("CI").is_none()
            {
                Some(confirm)
            } else {
                None
            };
            let imported = import::with_fixes(runtime, Path::new("."), &inputs.env, &inputs.set, choose).await;
            (imported.map_err(|errors| (errors, EXIT_FAILED))?, None, Vec::new())
        }
    };
    let mut line = Writer::new();
    let failed = imported.report.iter().any(|line| line.severity == Severity::Error);
    // A check or a failed import writes no file.
    for (verb, file) in imported
        .written
        .iter()
        .chain(&imported.locks)
        .map(|file| ("wrote", file))
        .chain(imported.fixed.iter().map(|file| ("applied fix to", file)))
        .filter(|_| !check && !failed)
    {
        // A closed output ends the results. It is not a failure.
        let written = match format {
            Format::Human => writeln!(stdout, "{verb} {file}"),
            Format::Json => records::line(stdout, &mut line, |w| {
                w.key("type");
                w.string("import");
                w.key("file");
                w.string(file);
            }),
        };
        if written.is_err() {
            break;
        }
    }
    if let (Some(((files, bytes), wall)), Format::Json) = (copied, format) {
        drop(records::line(stdout, &mut line, |w| {
            w.key("type");
            w.string("copy");
            w.key("files");
            w.u64(files);
            w.key("bytes");
            w.u64(bytes);
            w.key("wall");
            w.u64(crate::sys::rt::micros(wall));
        }));
    }
    for diagnostic in &imported.report {
        super::report(stderr, stdout, diagnostic, format, environment);
    }
    lock::report(&imported.resolved, true, format, environment, (stdout, stderr));
    match format {
        Format::Human if !trial.is_empty() => {
            if timed {
                stderr.push_str("Trial in a private copy, with an empty store\n");
            }
            for phase in &trial {
                let time = duration(phase.wall);
                writeln!(stderr, "  {:<16}{time:>7}   {}", phase.name, counted(phase)).unwrap_or_default();
            }
        }
        Format::Human => {}
        Format::Json => {
            for phase in &trial {
                let [first, second] = match phase.name {
                    "fetch" => ["sources", "components"],
                    _ => ["compiled", "reused"],
                };
                let values = [
                    ("wall", rt::micros(phase.wall)),
                    ("cpu", rt::micros(phase.cpu)),
                    (first, phase.counts.0 as u64),
                    (second, phase.counts.1 as u64),
                ];
                drop(records::line(stdout, &mut line, |w| {
                    w.key("type");
                    w.string("trial");
                    w.key("phase");
                    w.string(phase.name);
                    for (key, value) in values {
                        w.key(key);
                        w.u64(value);
                    }
                    if let Some(file) = &phase.file {
                        w.key("file");
                        w.string(file);
                    }
                    if phase.failed {
                        w.key("failed");
                        w.bool(true);
                    }
                }));
            }
        }
    }
    // The summary counts the lines of each class but the defects, which are errors.
    let [unsupported, boundary, facility] = [Class::Unsupported, Class::Boundary, Class::Facility].map(|class| {
        (imported.report.iter())
            .filter(|line| Class::of(line.code) == Some(class))
            .count()
    });
    match format {
        Format::Human => {
            let locks = match imported.locks.len() {
                0 => String::new(),
                written => format!(" and {}", count(written, "lock")),
            };
            let (what, done) = match check {
                true => ("import check", ", not written"),
                false if failed => ("import", ", not written"),
                false => ("import", " written"),
            };
            stderr.push_str(&cargo_line(&imported));
            // The summary line ends stderr.
            let facilities = match facility {
                1 => "1 native facility".to_owned(),
                facility => format!("{facility} native facilities"),
            };
            writeln!(
                stderr,
                "Finished {what} in {} · {}{locks}{done} · {unsupported} unsupported, {boundary} at a boundary, \
                 {facilities}",
                duration(started.elapsed()),
                count(imported.written.len(), "manifest")
            )
            .unwrap_or_default();
        }
        Format::Json => drop(records::line(stdout, &mut line, |w| {
            w.key("type");
            w.string("report");
            w.key("written");
            w.bool(!check && !failed);
            for (key, value) in [
                ("manifests", imported.written.len()),
                ("locks", imported.locks.len()),
                ("unsupported", unsupported),
                ("boundary", boundary),
                ("facility", facility),
            ] {
                w.key(key);
                w.u64(value as u64);
            }
            for (key, files) in [("cargo", &imported.cargo), ("exported", &imported.exported)] {
                w.key(key);
                w.strings(files);
            }
        })),
    }
    if failed {
        return Err((Vec::new(), EXIT_FAILED));
    }
    Ok(())
}

/// A terminal user has two minutes to accept the listed edits. EOF or a closed terminal declines them.
fn confirm(files: &[String]) -> bool {
    let mut out = io::stderr().lock();
    for file in files {
        if writeln!(out, "  {file}").is_err() {
            return false;
        }
    }
    if write!(out, "Apply these fixes? [y/N] ")
        .and_then(|()| out.flush())
        .is_err()
    {
        return false;
    }
    drop(out);
    let (send, reply) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut answer = String::new();
        let accepted = io::BufRead::read_line(&mut io::stdin().lock().take(16), &mut answer).is_ok()
            && matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes");
        // The prompt can expire while the terminal waits for input.
        send.send(accepted).unwrap_or(());
    });
    reply.recv_timeout(Duration::from_secs(120)).unwrap_or(false)
}

/// Name the Cargo files that import writes and those it leaves unchanged.
fn cargo_line(imported: &import::Imported) -> String {
    fn named<'a>(files: impl Iterator<Item = &'a str>) -> String {
        let mut manifests = 0_usize;
        let mut names = Vec::new();
        for file in files {
            if Path::new(file).file_name() == Some("Cargo.toml".as_ref()) {
                manifests += 1;
            } else {
                names.push(format!("`{file}`"));
            }
        }
        if manifests > 0 {
            names.insert(0, format!("{manifests} `Cargo.toml`"));
        }
        and(&names)
    }

    let (cargo, exported) = (&imported.cargo, &imported.exported);
    if exported.is_empty() {
        return format!(
            "Import leaves {} unchanged. Keep the files that your tools use.\n",
            named(cargo.iter().map(String::as_str))
        );
    }
    let removed =
        cargo.iter().any(|file| file == "rust-toolchain") && exported.iter().any(|file| file == "rust-toolchain.toml");
    let kept = named(
        cargo
            .iter()
            .filter(|file| !exported.contains(file) && !(removed && *file == "rust-toolchain"))
            .map(String::as_str),
    );
    // Name the file that the user had before the export replaced it.
    let over = exported.iter().map(|file| match file.as_str() {
        "rust-toolchain.toml" if removed && !cargo.contains(file) => "rust-toolchain",
        name => name,
    });
    let mut line = format!(
        "Import writes {} from `subrosa.toml`. `sr ci` rejects changes to tracked exports. \
         Run `sr audit` to check the full lock, including `Cargo.lock` when present. \
         Add `supply-chain` to `[policy] required` to enforce the check before builds.",
        named(over)
    );
    if removed {
        line.push_str(" `rust-toolchain.toml` takes the place of `rust-toolchain`.");
    }
    if !kept.is_empty() {
        write!(line, " Import leaves {kept} unchanged.").unwrap_or_default();
    }
    line + "\n"
}

/// What a phase of the trial counted, for people. The second worktree also counts each
/// output that it reused from the store.
fn counted(phase: &import::Phase) -> String {
    let (first, second) = phase.counts;
    let counts = match (phase.name, &phase.file) {
        ("fetch", _) => format!("{}, {}", count(first, "source"), count(second, "toolchain component")),
        ("second worktree", _) => format!("{first} compiled, {second} reused"),
        (_, Some(file)) => format!("{first} compiled · {file}"),
        _ => format!("{first} compiled"),
    };
    if phase.failed {
        format!("failed · {counts}")
    } else {
        counts
    }
}
