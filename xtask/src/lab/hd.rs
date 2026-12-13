//! The hd-lang benchmarks use the default workspace members in a Cargo checkout, with two jobs.
//! The release pair measures builds. The deep group measures an edit through its selected test.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use super::{
    BUILD, Cost, Json, ProcessSpec, Status, Summary, Turns, bench, cargo_binary, cargo_command, check_tree, completed,
    named, ran, read, scratch, spec, sr_command, sr_toolchain, step, timed, write,
};

struct Edit {
    file: &'static str,
    changes: &'static [(&'static str, &'static str)],
}

impl Edit {
    fn apply(&self, tree: &Path) -> Result<(), String> {
        let path = tree.join("crates").join(self.file);
        let mut text = read(&path)?;
        for &(before, after) in self.changes {
            if text.matches(before).count() != 1 {
                return Err(format!("expected one edit site in {}", path.display()));
            }
            text = text.replace(before, after);
        }
        write(path, text)
    }
}

const LEAF: Edit = Edit {
    file: "hd_command/src/lib.rs",
    changes: &[("error: {message}", "error V: {message}")],
};

const KEYWORD: &str = r#"Class::Keyword => "keyword","#;
const SYNTAX: Edit = Edit {
    file: "hd_syntax/src/highlight.rs",
    changes: &[(KEYWORD, r#"Class::Keyword => "keyword-v","#)],
};

/// Rustup can already have the pinned release under its stable channel.
fn installed(pin: &str) -> Result<(PathBuf, &str), String> {
    match crate::run::installed_cargo(pin) {
        Ok(cargo) => Ok((cargo, pin)),
        Err(missing) => {
            let version = crate::run::probe("rustup", &["run", "stable", "rustc", "--version"])?;
            if version.split_whitespace().nth(1) != Some(pin) {
                return Err(missing);
            }
            Ok((crate::run::installed_cargo("stable")?, "stable"))
        }
    }
}

pub(super) fn run(sr: &Path, summary: &mut Summary, deep: bool, from: Option<&str>) -> Result<(), String> {
    let first = match from {
        None => 0,
        Some(name) => CASES
            .iter()
            .position(|case| case.edit.file.split('/').next() == Some(name))
            .ok_or_else(|| format!("unknown hd-lang edit crate {name}"))?,
    };
    let project = bench::checkout("hd-lang")?;
    let pin = bench::project_toolchain(&project)?;
    let (cargo, channel) = if deep {
        installed(&pin)?
    } else {
        let cargo = cargo_binary(&pin)?;
        bench::prepare_components("hd-lang", &project, &pin, false)?;
        (cargo, pin.as_str())
    };
    summary.version("cargo", &cargo)?;
    let compiler = sr_toolchain(&cargo, &pin);
    let mut work = scratch("hd-lang")?;
    bench::with_trees(&project, 2, bench::Checkout::Worktree, |trees| {
        let [stock, trial] = trees else {
            return Err("hd-lang requires two worktrees".to_owned());
        };
        let home = work.join("home");
        let store = work.join("store");
        let mut args = vec!["--locked", "-j", "2"];
        // The Windows process implementation uses tokio::fs without enabling the feature at this revision.
        if cfg!(windows) {
            args.extend(["--features", "tokio/fs"]);
        }
        let cargo = |verb: &str| cargo_command(&cargo, channel, stock, &home, &[verb]);
        let subrosa = |verb: &str| {
            sr_command(
                sr,
                trial,
                (&store, &compiler),
                &["--set", "dist=", "--format", "json", verb],
            )
        };
        if deep {
            for tree in trees {
                LEAF.apply(tree)?;
                for case in CASES.iter().take(first) {
                    case.edit.apply(tree)?;
                }
            }
        }
        let mut base = cargo("build");
        let mut candidate = sr_command(sr, trial, (&store, &compiler), &["--set", "dist=", "build"]);
        for (name, command) in [
            ("hd-lang Cargo seed", &mut base),
            ("hd-lang Subrosa seed", &mut candidate),
        ] {
            command.args(&args);
            if deep {
                eprintln!("── {name}");
                timed(command, BUILD)?;
            } else {
                step(name, command)?;
            }
        }
        let executable = Path::new("debug").join(format!("hd{}", std::env::consts::EXE_SUFFIX));
        let stock_bin = stock.join("target").join(&executable);
        let binary = trial_binary(trial, &executable)?;
        let stock_files = [stock.join("target"), home.clone()];
        let trial_files = [
            trial.join("target"),
            store.with_added_extension("cargo-home"),
            store.clone(),
        ];
        let retained = [stock_files.as_slice(), trial_files.as_slice()];
        if deep {
            let pair = |flags: &[&str]| {
                [
                    Workflow::new(stock, &stock_bin, cargo, flags, true),
                    Workflow::new(trial, &binary, subrosa, flags, false),
                ]
            };
            for arm in pair(&args) {
                arm.warm()?;
            }
            args.push("--offline");
            let [base, trial] = pair(&args);
            let clean = work.join("reference");
            let clean_bin = clean.join(executable);
            let reference = Workflow::new(
                stock,
                &clean_bin,
                |verb| {
                    let mut cmd = cargo(verb);
                    cmd.env("CARGO_TARGET_DIR", &clean);
                    cmd
                },
                &args,
                true,
            );
            return edits(summary, &work, [&base, &trial, &reference], retained, first);
        }
        base.arg("--offline");
        candidate.arg("--offline");
        let scope = format!("hd-lang build {}", args.join(" "));
        let mut measure = |index, phase: &str, floor| {
            let mut pair = Turns::of("cargo");
            pair.turn(index, || timed(&base, BUILD), || timed(&candidate, BUILD))?;
            summary.gate(&pair, format!("{scope}, {phase}"), floor);
            Ok::<_, String>(())
        };
        measure(1, "warm no-op", 10)?;
        for (index, (kind, edit)) in [("leaf", LEAF), ("deep", SYNTAX)].into_iter().enumerate() {
            for tree in trees {
                edit.apply(tree)?;
            }
            measure(index, &format!("{kind} edit"), 1)?;
            for (label, tree, bin) in [("cargo", stock, &stock_bin), ("sr", trial, &binary)] {
                fix(bin, tree)?;
                if kind == "deep" {
                    let dir = work.join(label);
                    render(bin, tree, &dir)?;
                    keywords(&dir, bin)?;
                }
            }
        }
        // One clean build checks both edits. Its files and time belong only to validation.
        let clean = work.join("reference");
        step("hd-lang clean reference", base.env("CARGO_TARGET_DIR", &clean))?;
        let expected = work.join("docs");
        let reference = clean.join(executable);
        fix(&reference, stock)?;
        render(&reference, stock, &expected)?;
        keywords(&expected, &reference)?;
        for label in ["cargo", "sr"] {
            check_tree(&expected, &work.join(label)).map_err(named(label))?;
        }
        summary.retained(format!("{scope}, after both edits, including home"), "cargo", retained)
    })?;
    work.keep = false;
    Ok(())
}

fn trial_binary(trial: &Path, executable: &Path) -> Result<PathBuf, String> {
    // A Windows build also produces hd.pdb. Resolve the executable once, outside both timers.
    let outputs = trial.join("target/.subrosa");
    let mut binaries = Vec::new();
    for entry in fs::read_dir(&outputs).map_err(named(&outputs))? {
        let path = entry.map_err(named(&outputs))?.path().join(executable);
        if path.try_exists().map_err(named(&path))? {
            binaries.push(path);
        }
    }
    let [binary] =
        <[_; 1]>::try_from(binaries).map_err(|found| format!("expected one hd executable, got {found:?}"))?;
    Ok(binary)
}

const PROGRAM: Duration = Duration::from_secs(30);

fn fix(bin: &Path, tree: &Path) -> Result<Cost, String> {
    diagnostic(
        bin,
        tree,
        "fix",
        "error V: `fix` is no command of hd; `hd help` lists them",
    )
}

fn diagnostic(bin: &Path, tree: &Path, verb: &str, expected: &str) -> Result<Cost, String> {
    let mut command = Command::new(bin);
    command.current_dir(tree).arg(verb);
    let (cost, status, out, err) = completed(&ProcessSpec {
        deadline: Some(PROGRAM),
        stdout: true,
        ..spec(&command)
    })?;
    if status != Status::Exited(101) || !out.is_empty() || err.trim() != expected {
        return Err(format!(
            "unexpected hd diagnostic from {} ({status:?}) {out}{err}",
            bin.display()
        ));
    }
    Ok(cost)
}

fn render(bin: &Path, tree: &Path, dir: &Path) -> Result<Cost, String> {
    fs::create_dir(dir).map_err(named(dir))?;
    let mut command = Command::new(bin);
    command
        .current_dir(tree.join("examples/package"))
        .args(["doc", "--out"])
        .arg(dir);
    timed(&command, PROGRAM)
}

fn keywords(dir: &Path, bin: &Path) -> Result<(), String> {
    let mut keywords = 0;
    for page in ["index.html", "models.html", "models/user.html"] {
        keywords += read(dir.join(page))?.matches("keyword-v").count();
    }
    if keywords != 18 {
        return Err(format!("{} did not render the edited syntax class", bin.display()));
    }
    Ok(())
}

const TEST: &str = "limit_tests::a_leading_format_flag_moves_after_the_command";

/// Each step introduces a warning at the edit site. The executable must also expose the change.
struct Case {
    edit: Edit,
    heading: &'static str,
    diagnostic: &'static str,
}

const ORIGINAL: &str = "error: src/main.hd:2:5: unknown-name: `missing` is not defined";
const NORMALIZED: &str = "# invoice_report";
const CASES: [Case; 4] = [
    Case {
        edit: Edit {
            changes: &[(
                KEYWORD,
                r#"Class::Keyword => { let bench_syntax = self; "keyword-v" },"#,
            )],
            ..SYNTAX
        },
        heading: "# invoice-report",
        diagnostic: ORIGINAL,
    },
    Case {
        edit: Edit {
            file: "hd_project/src/manifest.rs",
            changes: &[(
                "n.clone_into(&mut m.name);",
                r#"let bench_project = n; m.name = n.replace('-', "_");"#,
            )],
        },
        heading: NORMALIZED,
        diagnostic: ORIGINAL,
    },
    Case {
        edit: Edit {
            file: "hd_diag/src/codes.rs",
            changes: &[
                (
                    r#"Self::UnknownName => "unknown-name","#,
                    r#"Self::UnknownName => { let bench_diag = self; "undefined-name" },"#,
                ),
                (
                    r#""unknown-name" => Self::UnknownName,"#,
                    r#""undefined-name" => Self::UnknownName,"#,
                ),
            ],
        },
        heading: NORMALIZED,
        diagnostic: "error: src/main.hd:2:5: undefined-name: `missing` is not defined",
    },
    Case {
        edit: Edit {
            file: "hd_base/src/lines.rs",
            changes: &[(
                "(multi(offset) - multi(start)) + 1;",
                "(multi(offset) - multi(start)); let bench_base = column;",
            )],
        },
        heading: NORMALIZED,
        diagnostic: "error: src/main.hd:2:4: undefined-name: `missing` is not defined",
    },
];

struct Workflow<'a> {
    tree: &'a Path,
    bin: &'a Path,
    check: Command,
    build: Command,
    test: Command,
    cargo: bool,
}

impl<'a> Workflow<'a> {
    fn new(tree: &'a Path, bin: &'a Path, command: impl Fn(&str) -> Command, flags: &[&str], cargo: bool) -> Self {
        let mut check = command(if cargo { "clippy" } else { "check" });
        let mut build = command("build");
        let mut test = command("test");
        check.args(flags);
        build.args(flags);
        test.args(flags).args(["-p", "hd_command"]);
        if cargo {
            check.arg("--message-format=json");
            test.args(["--lib", TEST, "--", "--exact"]);
        } else {
            test.arg("kind:lib").arg(format!("test:{TEST}"));
        }
        Self {
            tree,
            bin,
            check,
            build,
            test,
            cargo,
        }
    }

    fn warm(&self) -> Result<(), String> {
        timed(&self.check, BUILD)?;
        self.selected(&ran(&self.test, BUILD, true)?.1)
    }

    fn selected(&self, output: &str) -> Result<(), String> {
        if self.cargo {
            let expected = format!("test {TEST} ... ok");
            if output.lines().any(|line| line == expected) && output.contains("test result: ok. 1 passed; 0 failed;") {
                return Ok(());
            }
        } else {
            let mut passed = Vec::new();
            for line in output.lines() {
                let event = Json::parse(line)?;
                if event.get("type").text() == "case" && event.get("outcome").text() != "filtered" {
                    passed.push(event);
                }
            }
            if let [case] = passed.as_slice()
                && case.get("package").text() == "hd_command"
                && case.get("kind").text() == "lib"
                && case.get("name").text() == TEST
                && case.get("outcome").text() == "passed"
            {
                return Ok(());
            }
        }
        Err(format!("expected one passing hd_command library test {TEST}"))
    }

    fn execute(&self, case: &Case, docs: &Path, probe: &Path) -> Result<Cost, String> {
        let start = Instant::now();
        let (check, output, _) = ran(&self.check, BUILD, true)?;
        let build = timed(&self.build, BUILD)?;
        let failure = fix(self.bin, self.tree)?;
        let doc = render(self.bin, self.tree, docs)?;
        let (test, result, _) = ran(&self.test, BUILD, true)?;
        let wall = start.elapsed().as_secs_f64();
        self.selected(&result)?;
        case.warning(&output)?;
        keywords(docs, self.bin)?;
        if read(docs.join("index.md"))?.lines().next() != Some(case.heading) {
            return Err(format!("expected {} in {}", case.heading, docs.display()));
        }
        diagnostic(self.bin, probe, "check", case.diagnostic)?;
        Ok(Cost {
            wall,
            ..check.then(build).then(failure).then(doc).then(test)
        })
    }
}

impl Case {
    fn warning(&self, output: &str) -> Result<(), String> {
        for line in output.lines() {
            let event = Json::parse(line)?;
            let message = event.get("message");
            if message.get("code").get("code").text() == "unused_variables"
                && message.get("level").text() == "warning"
                && message.get("message").text().contains("bench_")
                && message
                    .get("spans")
                    .items()
                    .iter()
                    .any(|span| Path::new(span.get("file_name").text()).ends_with(self.edit.file))
            {
                return Ok(());
            }
        }
        Err(format!("no current warning from {}", self.edit.file))
    }
}

/// The driver embeds the revision in its compiler key. A stale driver can still render the right pages.
fn build_id(bin: &Path) -> Result<[u8; 16], String> {
    let bytes = fs::read(bin).map_err(named(bin))?;
    let mut ids = bytes.array_windows::<21>().filter_map(|window| {
        let (prefix, id) = window.split_at(5);
        (prefix == b"hd 0 " && id.iter().all(u8::is_ascii_hexdigit)).then_some(id)
    });
    let Some(id) = ids.next() else {
        return Err(format!("no hd build identifier in {}", bin.display()));
    };
    if ids.any(|other| other != id) {
        return Err(format!("conflicting hd build identifiers in {}", bin.display()));
    }
    Ok(id.try_into().expect("the identifier has 16 digits"))
}

fn edits(
    summary: &mut Summary,
    work: &Path,
    [base, trial, reference]: [&Workflow<'_>; 3],
    retained: [&[PathBuf]; 2],
    first: usize,
) -> Result<(), String> {
    let mut previous = build_id(base.bin)?;
    if build_id(trial.bin)? != previous {
        return Err("hd-lang seed identifiers differ".to_owned());
    }
    for (index, case) in CASES.iter().enumerate().skip(first) {
        let label = format!("hd-lang deep {}, two jobs", case.edit.file);
        eprintln!("── {label}");
        let dir = work.join(index.to_string());
        let run = |arm: &Workflow<'_>, name: &str| {
            let probe = dir.join(name).join("probe");
            write(probe.join("hd.toml"), "[package]\nname = \"probe\"\n")?;
            write(probe.join("src/main.hd"), "fn main():\n    missing()\n")?;
            let docs = dir.join(name).join("docs");
            if name != "clean" {
                case.edit.apply(arm.tree)?;
            }
            arm.execute(case, &docs, &probe)
        };
        let mut pair = Turns::of("cargo");
        pair.turn(index, || run(base, "cargo"), || run(trial, "sr"))?;
        eprintln!("── clean Cargo reference for {}", case.edit.file);
        run(reference, "clean")?;
        let id = build_id(reference.bin)?;
        if id == previous || build_id(base.bin)? != id || build_id(trial.bin)? != id {
            return Err(format!(
                "stale or mismatched hd build identifier after {}",
                case.edit.file
            ));
        }
        previous = id;
        for name in ["cargo", "sr"] {
            check_tree(&dir.join("clean/docs"), &dir.join(name).join("docs")).map_err(named(name))?;
        }
        let clean = work.join("reference");
        fs::remove_dir_all(&clean).map_err(named(&clean))?;
        summary.retained(format!("{label}, including home"), "cargo", retained)?;
        summary.publish(&pair, label);
    }
    Ok(())
}
