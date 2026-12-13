//! The hd-lang regression used the default workspace members in a Cargo checkout, with two jobs.
//! A command edit changes the diagnostic. A syntax edit then changes the generated HTML.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use super::{
    BUILD, Cost, ProcessSpec, Status, Summary, Turns, bench, cargo_binary, cargo_command, check_tree, completed, named,
    read, scratch, spec, sr_command, sr_toolchain, step, timed, write,
};

struct Edit {
    file: &'static str,
    before: &'static str,
    after: &'static str,
}

impl Edit {
    fn apply(&self, tree: &Path) -> Result<(), String> {
        let path = tree.join("crates").join(self.file);
        let text = read(&path)?;
        if text.matches(self.before).count() != 1 {
            return Err(format!("expected one edit site in {}", path.display()));
        }
        write(path, text.replace(self.before, self.after))
    }
}

const LEAF: Edit = Edit {
    file: "hd_command/src/lib.rs",
    before: "error: {message}",
    after: "error V: {message}",
};

const SYNTAX: Edit = Edit {
    file: "hd_syntax/src/highlight.rs",
    before: r#"Class::Keyword => "keyword","#,
    after: r#"Class::Keyword => "keyword-v","#,
};

pub(super) fn run(sr: &Path, summary: &mut Summary) -> Result<(), String> {
    let project = bench::checkout("hd-lang")?;
    let channel = bench::project_toolchain(&project)?;
    let cargo = cargo_binary(&channel)?;
    bench::prepare_components("hd-lang", &project, &channel, false)?;
    summary.version("cargo", &cargo)?;
    let compiler = sr_toolchain(&cargo, &channel);
    let mut work = scratch("hd-lang")?;
    bench::with_trees(&project, 2, bench::Checkout::Worktree, |trees| {
        let [stock, trial] = trees else {
            return Err("hd-lang requires two worktrees".to_owned());
        };
        let home = work.join("home");
        let store = work.join("store");
        let mut args = vec!["build", "--locked", "-j", "2"];
        // The Windows process implementation uses tokio::fs without enabling the feature at this revision.
        if cfg!(windows) {
            args.extend(["--features", "tokio/fs"]);
        }
        let mut base = cargo_command(&cargo, &channel, stock, &home, &args);
        let mut candidate = sr_command(sr, trial, (&store, &compiler), &["--set", "dist="]);
        candidate.args(&args);
        step("hd-lang Cargo seed", &mut base)?;
        step("hd-lang Subrosa seed", &mut candidate)?;
        base.arg("--offline");
        candidate.arg("--offline");
        let scope = format!("hd-lang {}", args.join(" "));
        let executable = Path::new("debug").join(format!("hd{}", std::env::consts::EXE_SUFFIX));
        let stock_bin = stock.join("target").join(&executable);
        let binary = trial_binary(trial, &executable)?;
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
        summary.retained(
            format!("{scope}, after both edits, including home"),
            "cargo",
            [
                &[stock.join("target"), home],
                &[trial.join("target"), store.with_added_extension("cargo-home"), store],
            ],
        )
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
