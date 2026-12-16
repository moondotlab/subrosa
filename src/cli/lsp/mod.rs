//! Private LSP 3.17 and direct agent adapters. The project owner chooses all language settings.
//! Only the connection owns the editable document and the prior diagnostic report.

mod message;
mod render;
mod text;
mod transport;

use std::{
    borrow::Cow,
    collections::BTreeMap,
    io::{self, Read, Write},
    path::PathBuf,
    time::{Duration, Instant},
};

use super::{EXIT_FAILED, EXIT_USAGE, Environment, Failed, Format, args::Parsed, editor, query::inputs};
use crate::{
    diagnostic::Diagnostic,
    format::json::Writer,
    ops::{
        editor::{
            syntax::{Action, Document, Error, ResultId, ResultKind, SOURCE_BYTES, Session},
            workspace::Workspace,
        },
        query::Request,
    },
    sys::{fs, rt},
};
use message::{Call, Fault, object, string};
use text::{Encoding, Lines};

pub(super) use transport::serve;

const MESSAGE_BYTES: usize = 4 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(5);

fn failed(errors: &[Diagnostic]) -> Fault {
    match errors.first() {
        Some(error) => Fault::failed(format!("{}: {}", error.code, error.message)),
        None => Fault::failed("SR8301: the project observation failed"),
    }
}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        match error {
            Error::Deadline => Self::CANCELED,
            Error::Stale | Error::Version => Self::STALE,
            Error::Limit(name) => Self::failed(format!("SR8301: limit for {name}")),
            Error::Observation => Self::failed("SR8301: cannot verify project inputs"),
            Error::NoEdit => Self::failed("SR8201: no verified edit"),
        }
    }
}

enum Method {
    Diagnostics,
    Format,
    Folds,
    Symbols,
    Selection(Vec<(usize, usize)>),
    Tokens,
}

impl Method {
    fn of(call: &Call) -> Result<Self, Fault> {
        Ok(match call.method.as_str() {
            "textDocument/diagnostic" => Self::Diagnostics,
            "textDocument/formatting" => Self::Format,
            "textDocument/foldingRange" => Self::Folds,
            "textDocument/documentSymbol" => Self::Symbols,
            "textDocument/semanticTokens/full" => Self::Tokens,
            "textDocument/selectionRange" => Self::Selection(
                object(&call.params, ["positions"])
                    .and_then(|p| p[0])
                    .and_then(text::positions)
                    .ok_or(Fault::PARAMS)?,
            ),
            _ => return Err(Fault(-32601, Cow::Borrowed("Method not found"))),
        })
    }
}

struct Buffer<'s> {
    path: PathBuf,
    text: String,
    version: i32,
    document: Document<'s>,
    prior: Option<(String, ResultId)>,
    charge: rt::Reservation,
}

struct Client<'s> {
    runtime: &'s rt::Context,
    session: &'s Session<'s>,
    request: Request<'s>,
    encoding: Encoding,
    workspace: Option<Workspace>,
    open: BTreeMap<String, Buffer<'s>>,
}

impl<'s> Client<'s> {
    fn new(runtime: &'s rt::Context, session: &'s Session<'s>, request: Request<'s>, encoding: Encoding) -> Self {
        Self {
            runtime,
            session,
            request,
            encoding,
            workspace: None,
            open: BTreeMap::new(),
        }
    }

    fn buffer(&self, path: PathBuf, version: i32, text: String) -> Result<Buffer<'s>, Fault> {
        if text.len() > SOURCE_BYTES {
            return Err(Error::Limit("source bytes").into());
        }
        let document = self.session.open(&path)?;
        let bytes = self
            .runtime
            .buffers()
            .reserve(text.capacity())
            .map_err(|_| Error::Limit("editor bytes"))?;
        Ok(Buffer {
            path,
            text,
            version,
            document,
            prior: None,
            charge: bytes,
        })
    }

    fn synchronize(&mut self, call: &Call) -> Result<(), Fault> {
        let [uri, version, contents] =
            object(call.document().ok_or(Fault::PARAMS)?, ["uri", "version", "text"]).ok_or(Fault::PARAMS)?;
        let uri = uri.and_then(string).ok_or(Fault::PARAMS)?;
        // Take the previous state before validating an update. A broken change must retire the old bytes.
        let previous = self.open.remove(uri.as_ref());
        if call.method == "textDocument/didClose" {
            if self.open.is_empty()
                || previous
                    .as_ref()
                    .is_some_and(|doc| self.workspace.as_ref().is_some_and(|w| w.file == doc.path))
            {
                self.workspace = None;
            }
            return Ok(());
        }
        let version: i32 = version.and_then(|v| v.parse().ok()).ok_or(Fault::PARAMS)?;
        let next = if call.method == "textDocument/didOpen" {
            drop(previous);
            let path = message::path(&uri).ok_or(Fault::PARAMS)?;
            let text = contents.and_then(string).ok_or(Fault::PARAMS)?;
            self.buffer(path, version, text.into_owned())?
        } else {
            let mut buffer = previous.ok_or(Fault::STALE)?;
            if version <= buffer.version {
                self.open.insert(uri.into_owned(), buffer);
                return Err(Fault::STALE);
            }
            let changes = object(&call.params, ["contentChanges"])
                .and_then(|v| v[0])
                .ok_or(Fault::PARAMS)?;
            text::change(&mut buffer.text, self.encoding, changes).ok_or(Fault::PARAMS)?;
            buffer
                .charge
                .resize(buffer.text.capacity())
                .map_err(|_| Error::Limit("editor bytes"))?;
            buffer.version = version;
            buffer.prior = None;
            buffer
        };
        self.open.insert(uri.into_owned(), next);
        Ok(())
    }

    async fn answer(&mut self, call: &Call, deadline: Instant) -> Result<String, Fault> {
        let method = Method::of(call)?;
        let uri = call.uri().ok_or(Fault::PARAMS)?;
        let prior = object(&call.params, ["previousResultId"]).ok_or(Fault::PARAMS)?[0].and_then(string);
        let buffer = self.open.get_mut(uri.as_ref()).ok_or(Fault::STALE)?;
        // Keep only a complete observation. A canceled read may leave its engine in a later revision.
        let mut workspace = if let Some(mut old) = self.workspace.take()
            && old.file == buffer.path
            // Even a successful verification can extend the input history of a long-lived connection.
            && old.engine.work().computed.len() < 65_536
            && old
                .engine
                .drifted(self.runtime)
                .await
                .map_err(|e| failed(&e))?
                .is_none()
        {
            old
        } else {
            Workspace::open(self.runtime, &self.request, &buffer.path)
                .await
                .map_err(|e| failed(&e))?
        };
        let output = buffer
            .read(
                &mut workspace,
                self.encoding,
                &method,
                prior.as_deref(),
                deadline,
                false,
            )
            .await?;
        self.workspace = Some(workspace);
        Ok(output)
    }
}

impl Buffer<'_> {
    async fn read(
        &mut self,
        workspace: &mut Workspace,
        encoding: Encoding,
        method: &Method,
        prior: Option<&str>,
        deadline: Instant,
        direct: bool,
    ) -> Result<String, Fault> {
        let (source, mut inputs) = workspace.parts();
        let snapshot = source.snapshot(self.version, self.text.as_bytes());
        self.document.update(snapshot)?;
        let action = match method {
            Method::Diagnostics => source.lint(),
            Method::Format => Action::Format(*source.options.as_ref().map_err(|e| failed(e))?),
            _ => Action::Syntax,
        };
        let reply = self.document.request(action, deadline).await?;
        let previous = self.prior.as_ref().filter(|(id, _)| Some(id.as_str()) == prior);
        let report = self
            .document
            .read(&reply, &mut inputs, snapshot, action, previous.map(|(_, id)| id))
            .await?;
        let id = match (&report.result, previous) {
            (ResultKind::Unchanged, Some((id, _))) => id.clone(),
            _ if !direct && matches!(method, Method::Diagnostics) => fs::operation_id(),
            _ => String::new(),
        };
        // An unchanged or empty pull needs no position index.
        let indexed = !matches!(&report.result, ResultKind::Unchanged)
            && !matches!(&report.result, ResultKind::Lint(findings) if findings.hits.is_empty() && report.tree.diagnostics().is_empty());
        let lines = Lines::new(if indexed { &self.text } else { "" }, encoding);
        let result = render::result(method, &lines, source, &report, &id)?;
        if Instant::now() >= deadline {
            return Err(Fault::CANCELED);
        }
        if !direct {
            if matches!(method, Method::Diagnostics) {
                self.prior = Some((id, report.id.clone()));
            }
            return Ok(result);
        }
        let mut out = Writer::new();
        out.object_start();
        out.key("type");
        out.string("syntax");
        render::identity(&mut out, source, &report);
        out.key("root");
        out.display(source.root.display());
        out.key("member");
        out.display(source.member.display());
        out.key("trial");
        out.bool(source.trial);
        out.key("edition");
        out.string(source.edition.as_str());
        out.key("grammar");
        out.string(if source.expression { "expression" } else { "items" });
        out.key("channel");
        out.string(&source.channel);
        out.key("positionEncoding");
        out.string(encoding.name());
        if let ResultKind::Format(changes) = &report.result {
            out.key("byteRanges");
            out.array_start();
            for (range, _) in changes.edits() {
                out.array_start();
                out.u64(range.start as u64);
                out.u64(range.end as u64);
                out.array_end();
            }
            out.array_end();
        }
        out.key("result");
        out.raw(&result);
        out.object_end();
        render::fits(&out)?;
        Ok(out.finish())
    }
}

/// A one-shot agent reads saved bytes unless the existing editor argument supplies a version.
pub(super) async fn query(
    runtime: &rt::Context,
    parsed: &Parsed,
    _format: Format,
    _env: Environment,
    (stdout, _): (&mut impl Write, &mut String),
) -> Result<(), Failed> {
    let (path, draft) = editor::argument(parsed, true)?;
    let inputs = inputs(parsed)?;
    let encoding = match parsed.value("encoding") {
        Some("utf-8") => Encoding::Utf8,
        _ => Encoding::Utf16,
    };
    let position = parsed
        .value("position")
        .and_then(|s| s.split_once(','))
        .and_then(|(l, c)| Some((l.parse().ok()?, c.parse().ok()?)));
    let method = match (parsed.value("operation"), parsed.value("position").is_some()) {
        (Some("diagnostics") | None, false) => Method::Diagnostics,
        (Some("format"), false) => Method::Format,
        (Some("tokens"), false) => Method::Tokens,
        (Some("folds"), false) => Method::Folds,
        (Some("symbols"), false) => Method::Symbols,
        (Some("selection"), true) if let Some(point) = position => Method::Selection(vec![point]),
        _ => {
            return Err(super::fail(
                Diagnostic::error(
                    "SR0004",
                    "use `--position line,column` only with `--operation selection`",
                ),
                EXIT_USAGE,
            ));
        }
    };
    let session = Session::new(runtime);
    let client = Client::new(runtime, &session, inputs.request(), encoding);
    let limit = match &draft {
        Some(draft) if parsed.value("timeout-ms").is_some() => draft.timeout,
        _ => LIMIT,
    };
    let deadline = Instant::now() + limit;
    let work = async {
        let mut workspace = Workspace::open(runtime, &client.request, &path)
            .await
            .map_err(|e| failed(&e))?;
        let (version, bytes) = if let Some(draft) = draft {
            let bytes = rt::request_io("sr-query-draft", || {
                let mut bytes = Vec::new();
                io::stdin()
                    .lock()
                    .take(SOURCE_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)?;
                Ok(bytes)
            })
            .await
            .map_err(|err| Fault::failed(err.to_string()))?;
            (draft.version, bytes)
        } else {
            let raw = workspace
                .engine
                .read(runtime, &path)
                .await
                .map_err(|e| failed(&e))?
                .ok_or_else(|| Fault::failed("SR0012: cannot read the Rust file"))?;
            if raw.len() > SOURCE_BYTES {
                return Err(Error::Limit("source bytes").into());
            }
            (0, raw.to_vec())
        };
        let text = String::from_utf8(bytes).map_err(|_| Fault::failed("SR8301: Rust source must be UTF-8"))?;
        let mut buffer = client.buffer(path, version, text)?;
        buffer
            .read(&mut workspace, encoding, &method, None, deadline, true)
            .await
    };
    let output = rt::until(rt::sleep(limit), work)
        .await
        .unwrap_or(Err(Fault::CANCELED))
        .map_err(|error| super::fail(Diagnostic::error("SR8301", error.1), EXIT_FAILED))?;
    writeln!(stdout, "{output}").map_err(|err| super::fail(Diagnostic::error("SR0012", err.to_string()), EXIT_FAILED))
}
