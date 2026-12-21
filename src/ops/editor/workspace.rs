//! Read the selected package and compiler without starting a build, a download or a trial write.
//! A client keeps at most one observation. Cancellation drops any unfinished verification.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use super::syntax::{Action, Inputs, Snapshot};
use crate::{
    diagnostic::Diagnostic,
    digest::{B3, Domain, Hashing},
    engine::{At, Engine, Failure, inputs::Digest},
    format::state::{Persist, Writer},
    ops::{
        query::{Request, machine_of},
        toolchain::workspace_selection,
    },
    project::{self, Edition, config, lint},
    sys::rt,
    toolchain::{RUSTC, inventory::Borrowed},
};

pub(crate) struct Workspace {
    pub(crate) engine: Engine,
    pub(crate) file: PathBuf,
    source: Source,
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
    pub(crate) options: Result<rsc_fmt::Options, Failure>,
}

impl Workspace {
    /// The workspace of `file`. `engine` is the verified engine of an earlier workspace of the client: its machine
    /// settings, projects and compilers serve this file, so only the package of the file is new.
    pub(crate) async fn open(
        runtime: &rt::Context,
        request: &Request<'_>,
        file: &Path,
        engine: Option<Engine>,
    ) -> Result<Self, Failure> {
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
        let (edition, crate_root, project) = {
            let names = cx.engine.names().read();
            let krate = package
                .crates
                .iter()
                .find(|krate| member.join(names.text(krate.path)) == relative);
            let edition = krate.map_or(package.edition, |krate| krate.edition);
            let mut hash = Writer::into(Hashing::new(Domain::Fingerprint)).with_names(&names);
            hash.bytes(b"sr editor syntax");
            root.encode(&mut hash);
            selection.encode(&mut hash);
            sysroot.encode(&mut hash);
            rustc.encode(&mut hash);
            package.encode(&mut hash);
            (edition, krate.is_some(), hash.finish().finish())
        };
        // An expression can become a valid item during an edit. The caller still expects an expression.
        let expression = !crate_root
            && cx
                .engine
                .get::<lint::ExpressionFiles>(runtime, &(root.dir.join(member), edition))
                .await?
                .binary_search_by(|path| path.as_path().cmp(file))
                .is_ok();
        let options = project::format_settings(
            cx,
            dir.ancestors().take_while(|parent| parent.starts_with(&root.dir)),
            edition,
        )
        .await
        .and_then(|(configured, options)| {
            if configured != edition {
                return Err(vec![Diagnostic::error(
                    "SR8202",
                    "the format edition differs from the source edition",
                )]);
            }
            Ok(options)
        });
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
                options,
            },
        })
    }

    pub(crate) fn parts(&mut self) -> (&Source, Inputs<'_>) {
        (&self.source, Inputs::new(&mut self.engine, self.source.project))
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
