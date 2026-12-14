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
    let mut order: Vec<_> = GROUPS
        .iter()
        .flat_map(|(g, phases)| phases.iter().map(|p| (*g, *p)))
        .filter(|(_, p)| seen.insert(*p))
        .collect();
    // Keep a cold root and its descendants together. Warm reuse must precede the first write.
    let roots: Vec<_> = order
        .iter()
        .filter_map(|&(_, p)| prerequisites(p).is_empty().then_some(p))
        .collect();
    order.sort_by_key(|&(group, phase)| {
        let root = prerequisites(phase).first().copied().unwrap_or(phase);
        (roots.iter().position(|&p| p == root), phase != root, group != "warm")
    });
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
    let mut command = python(".github/benchmark-host.py");
    command.arg(executable).args([projects, phases, hosts]);
    if local {
        command.arg("--local");
    }
    // The caller must not return on interruption until the driver releases its children and host lock.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(command.exec().to_string())
    }
    #[cfg(not(unix))]
    run::step("native comparisons", &mut command)
}

fn python(script: &str) -> Command {
    let mut command = Command::new(if cfg!(windows) { "python" } else { "python3" });
    command.current_dir(root()).arg(script);
    command
}

pub(super) fn report(args: &[String]) -> Result<(), String> {
    run::step("comparison report", python(".github/benchmark-report.py").args(args))
}

#[cfg(test)]
mod tests {
    use super::plan;
    use crate::oracle::Json;

    /// A deep reproduction keeps the same dependency edit and tool order. Scoring either preparation distorts the comparison.
    #[test]
    fn deep_reproduction_keeps_the_leaf_edit() -> Result<(), String> {
        let text = plan("hd-lang", "deep,deep", "macos-arm64")?;
        let parsed = Json::parse(&text)?;
        let steps = parsed.get("hosts").items()[0].get("projects").items()[0]
            .get("steps")
            .items();
        let observed: Vec<_> = steps
            .iter()
            .map(|step| {
                (
                    step.get("comparison").text(),
                    matches!(step.get("score"), Json::Bool(true)),
                )
            })
            .collect();
        assert_eq!(observed, [("build", false), ("leaf", false), ("deep", true)]);
        let deep = &steps[2];
        let deps: Vec<_> = deep.get("prerequisites").items().iter().map(Json::text).collect();
        assert_eq!(deps, ["build", "leaf"]);
        assert_eq!(
            deep.get("reproduce").text(),
            "cargo xtask lab run hd-lang deep macos-arm64"
        );
        let full = Json::parse(&plan("all", "all", "all")?)?;
        let entry = full
            .get("hosts")
            .items()
            .iter()
            .flat_map(|host| host.get("projects").items())
            .flat_map(|project| project.get("steps").items())
            .find(|step| step.get("reproduce") == deep.get("reproduce"));
        assert_eq!(entry, Some(deep));
        Ok(())
    }

    /// A shared first build supplies both groups. Repeating it or warming after an edit changes the starting state.
    #[test]
    fn overlapping_groups_share_the_first_build() -> Result<(), String> {
        let plan = Json::parse(&plan("ripgrep", "trees,cold,warm-build,leaf", "linux-arm64")?)?;
        let project = &plan.get("hosts").items()[0].get("projects").items()[0];
        let order: Vec<_> = project
            .get("steps")
            .items()
            .iter()
            .map(|s| s.get("comparison").text())
            .collect();
        assert_eq!(
            order,
            [
                "build",
                "warm-build",
                "leaf",
                "tree-2",
                "tree-edit",
                "check",
                "test",
                "doc",
                "release",
                "tree-8"
            ]
        );
        Ok(())
    }
}
