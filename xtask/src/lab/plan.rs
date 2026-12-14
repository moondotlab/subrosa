//! The same ordered plan drives native execution, restart, coverage and reproduction.
use super::{Writer, bench, root};
use crate::run;
use std::{collections::BTreeSet, process::Command};

const HOSTS: [&str; 4] = ["linux-x64", "linux-arm64", "windows-x64", "macos-arm64"];
const GROUPS: &[(&str, &[&str])] = &[
    ("cold", &["build", "check", "test", "doc", "release"]),
    ("edits", &["leaf", "deep", "edit-check", "edit-test"]),
    ("trees", &["build", "tree-2", "tree-edit", "tree-8"]),
    ("resolve", &["lock", "locked", "update"]),
    ("warm", &["warm-build", "warm-check", "warm-test", "warm-doc"]),
];

fn prerequisites(phase: &str) -> &'static [&'static str] {
    match phase {
        "leaf" | "tree-2" | "warm-build" => &["build"],
        "deep" => &["build", "leaf"],
        "tree-edit" => &["build", "tree-2"],
        "warm-check" | "edit-check" => &["check"],
        "warm-test" | "edit-test" => &["test"],
        "warm-doc" => &["doc"],
        _ => &[],
    }
}

fn select<'a>(input: &str, kind: &str, choices: &[&'a str]) -> Result<BTreeSet<&'a str>, String> {
    let mut selected = BTreeSet::new();
    for name in input.split(',') {
        if name == "all" {
            selected.extend(choices);
        } else if let Some(choice) = choices.iter().find(|&&choice| choice == name) {
            selected.insert(*choice);
        } else if kind == "comparison"
            && let Some((_, group)) = GROUPS.iter().find(|(key, _)| *key == name)
        {
            selected.extend(*group);
        } else {
            return Err(format!("unknown or empty {kind} '{name}' in '{input}'"));
        }
    }
    Ok(selected)
}

fn plan(projects: &str, phases: &str, hosts: &str) -> Result<String, String> {
    let corpus: Vec<_> = bench::CORPUS
        .iter()
        .filter_map(|p| p.scope.as_ref().map(|s| (p, s)))
        .collect();
    let projects = select(
        projects,
        "project",
        &corpus.iter().map(|(p, _)| p.name).collect::<Vec<_>>(),
    )?;
    let hosts = select(hosts, "host", &HOSTS)?;
    let mut seen = BTreeSet::new();
    let order: Vec<_> = GROUPS
        .iter()
        .flat_map(|(g, phases)| phases.iter().map(|p| (*g, *p)))
        .filter(|(_, p)| seen.insert(*p))
        .collect();
    let phases = select(phases, "comparison", &seen.into_iter().collect::<Vec<_>>())?;
    let steps: BTreeSet<_> = phases
        .iter()
        .copied()
        .chain(phases.iter().flat_map(|p| prerequisites(p).iter().copied()))
        .collect();
    let pin = run::pinned_toolchain()?.channel;
    let mut w = Writer::new();
    w.object_start();
    w.key("pairs");
    w.u64((projects.len() * hosts.len() * phases.len()) as u64);
    w.key("hosts");
    w.array_start();
    for host in HOSTS.into_iter().filter(|host| hosts.contains(host)) {
        w.object_start();
        w.key("host");
        w.string(host);
        w.key("jobs");
        w.u64(8);
        w.key("minimum_ram_gib");
        w.u64(16);
        w.key("projects");
        w.array_start();
        let mut estimate = 0;
        let mut disk = 0;
        for (index, &(p, s)) in corpus
            .iter()
            .enumerate()
            .filter(|(_, (p, _))| projects.contains(p.name))
        {
            w.object_start();
            for (key, value) in [
                ("project", p.name),
                ("revision", p.rev),
                ("url", p.url),
                ("lock", s.lock),
                ("compiler", if s.compiler.is_empty() { &pin } else { s.compiler }),
                ("product", s.product),
                ("packages", s.packages),
                ("features", s.features),
                ("leaf", s.leaf),
                ("deep", s.deep),
                ("dependency", s.dependency),
                ("unicode_ident", s.update),
            ] {
                w.key(key);
                w.string(value);
            }
            w.key("test");
            w.array_start();
            for case in s.test {
                w.string(case);
            }
            w.array_end();
            let space = if phases.is_subset(&BTreeSet::from(["lock", "locked", "update"])) {
                6
            } else {
                s.gib
                    * if phases.contains("tree-8") {
                        17
                    } else if steps.contains("tree-2") {
                        5
                    } else {
                        3
                    }
            };
            disk = disk.max(space);
            w.key("disk_gib");
            w.u64(space);
            w.key("steps");
            w.array_start();
            for (turn, &(group, phase)) in order.iter().enumerate().filter(|(_, (_, p))| steps.contains(p)) {
                let minutes = match phase {
                    "tree-8" => s.minutes * 12,
                    "release" => s.minutes * 4,
                    "locked" | "lock" | "update" => 2,
                    _ if phase.starts_with("warm-") => 1,
                    _ => s.minutes,
                };
                estimate += minutes;
                w.object_start();
                for (key, value) in [
                    ("group", group),
                    ("comparison", phase),
                    (
                        "first",
                        if (index + turn).is_multiple_of(2) {
                            "cargo"
                        } else {
                            "sr"
                        },
                    ),
                ] {
                    w.key(key);
                    w.string(value);
                }
                w.key("score");
                w.bool(phases.contains(phase));
                w.key("prerequisites");
                w.array_start();
                for dep in prerequisites(phase) {
                    w.string(dep);
                }
                w.array_end();
                w.key("estimate_minutes");
                w.u64(minutes);
                w.key("deadline_seconds");
                w.u64((minutes * 180).max(300));
                w.key("reproduce");
                w.string(&format!("cargo xtask lab run {} {phase} {host}", p.name));
                w.object_end();
            }
            w.array_end();
            w.object_end();
        }
        w.array_end();
        w.key("disk_gib");
        w.u64(disk);
        w.key("estimate_minutes");
        w.u64(estimate);
        w.key("deadline_minutes");
        w.u64(30 + estimate * 3);
        w.object_end();
    }
    w.array_end();
    w.object_end();
    Ok(w.finish())
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let [projects, phases, hosts, flags @ ..] = args else {
        return Err("usage: cargo xtask lab run PROJECTS COMPARISONS HOSTS [--plan] [--local]".into());
    };
    let document = plan(projects, phases, hosts)?;
    let mut local = false;
    let mut preview = false;
    for flag in flags {
        match flag.as_str() {
            "--plan" if !preview => preview = true,
            "--local" if !local => local = true,
            _ => return Err(format!("unknown or repeated lab option {flag}")),
        }
    }
    if preview {
        println!("{document}");
        return Ok(());
    }
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut command = Command::new(if cfg!(windows) { "python" } else { "python3" });
    command
        .current_dir(root())
        .arg(".github/benchmark-host.py")
        .arg(executable)
        .args([projects, phases, hosts]);
    if local {
        command.arg("--local");
    }
    run::step("native comparisons", &mut command)
}
