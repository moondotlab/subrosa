//! The compiler facts of saved code for an editor and for `sr query code`: the definition, the references and the hover
//! of a name, and the symbols of a project. They come from the results of the saved check (`evidence::collected`), so
//! no answer starts a compile. Before each answer, one engine verifies the inputs of those results again. The editor
//! keeps that engine and the decoded results between requests, and decodes only a new result.
//! A document whose bytes differ from its saved file gets a declined answer, until rsc maps its positions to saved names.

use std::{
    collections::BTreeMap,
    ops::Range,
    path::{Path, PathBuf},
};

use crate::{
    diagnostic::Diagnostic,
    engine::{Engine, Failure, Query, inputs::FileDigest},
    evidence::{
        Known,
        collected::{Collected, Definition, Place, Target},
    },
    exec::Retained,
    ops::query::{Request, machine_of},
    project::{self, config},
    store::Store,
    sys::{fs::EntryKind, rt},
    toolchain::Mode,
};

/// A symbol search gives at most this number of definitions, as rust-analyzer does.
const SYMBOLS: usize = 128;
/// A hover shows at most this number of lines of documentation.
const DOCS: usize = 256;
/// An engine with this number of computed facts starts again, as the engine of the syntax requests does.
const COMPUTED: usize = 65_536;

/// What a request asks of the name at a position.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Asked {
    /// The place of its definition.
    Definition,
    /// Each place that names it, and the place of its definition when `true`.
    References(bool),
    /// Its signature or type, and its documentation.
    Hover,
}

/// A range of bytes of a file on disk.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Located {
    /// The absolute path of the file.
    pub(crate) file: PathBuf,
    /// The bytes.
    pub(crate) range: Range<usize>,
    /// The line, and the column in bytes and in UTF-16 units, of the start and of the end.
    pub(crate) points: [(usize, usize, usize); 2],
}

/// A local definition that a symbol search finds.
#[derive(Debug)]
pub(crate) struct Symbol {
    pub(crate) name: String,
    /// One of the kind names of the collector.
    pub(crate) kind: &'static str,
    /// The place of its name.
    pub(crate) place: Located,
    /// The path of the module or type that holds it.
    pub(crate) container: String,
}

/// An answer of the facts.
#[derive(Debug)]
pub(crate) enum Answer {
    /// Places, in the order of their files and starts.
    Places(Vec<Located>),
    /// The name at the position and Markdown about it, or `None` when no name of the facts holds the position.
    Hover(Option<(Located, String)>),
    /// The definitions of a symbol search, the best match first.
    Symbols(Vec<Symbol>),
}

/// The facts of the saved check of one project, and the engine that verifies their inputs.
pub(crate) struct Facts {
    engine: Engine,
    /// The configuration file. The engine holds its settings, so a change of it starts a new engine.
    config: Option<PathBuf>,
    store: PathBuf,
    /// The root, as the request names it.
    root: PathBuf,
    /// The directory of the file and the directories of the open documents, which select the plan.
    plan: (PathBuf, Vec<PathBuf>),
    known: Vec<Known>,
    /// Each file of the facts that this host has, by its absolute path, with each result that holds it and the index of
    /// the file there. A place in another file, such as a file of a store package, is no answer.
    files: BTreeMap<PathBuf, Vec<(usize, u32)>>,
    /// A saved check ended, so a unit can have a new result in the store.
    checked: bool,
    /// The key of the results of `known`, while no later revision can change them.
    key: Option<<Retained as Query>::Key>,
    /// The charge of the decoded facts to the buffers of the runtime.
    charge: rt::Reservation,
}

fn declined(reason: &str) -> Diagnostic {
    Diagnostic::error("SR8302", reason)
}

impl Facts {
    /// The facts for `file`, with the directories `others` of the open documents of an editor, from the results of the
    /// plan of their saved check ([`super::saved`]). The engine of `held` verifies its inputs again, and each result
    /// that it decoded serves again. It reads the store again only after a saved check, for the plan of other packages,
    /// or for a file that no result holds while a unit has no result. No read starts a compile, a download or a write
    /// of a lock.
    ///
    /// # Errors
    ///
    /// SR5001 without a store, SR8302 when the decoded facts exceed the buffers of the runtime, and the errors of the
    /// project and of its plan.
    pub(crate) async fn read(
        held: Option<Self>,
        runtime: &rt::Context,
        request: &Request<'_>,
        (file, others): (&Path, &[PathBuf]),
    ) -> Result<Self, Failure> {
        let start = (file.parent()).ok_or_else(|| vec![Diagnostic::error("SR0004", "give a Rust file path")])?;
        let plan = (start.to_owned(), others.to_vec());
        let mut facts = match held {
            Some(mut facts) if facts.engine.work().computed.len() < COMPUTED => {
                // Only a check can give a result to a unit that has none. A unit with a result gives no new file
                // while its inputs hold.
                let held =
                    facts.files.contains_key(file) || facts.known.iter().all(|known| known.record.producer.is_some());
                match facts.engine.drifted(runtime).await? {
                    None if facts.plan == plan && !facts.checked && held => return Ok(facts),
                    // Only a check gives a unit a new result, so the revision of the reads plans other documents.
                    None if !facts.checked && held => facts,
                    None => {
                        facts.engine.next_revision();
                        Self { key: None, ..facts }
                    }
                    Some(path) if Some(&path) != facts.config.as_ref() => Self { key: None, ..facts },
                    Some(_) => Self::open(runtime, request, facts.known).await?,
                }
            }
            held => Self::open(runtime, request, held.map(|facts| facts.known).unwrap_or_default()).await?,
        };
        let root = project::find(runtime, &mut facts.engine, start).await?;
        let (planned, _) = super::request(runtime, &mut facts.engine, &root, start, others).await?;
        let key = ((*root).clone(), planned, (Mode::Check, facts.store.clone()));
        if facts.key.as_ref() == Some(&key) {
            facts.plan = plan;
            return Ok(facts);
        }
        let records = (*facts.engine.get::<Retained>(runtime, &key).await?).clone();
        let (store, held) = (Store::new(facts.store.clone()), std::mem::take(&mut facts.known));
        facts.known = runtime
            .blocking(0, move || Retained::facts(&store, records, &held))
            .await;
        facts.root = root.dir.to_path_buf();
        facts.files.clear();
        for (unit, known) in facts.known.iter().enumerate() {
            let Some(collected) = known.collected() else { continue };
            for (index, file) in (0..).zip(&collected.files) {
                (facts.files.entry(facts.root.join(&file.name)).or_default()).push((unit, index));
            }
        }
        let mut paths = facts.files.keys().cloned().collect::<Vec<_>>().into_iter();
        loop {
            let stats = runtime.metadata_many(&mut paths).await;
            if stats.is_empty() {
                break;
            }
            for (path, stat) in stats {
                if !stat.is_ok_and(|stat| stat.kind == EntryKind::File) {
                    facts.files.remove(&path);
                }
            }
        }
        let bytes = facts.collected().map(Collected::bytes).sum();
        (facts.charge.resize(bytes))
            .map_err(|_| vec![declined("the compiler facts exceed the memory of the editor")])?;
        (facts.plan, facts.checked, facts.key) = (plan, false, Some(key));
        Ok(facts)
    }

    /// A new engine with the settings of `request`, and the decoded results `known` of an earlier engine.
    async fn open(runtime: &rt::Context, request: &Request<'_>, known: Vec<Known>) -> Result<Self, Failure> {
        let mut engine = Engine::new(runtime, request.env.without_tokens());
        let config = config::file(&request.env.vars);
        if let Some(settings) = &config {
            engine.get::<FileDigest>(runtime, settings).await?;
        }
        let mut machine = machine_of(runtime, request).await?;
        let store = machine.store.clone().ok_or_else(|| {
            let error = Diagnostic::error("SR5001", "no store is configured, so nothing can read compiler facts");
            vec![error.help("set the `store` key to a directory, or remove its empty value")]
        })?;
        engine.share(store.clone());
        // A read of facts installs no toolchain and writes no lock.
        machine.settings.retain(|setting| setting.key != "dist");
        machine.lend(&mut engine, request.env);
        engine.lend(crate::resolve::Report {
            locked: true,
            now: crate::resolve::instant(),
            ..crate::resolve::Report::default()
        });
        let charge = (runtime.buffers().reserve(0)).map_err(|error| vec![declined(&error.to_string())])?;
        Ok(Self {
            engine,
            config,
            store,
            root: PathBuf::new(),
            plan: (PathBuf::new(), Vec::new()),
            known,
            files: BTreeMap::new(),
            checked: false,
            key: None,
            charge,
        })
    }

    /// Takes the end of a saved check: the next read takes the results of the store again.
    pub(crate) fn checked(&mut self) {
        self.checked = true;
    }

    /// Each decoded result.
    fn collected(&self) -> impl Iterator<Item = &Collected> {
        self.known.iter().filter_map(|known| Some(&**known.collected()?))
    }

    fn located(&self, collected: &Collected, place: Place) -> Located {
        let file = &collected.files[place.file as usize];
        Located {
            file: self.root.join(&file.name),
            range: place.start as usize..place.end as usize,
            points: [file.point(place.start), file.point(place.end)],
        }
    }

    /// The answer of `asked` for the name that holds byte `at` of `file`, whose bytes are `bytes`: those of an open
    /// document or of the saved file.
    ///
    /// # Errors
    ///
    /// SR8302 declines bytes that differ from the saved file, and a file that no current result holds.
    pub(crate) async fn answer(
        &self,
        runtime: &rt::Context,
        (file, bytes, at): (&Path, &[u8], usize),
        asked: Asked,
    ) -> Result<Answer, Diagnostic> {
        let (_, read) = runtime.read(file.to_owned()).await;
        if !read.is_ok_and(|(_, saved)| saved.is_some_and(|saved| *saved == *bytes)) {
            return Err(declined("the document differs from its saved file").help("save it, then ask again"));
        }
        let at = u32::try_from(at).map_err(|_| declined("the file is larger than its facts"))?;
        // Each result that holds the file, and the name at the position in it.
        let holders = self.files.get(file).map_or(&[][..], Vec::as_slice);
        let found: Vec<_> = (holders.iter())
            .filter_map(|&(unit, index)| {
                let collected = &**self.known.get(unit)?.collected()?;
                let (place, target) = collected.at(index, at)?;
                Some((collected, place, target))
            })
            .collect();
        if holders.is_empty() {
            return Err(if self.known.iter().any(|known| known.record.producer.is_none()) {
                declined("no current check result holds this file").help("save the file, or run `sr check`")
            } else {
                declined("the check of this file gave no compiler facts")
                    .help("facts need a nightly toolchain with `rustc-dev` and a check with no error")
            });
        }
        let Some(&(collected, place, target)) = found.first() else {
            return Ok(match asked {
                Asked::Hover => Answer::Hover(None),
                Asked::Definition | Asked::References(_) => Answer::Places(Vec::new()),
            });
        };
        let mut answer = match (asked, target) {
            (Asked::Hover, _) => Answer::Hover(Some((
                self.located(collected, place),
                self.hover(runtime, collected, target).await,
            ))),
            (Asked::Definition, Target::Binding(binding)) => Answer::Places(vec![
                self.located(collected, collected.bindings[binding as usize].place),
            ]),
            (Asked::Definition, Target::Definition(index)) => {
                let (holder, definition) = self.best(collected, &collected.definitions[index as usize]);
                let place = definition.name_place.map(|place| self.located(holder, place));
                Answer::Places(place.into_iter().collect())
            }
            (Asked::References(declaration), _) => Answer::Places(self.references(&found, declaration)),
        };
        if let Answer::Places(places) = &mut answer {
            places.retain(|place| self.files.contains_key(&place.file));
        }
        Ok(answer)
    }

    /// The index of each definition in each result that is `definition` of `collected`: each one with the same place of
    /// its name, which the lib and the test compile of a crate share, else each one with the same `DefPathHash`, which
    /// differs between those compiles.
    fn same(&self, collected: &Collected, definition: &Definition) -> Vec<(&Collected, Vec<u32>)> {
        let place = definition.name_place.map(|place| self.located(collected, place));
        let same = |other: &Collected, candidate: &Definition| match (&place, candidate.name_place) {
            (Some(place), Some(at)) => {
                candidate.name == definition.name
                    && place.range == (at.start as usize..at.end as usize)
                    && self.root.join(&other.files[at.file as usize].name) == place.file
            }
            (None, None) => candidate.id == definition.id,
            _ => false,
        };
        (self.collected())
            .map(|other| {
                let indices = (0..)
                    .zip(&other.definitions)
                    .filter(|(_, candidate)| same(other, candidate));
                (other, indices.map(|(index, _)| index).collect())
            })
            .collect()
    }

    /// The facts of `definition` of `collected` with the most places: a local definition first.
    fn best<'a>(&'a self, collected: &'a Collected, definition: &'a Definition) -> (&'a Collected, &'a Definition) {
        (self.same(collected, definition).into_iter())
            .flat_map(|(other, indices)| {
                indices
                    .into_iter()
                    .map(move |index| (other, &other.definitions[index as usize]))
            })
            .min_by_key(|(_, definition)| (!definition.local, definition.head.is_none()))
            .unwrap_or((collected, definition))
    }

    /// Each place that names the target of `found`, in each result, and its definition with `declaration`. A binding is
    /// local to the results in `found`, and each of them has its own index of it.
    fn references(&self, found: &[(&Collected, Place, Target)], declaration: bool) -> Vec<Located> {
        let mut places = Vec::new();
        match found.first() {
            None => {}
            Some(&(first, _, Target::Definition(index))) => {
                let definition = &first.definitions[index as usize];
                for (collected, targets) in self.same(first, definition) {
                    let named = (collected.references.iter()).filter(
                        |reference| matches!(reference.target, Target::Definition(index) if targets.contains(&index)),
                    );
                    places.extend(named.map(|reference| self.located(collected, reference.place)));
                }
                let (holder, definition) = self.best(first, definition);
                let place = definition.name_place.filter(|_| declaration);
                places.extend(place.map(|place| self.located(holder, place)));
            }
            Some((_, _, Target::Binding(_))) => {
                for &(collected, _, target) in found {
                    let Target::Binding(binding) = target else { continue };
                    let named = collected
                        .references
                        .iter()
                        .filter(|reference| reference.target == target);
                    places.extend(named.map(|reference| self.located(collected, reference.place)));
                    if declaration {
                        places.push(self.located(collected, collected.bindings[binding as usize].place));
                    }
                }
            }
        }
        places.sort_by(|a, b| (&a.file, a.range.start, a.range.end).cmp(&(&b.file, b.range.start, b.range.end)));
        places.dedup();
        places
    }

    /// Markdown for `target` of `collected`, as rust-analyzer shows it: the type of a binding, or the parent path, the
    /// head and the documentation of a definition. A module shows its name, because its head is the whole module.
    async fn hover(&self, runtime: &rt::Context, collected: &Collected, target: Target) -> String {
        let text = async |place: &Located| {
            let (_, read) = runtime.read(place.file.clone()).await;
            String::from_utf8(read.ok()?.1?.to_vec()).ok()
        };
        let definition = match target {
            Target::Binding(index) => {
                let binding = &collected.bindings[index as usize];
                let place = self.located(collected, binding.place);
                let name = text(&place)
                    .await
                    .and_then(|text| Some(text.get(place.range)?.to_owned()));
                return format!("```rust\nlet {}: {}\n```", name.unwrap_or_default(), binding.ty);
            }
            Target::Definition(index) => &collected.definitions[index as usize],
        };
        let (holder, definition) = self.best(collected, definition);
        let mut shown = None;
        if let Some(head) = definition.head.filter(|_| definition.kind != "module") {
            let place = self.located(holder, head);
            shown = text(&place).await.and_then(|text| {
                let (head, docs) = (text.get(place.range.clone())?, docs(&text, place.range.start));
                let docs = if docs.is_empty() {
                    docs
                } else {
                    format!("\n\n---\n\n{docs}")
                };
                Some(format!("```rust\n{head}\n```{docs}"))
            });
        }
        let shown = shown.unwrap_or_else(|| {
            let kind = if definition.kind == "module" {
                "mod"
            } else {
                definition.kind
            };
            format!("```rust\n{kind} {}\n```", definition.name)
        });
        match definition.path.rsplit_once("::") {
            Some((parent, _)) => format!("```rust\n{parent}\n```\n\n{shown}"),
            None => shown,
        }
    }

    /// The local definitions whose names hold the letters of `query` in order, in any case: an equal name first, then a
    /// name that starts with it, then the others, each group by name. Each place of a name comes once.
    pub(crate) fn symbols(&self, query: &str) -> Answer {
        let query = query.to_lowercase();
        let rank = |name: &str| {
            let name = name.to_lowercase();
            let mut letters = name.chars();
            let ordered = query.chars().all(|letter| letters.any(|other| other == letter));
            ordered.then(|| u8::from(name != query) + u8::from(!name.starts_with(&query)))
        };
        let mut found = Vec::new();
        for collected in self.collected() {
            for definition in &collected.definitions {
                let listed = !matches!(
                    definition.kind,
                    "type-parameter" | "const-parameter" | "crate" | "other"
                );
                if let (true, true, Some(place), Some(rank)) =
                    (definition.local, listed, definition.name_place, rank(&definition.name))
                {
                    let place = self.located(collected, place);
                    if self.files.contains_key(&place.file) {
                        found.push((rank, definition, place));
                    }
                }
            }
        }
        // The lib and the test compile of a crate give one definition at one place.
        found.sort_by(|a, b| {
            let (a, b) = (
                (a.0, &a.1.name, &a.2.file, a.2.range.start),
                (b.0, &b.1.name, &b.2.file, b.2.range.start),
            );
            a.cmp(&b)
        });
        found.dedup_by(|a, b| a.2 == b.2);
        let symbols = found.into_iter().take(SYMBOLS).map(|(_, definition, place)| Symbol {
            name: definition.name.clone(),
            kind: definition.kind,
            place,
            container: (definition.path.rsplit_once("::")).map_or_else(String::new, |(parent, _)| parent.to_owned()),
        });
        Answer::Symbols(symbols.collect())
    }
}

/// The outer documentation comments (`///`) above the line of byte `start` of `text`, over plain comments and over
/// attributes of one line.
fn docs(text: &str, start: usize) -> String {
    let line = text
        .get(..start)
        .map_or(0, |before| before.rfind('\n').map_or(0, |at| at + 1));
    let mut lines = Vec::new();
    for above in text.get(..line).unwrap_or_default().lines().rev().take(DOCS) {
        let above = above.trim_start();
        match above.strip_prefix("///") {
            Some(doc) if !doc.starts_with('/') => lines.push(doc.strip_prefix(' ').unwrap_or(doc)),
            _ if above.starts_with("//") || above.starts_with("#[") && above.trim_end().ends_with(']') => {}
            _ => break,
        }
    }
    lines.reverse();
    lines.join("\n")
}
