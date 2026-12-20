//! Personal installs and checkout preparation share the host build of `sr tool run`.

use super::{EXIT_FAILED, EXIT_USAGE, Environment, Failed, Format, args::Parsed, fail, plan, query::inputs};
use crate::{
    diagnostic::Diagnostic,
    engine::{Engine, Failure},
    format::{json::Writer, semver::Version},
    ops::{
        query::{self, Request},
        tools::{self, Selection, Tool},
    },
    project,
    resolve::Update,
    sys::rt,
};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

fn failed(errors: Failure) -> Failed {
    (errors, EXIT_FAILED)
}

async fn checkout(runtime: &rt::Context) -> Result<Option<PathBuf>, Failed> {
    let mut engine = Engine::new(runtime, crate::engine::inputs::Variables::of_process());
    match project::find(runtime, &mut engine, Path::new(".")).await {
        Ok(root) => Ok(Some(root.dir.to_path_buf())),
        Err(errors) if errors.iter().all(|error| error.code == "SR1001") => Ok(None),
        Err(errors) => Err(failed(errors)),
    }
}

pub(super) async fn disposable(
    runtime: &rt::Context,
    parsed: &Parsed,
    selector: &str,
) -> Result<Option<PathBuf>, Failed> {
    if checkout(runtime).await?.is_some() {
        return Ok(None);
    }
    let (package, version) = one_off(parsed, selector)?;
    let inputs = inputs(parsed)?;
    tools::workspace(
        runtime,
        &inputs.request(),
        (package, &version, parsed.value("bin")),
        true,
    )
    .await
    .map(Some)
    .map_err(failed)
}

fn one_off<'a>(parsed: &Parsed, selector: &'a str) -> Result<(&'a str, String), Failed> {
    if parsed.flag("locked") {
        return Err(fail(
            Diagnostic::error("SR6008", "a locked tool needs a project declaration"),
            EXIT_FAILED,
        ));
    }
    let (package, _) = tools::selector(selector).map_err(failed)?;
    let version = if let Some((_, exact)) = selector.split_once('@') {
        if Version::parse(exact).is_err() {
            return Err(fail(
                Diagnostic::error("SR0004", "a disposable tool needs an exact version after `@`"),
                EXIT_USAGE,
            ));
        }
        format!("={exact}")
    } else {
        "*".to_owned()
    };
    Ok((package, version))
}

fn record(scope: &str, effect: &str, package: &str, plan: bool) -> Writer {
    let mut record = Writer::new();
    record.object_start();
    for (key, text) in [
        ("type", if plan { "tool-plan" } else { "installed-tool" }),
        ("scope", scope),
        ("effect", effect),
        ("package", package),
    ] {
        record.key(key);
        record.string(text);
    }
    record
}

/// Report only choices that the declaration or a matching lock establishes.
fn intent(
    out: &mut impl Write,
    format: Format,
    (scope, effect): (&str, &str),
    package: &str,
    requirement: Option<&str>,
    (version, bin): (Option<&str>, Option<&str>),
    acquisition: &str,
) {
    let selected = version.unwrap_or("resolve");
    let binary = bin.unwrap_or("default");
    if format == Format::Human {
        let constraint = requirement.map_or_else(String::new, |req| format!("@{req}"));
        super::emit_line(
            out,
            format_args!("Plan  {effect}  {scope}  {package}{constraint}  {selected}  {binary}  {acquisition}"),
        );
        return;
    }
    let mut record = record(scope, effect, package, true);
    for (key, text) in [("version", selected), ("bin", binary), ("acquisition", acquisition)] {
        record.key(key);
        record.string(text);
    }
    if let Some(requirement) = requirement {
        record.key("requirement");
        record.string(requirement);
    }
    record.object_end();
    super::emit_line(out, format_args!("{}", record.finish()));
}

fn show(
    out: &mut impl Write,
    format: Format,
    scope: &str,
    effect: &str,
    package: &str,
    item: Option<&Tool>,
    plan: bool,
) {
    if format == Format::Human {
        let prefix = if plan { "Plan  " } else { "" };
        match item {
            Some(tool) => super::emit_line(
                out,
                format_args!(
                    "{prefix}{effect}  {package} {}  {}  {}",
                    tool.version,
                    tool.bin,
                    tool.path.display()
                ),
            ),
            None => super::emit_line(out, format_args!("{prefix}{effect}  {scope}  {package}")),
        }
        return;
    }
    let mut record = record(scope, effect, package, plan);
    if let Some(tool) = item {
        for (key, text) in [
            ("version", &tool.version),
            ("bin", &tool.bin),
            ("requirement", &tool.request),
        ] {
            record.key(key);
            record.string(text);
        }
        record.key("path");
        record.display(tool.path.display());
        record.key("digest");
        record.b3(&tool.digest);
    }
    record.object_end();
    super::emit_line(out, format_args!("{}", record.finish()));
}

pub(super) async fn personal(
    runtime: &rt::Context,
    parsed: &Parsed,
    format: Format,
    environment: Environment,
    (stdout, stderr): (&mut impl Write, &mut String),
) -> Result<(), Failed> {
    let input = inputs(parsed)?;
    let request = input.request();
    let dir = tools::home(&request).map_err(failed)?.join("bin");
    let preview = parsed.flag("plan");
    let mut selection = Selection::open(runtime, dir, preview).await.map_err(failed)?;
    let Some(selector) = parsed.args.first() else {
        if format == Format::Json && selection.current().next().is_none() {
            super::emit_line(
                stdout,
                format_args!(r#"{{"type":"tool-list","scope":"user","tools":[]}}"#),
            );
        }
        for tool in selection.current() {
            show(stdout, format, "user", "installed", &tool.package, Some(tool), false);
        }
        return Ok(());
    };
    let action = parsed.commands.last().map_or("", |command| command.name);
    let (name, constraint) = tools::selector(selector).map_err(failed)?;
    if action != "install" && selector != name || parsed.flag("locked") {
        return Err(fail(
            Diagnostic::error(
                "SR0005",
                "use a package name for personal tool management and `--locked` only for a checkout",
            ),
            EXIT_USAGE,
        ));
    }
    let mut held = None;
    let mut item = if matches!(action, "rollback" | "uninstall") {
        selection.remove(name, action == "rollback").map_err(failed)?
    } else {
        let current = selection.get(name);
        let (version, bin) = if action == "update" {
            let old = current.ok_or_else(|| {
                fail(
                    Diagnostic::error("SR4006", format!("no personal installation of `{name}`")),
                    EXIT_FAILED,
                )
            })?;
            (old.request.as_str(), Some(old.bin.as_str()))
        } else {
            (constraint, parsed.value("bin"))
        };
        let same = action == "install"
            && current.is_some_and(|item| item.request == version && bin.is_none_or(|bin| item.bin == bin));
        if same {
            show(stdout, format, "user", "unchanged", name, current, preview);
            return Ok(());
        }
        if preview {
            let acquisition = tools::acquisition(runtime, &request).await.map_err(failed)?;
            intent(
                stdout,
                format,
                ("user", action),
                name,
                Some(version),
                (None, bin),
                &acquisition,
            );
            return Ok(());
        }
        let root = tools::workspace(runtime, &request, (name, version, bin), false)
            .await
            .map_err(failed)?;
        if action == "update" {
            let update = Update {
                tool: true,
                names: vec![name.to_owned()],
                precise: None,
            };
            let answer = query::update(
                runtime,
                &Request {
                    start: &root,
                    ..request
                },
                &update,
            )
            .await;
            super::reports(&answer.warnings, format, environment, (stdout, stderr));
            answer.result.map_err(failed)?;
        }
        let built = plan::executable(
            runtime,
            parsed,
            (Some(name), Some(&root)),
            format,
            environment,
            (stdout, stderr),
        )
        .await?;
        let (bin, digest, selected) = built.artifact.ok_or_else(no_binary)?;
        held = built.guard;
        let item = Tool {
            package: name.to_owned(),
            request: version.to_owned(),
            bin,
            digest,
            path: built.run.path,
            version: selected,
        };
        selection.change(item.clone(), false).map_err(failed)?;
        item
    };
    item.path = selection.destination(&item);
    if !preview {
        selection.commit(runtime).await.map_err(failed)?;
    }
    drop(held);
    show(stdout, format, "user", action, name, Some(&item), preview);
    Ok(())
}

fn no_binary() -> Failed {
    fail(
        Diagnostic::error("SR4006", "the selected tool produced no executable"),
        EXIT_FAILED,
    )
}

pub(super) async fn preview(
    runtime: &rt::Context,
    parsed: &Parsed,
    format: Format,
    _: Environment,
    (stdout, _): (&mut impl Write, &mut String),
) -> Result<(), Failed> {
    plans(runtime, parsed, format, stdout, "run", &parsed.args).await
}

/// Inspect recorded choices without starting a workspace session, acquiring a compiler or resolving a package.
async fn plans(
    runtime: &rt::Context,
    parsed: &Parsed,
    format: Format,
    out: &mut impl Write,
    effect: &str,
    selectors: &[String],
) -> Result<(), Failed> {
    let mut engine = Engine::new(runtime, crate::engine::inputs::Variables::of_process());
    let locked = parsed.flag("locked");
    let root = match project::find(runtime, &mut engine, Path::new(".")).await {
        Ok(root) => root,
        Err(errors) if effect == "run" && errors.iter().all(|error| error.code == "SR1001") => {
            let (package, version) = one_off(parsed, &selectors[0])?;
            let acquisition = tools::acquisition(runtime, &inputs(parsed)?.request())
                .await
                .map_err(failed)?;
            intent(
                out,
                format,
                ("disposable", effect),
                package,
                Some(&version),
                (version.strip_prefix('='), parsed.value("bin")),
                &acquisition,
            );
            return Ok(());
        }
        Err(errors) => return Err(failed(errors)),
    };
    let mut all = Vec::new();
    if selectors.is_empty() {
        let tools = engine
            .get::<project::ProjectTools>(runtime, &root)
            .await
            .map_err(failed)?;
        let names = engine.names().read();
        all.extend(tools.iter().map(|(spec, ..)| names.text(spec.name).to_owned()));
    }
    let held = tools::read_lock(runtime, &mut engine, &root, locked)
        .await
        .map_err(failed)?;
    if effect == "build" {
        show(out, format, "workspace", "fetch", crate::LOCK, None, true);
    }
    let acquisition = tools::acquisition(runtime, &inputs(parsed)?.request())
        .await
        .map_err(failed)?;
    for selector in selectors.iter().chain(&all) {
        let (bin, version) = tools::choice(
            runtime,
            &mut engine,
            &root,
            selector,
            parsed.value("bin"),
            (locked, held.as_ref()),
        )
        .await
        .map_err(failed)?;
        let package = selector.split_once('@').map_or(selector.as_str(), |(name, _)| name);
        intent(
            out,
            format,
            ("workspace", effect),
            package,
            None,
            (version.as_deref(), bin.as_deref()),
            &acquisition,
        );
    }
    Ok(())
}

pub(super) async fn prepare(
    runtime: &rt::Context,
    parsed: &Parsed,
    legacy: bool,
    format: Format,
    environment: Environment,
    (stdout, stderr): (&mut impl Write, &mut String),
) -> Result<(), Failed> {
    checkout(runtime).await?.ok_or_else(|| {
        fail(
            Diagnostic::error("SR1001", "no checkout to prepare")
                .help("install a personal tool with `sr install ripgrep`"),
            EXIT_FAILED,
        )
    })?;
    let input = inputs(parsed)?;
    let request = input.request();
    if parsed.value("bin").is_some() && (!legacy || parsed.args.len() != 1) {
        return Err(fail(
            Diagnostic::error("SR0005", "select a binary with `sr add --tool <package> --bin <name>`"),
            EXIT_USAGE,
        ));
    }
    if parsed.flag("plan") {
        return plans(
            runtime,
            parsed,
            format,
            stdout,
            if legacy { "copy" } else { "build" },
            &parsed.args,
        )
        .await;
    }
    let names = if parsed.args.is_empty() {
        query::tool_names(runtime, &request).await.result.map_err(failed)?
    } else {
        parsed.args.clone()
    };
    let mut selection = if legacy {
        let dir = tools::legacy_bin(runtime, &request).await.map_err(failed)?;
        Some(Selection::open(runtime, dir, false).await.map_err(failed)?)
    } else {
        super::lock::fetch(runtime, parsed, format, environment, (stdout, stderr)).await?;
        None
    };
    let mut ready = Vec::new();
    let mut held = Vec::new();
    for selector in &names {
        let built = plan::executable(
            runtime,
            parsed,
            (Some(selector), None),
            format,
            environment,
            (stdout, stderr),
        )
        .await?;
        let (bin, digest, selected) = built.artifact.ok_or_else(no_binary)?;
        let (name, constraint) = tools::selector(selector).map_err(failed)?;
        let mut item = Tool {
            package: name.to_owned(),
            request: constraint.to_owned(),
            bin,
            digest,
            path: built.run.path,
            version: selected,
        };
        if let Some(selection) = &mut selection {
            selection.change(item.clone(), true).map_err(failed)?;
            item.path = selection.destination(&item);
        }
        held.extend(built.guard);
        ready.push(item);
    }
    if let Some(selection) = selection {
        selection.commit(runtime).await.map_err(failed)?;
    }
    drop(held);
    for item in ready {
        show(
            stdout,
            format,
            "workspace",
            if legacy { "copied" } else { "prepared" },
            &item.package,
            Some(&item),
            false,
        );
    }
    Ok(())
}
