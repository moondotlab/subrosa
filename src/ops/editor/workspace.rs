//! Read the selected package and compiler without starting a build, a download or a trial write.
//! A client keeps at most one observation. Cancellation drops any unfinished verification.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use super::syntax::{Action, Changes, Inputs, Report, ResultKind, Snapshot};
use crate::{
    diagnostic::Diagnostic,
    digest::{B3, Domain, Encoder, Hashing},
    engine::{At, Engine, Failure, Reads, inputs::Digest},
    exec::{self, Format},
    format::state::{Persist, Writer},
    ops::{
        query::{Request, machine_of},
        toolchain::workspace_selection,
    },
    project::{self, Edition, config, lint},
    store::Store,
    sys::rt,
    toolchain::{RUSTC, inventory::Borrowed},
};

pub(crate) struct Workspace {
    pub(crate) engine: Engine,
    pub(crate) file: PathBuf,
    source: Source,
    formatter: Result<Formatter, Failure>,
}

pub(crate) struct Source {
    pub(crate) root: PathBuf,
    pub(crate) member: PathBuf,
    pub(crate) channel: String,
    pub(crate) trial: bool,
    pub(crate) edition: Edition,
    pub(crate) expression: bool,
    pub(crate) project: B3,
    definitions: Option<Arc<rt::Bytes>>,
    levels: BTreeMap<String, rsc_lint::Level>,
}

impl Workspace {
    /// Verify a previous engine before using its settings, project and compiler for another file.
    pub(crate) async fn open(
        runtime: &rt::Context,
        request: &Request<'_>,
        file: &Path,
        mut engine: Option<Engine>,
    ) -> Result<Self, Failure> {
        if let Some(old) = &mut engine
            && old.drifted(runtime).await?.is_some()
        {
            engine = None;
        }
        let mut engine = match engine {
            Some(engine) => engine,
            None => {
                let mut engine = Engine::new(runtime, request.env.without_tokens());
                if let Some(settings) = config::file(&request.env.vars) {
                    engine
                        .get::<crate::engine::inputs::FileDigest>(runtime, &settings)
                        .await?;
                }
                let mut machine = machine_of(runtime, request).await?;
                // The existing store shares verified compiler digests and Cargo probes across clients.
                if let Some(store) = machine.store {
                    engine.share(store);
                }
                machine.settings.retain(|setting| setting.key != "dist");
                engine.lend(config::Settings(machine.settings));
                engine
            }
        };
        let dir = file
            .parent()
            .ok_or_else(|| vec![Diagnostic::error("SR0004", "give a Rust file path")])?;
        let root = project::find(runtime, &mut engine, dir).await?;
        let selection = workspace_selection(runtime, &mut engine, &root).await?;
        let sysroot = engine.get::<Borrowed>(runtime, &selection).await?;
        let rustc = match sysroot.as_ref() {
            Some(path) => *engine.get::<Digest>(runtime, &path.join("bin").join(RUSTC)).await?,
            None => None,
        };
        let cx = &mut At {
            runtime,
            engine: &mut engine,
        };
        let relative = file
            .strip_prefix(&root.dir)
            .map_err(|_| vec![Diagnostic::error("SR4003", "the file is outside the workspace")])?;
        let (package, levels) = lint::for_file(cx, &root, relative).await?;
        let member = &package.dir;
        let holder = project::fmt::for_member(cx, &root, file, &package);
        let edition = holder.as_ref().map_or(package.edition, |&(edition, _)| edition);
        let crate_root = holder
            .as_ref()
            .is_ok_and(|(_, format)| Path::new(&format.path) == relative);
        let project = {
            let names = cx.engine.names().read();
            let mut hash = Writer::into(Hashing::new(Domain::Fingerprint)).with_names(&names);
            hash.bytes(b"sr editor syntax");
            root.encode(&mut hash);
            selection.encode(&mut hash);
            sysroot.encode(&mut hash);
            rustc.encode(&mut hash);
            package.encode(&mut hash);
            hash.finish().finish()
        };
        let formatter = match holder {
            Ok((_, format)) if root.trial.is_none() && *cx.get::<project::SelectsRustfmt>(&root).await? => {
                Rustfmt::open(cx, &root, sysroot.as_deref(), format)
                    .await
                    .map(Formatter::Rustfmt)
            }
            Ok((_, format)) => project::fmt::settings(cx, &root, &format.path, edition)
                .await
                .map(Formatter::Native),
            Err(errors) => Err(errors),
        };
        // An expression can become a valid item during an edit. The caller still expects an expression.
        let expression = !crate_root
            && cx
                .engine
                .get::<lint::ExpressionFiles>(runtime, &(root.dir.join(member), edition))
                .await?
                .binary_search_by(|path| path.as_path().cmp(file))
                .is_ok();
        let definitions = engine.read(runtime, &root.dir.join(lint::DEFINITIONS)).await?;
        Ok(Self {
            engine,
            file: file.to_owned(),
            source: Source {
                root: root.dir.to_path_buf(),
                trial: root.trial.is_some(),
                member: member.to_owned(),
                channel: selection.channel.clone().unwrap_or_else(|| "stable".to_owned()),
                edition,
                expression,
                project,
                definitions,
                levels,
            },
            formatter,
        })
    }

    pub(crate) fn parts(&mut self) -> (&Source, Inputs<'_>, &mut Result<Formatter, Failure>) {
        (
            &self.source,
            Inputs::new(&mut self.engine, self.source.project),
            &mut self.formatter,
        )
    }
}

impl Source {
    pub(crate) fn snapshot<'a>(&self, version: i32, bytes: &'a [u8]) -> Snapshot<'a> {
        Snapshot {
            version,
            bytes,
            edition: self.edition,
            expression: self.expression,
            project: self.project,
        }
    }
    pub(crate) fn lint(&self) -> Action<'_> {
        Action::Lint {
            definitions: self.definitions.as_deref().map_or(&[], |bytes| &bytes[..]),
            levels: &self.levels,
        }
    }
}

pub(crate) enum Formatter {
    Native(rsc_fmt::Options),
    Rustfmt(Box<Rustfmt>),
}

/// Only an explicit selection runs rustfmt. Keep one charged output until this observation expires.
pub(crate) struct Rustfmt {
    real: PathBuf,
    binary: PathBuf,
    store: PathBuf,
    format: Format,
    identity: B3,
    output: Option<(B3, rt::Bytes)>,
}

impl Rustfmt {
    async fn open(
        cx: &mut At<'_>,
        root: &project::Root,
        sysroot: Option<&Path>,
        mut format: Format,
    ) -> Result<Box<Self>, Failure> {
        let missing = || {
            vec![Diagnostic::error(
                "SR2005",
                "the selected toolchain has no installed rustfmt",
            )]
        };
        let binary = sysroot
            .ok_or_else(missing)?
            .join("bin")
            .join(format!("rustfmt{}", std::env::consts::EXE_SUFFIX));
        let digest = (*cx.get::<Digest>(&binary).await?).ok_or_else(missing)?;
        let real = project::real(cx, root).await?;
        format.configure(cx, &real).await?;
        let mut key = Encoder::new(Domain::Fingerprint);
        key.str("editor rustfmt");
        key.digest(&digest);
        key.str(&format.path);
        if let Some(config) = &format.config {
            key.option((*cx.get::<Digest>(config).await?).as_ref(), Encoder::digest);
        }
        let store = cx
            .engine
            .shared_store()
            .ok_or_else(|| vec![Diagnostic::error("SR5001", "rustfmt needs a store")])?;
        Ok(Box::new(Self {
            real,
            binary,
            store: store.to_owned(),
            format,
            identity: key.finish(),
            output: None,
        }))
    }

    /// Return true after a process. The caller must then verify the inputs again.
    pub(crate) async fn format<'a>(
        &'a mut self,
        runtime: &rt::Context,
        report: &mut Report<'a>,
    ) -> Result<bool, Failure> {
        let source = report.tree.source();
        let run = self.output.as_ref().is_none_or(|(digest, _)| *digest != report.digest);
        if run {
            let shared = Arc::new(exec::Shared::new(Store::new(self.store.clone())));
            let bytes = exec::text(
                runtime,
                (&self.binary, &self.format),
                (&self.real, &shared),
                source.to_vec(),
            )
            .await?;
            self.output = Some((report.digest, bytes));
        }
        let (_, bytes) = self.output.as_ref().expect("a completed format has output");
        let mut revision = Encoder::new(Domain::Fingerprint);
        revision.digest(&report.revision);
        revision.digest(&self.identity);
        report.revision = revision.finish();
        report.result = ResultKind::Format(Changes::new(source, Some(bytes)));
        Ok(run)
    }
}
