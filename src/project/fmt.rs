//! The native check of `sr fmt`: each crate root and each module file that it declares, formatted by rsc with the
//! settings of the nearest rustfmt configuration up to the root. It runs unless `[format] engine` selects rustfmt.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    diagnostic::Diagnostic,
    digest::B3,
    engine::{Cx, Failure, Query, Reads, Value, inputs::FileDigest},
    exec::Format,
    format::state::persist,
    project::{
        self, Edition, Load, Resolve, Root, RustSources,
        modules::{Children, declared, module_dir},
    },
    sys::{fs::slashed, rt},
};

/// The files of one project that one check reads at most.
const FILES: usize = 100_000;
/// The bytes of the files that one batch of layouts holds at once.
const BATCH: usize = 64 << 20;

/// The native check of each crate root of a project.
pub(crate) struct Natively;

/// What the native check gave.
#[derive(Debug, Default)]
pub(crate) struct Native {
    /// Each crate root, with the digest of its diff when one of its files drifts.
    pub(crate) roots: Vec<Format>,
    /// Each file that drifts, relative to the root, with the digest of the bytes that the check read and its text.
    pub(crate) files: Vec<(String, B3, String)>,
    /// The diff of each crate root that drifts, in the order of the roots, as `rustfmt --check` prints it.
    pub(crate) diffs: Vec<String>,
}

persist!(Native { roots, files, diffs });

/// The check of one file, which [`Natively`] keeps while the file and the sources of its package stay the same.
pub(crate) struct Checked;

/// The formatted text of a file that drifts, and the hunks of its diff.
type Drift = Option<(String, Vec<(usize, String)>)>;

/// What the check of one file gave: the digest of the bytes that it read, its drift, and each child file that its `mod`
/// declarations select.
type File = (B3, Drift, Children);

impl Query for Checked {
    const NAME: &'static str = "NativeFormattedFile";
    /// The package directory and the file from there, the directory of the children of the file, and the digest of its
    /// edition and its options.
    type Key = ((PathBuf, PathBuf), PathBuf, B3);
    type Value = File;

    // Only `Natively` formats, a batch at a time. It replaces this record after one of its reads changes.
    async fn compute(_: &mut Cx<'_>, _: &Self::Key) -> Result<File, Failure> {
        Err(Vec::new())
    }
}

/// A file that the native check formats, with the settings of the crate root that declares it.
#[derive(Clone)]
struct Pending {
    /// The package directory, relative to the root.
    dir: PathBuf,
    /// The package directory.
    package: PathBuf,
    /// The file, relative to the package directory.
    file: PathBuf,
    /// The directory of the children of the file.
    base: PathBuf,
    edition: Edition,
    options: rsc_fmt::Options,
    /// The digest of `edition` and `options`.
    settings: B3,
}

impl Pending {
    fn key(&self) -> <Checked as Query>::Key {
        (
            (self.package.clone(), self.file.clone()),
            self.base.clone(),
            self.settings,
        )
    }

    fn path(&self) -> PathBuf {
        self.package.join(&self.file)
    }

    /// The file relative to the root, with `/`, as the diff names it.
    fn shown(&self) -> String {
        slashed(&self.dir.join(&self.file))
    }

    fn child(&self, (_, file, base): &(usize, PathBuf, PathBuf)) -> Self {
        Self {
            file: file.clone(),
            base: base.clone(),
            ..self.clone()
        }
    }
}

impl Query for Natively {
    const NAME: &'static str = "NativeFormatted";
    type Key = Root;
    type Value = Native;

    async fn compute(cx: &mut Cx<'_>, root: &Root) -> Result<Native, Failure> {
        let mut roots = Vec::new();
        for (dir, file, edition, format) in crate_roots(cx, root).await? {
            let options = settings(cx, root, &format.path, edition).await?;
            let pending = Pending {
                package: root.dir.join(&dir),
                dir,
                base: module_dir(&file, true),
                file,
                edition,
                options,
                settings: B3::of(format!("{} {options:?}", edition.as_str()).as_bytes()),
            };
            roots.push((format, pending));
        }
        let checked = check_all(cx, roots.iter().map(|(_, pending)| pending.clone()).collect()).await?;
        // A file that two crate roots declare drifts once, for the first root, as `cargo fmt` prints it.
        let mut native = Native::default();
        let mut seen = BTreeSet::new();
        for (mut format, pending) in roots {
            let mut diff = String::new();
            let mut stack = vec![pending];
            while let Some(pending) = stack.pop() {
                let shown = pending.shown();
                if !seen.insert(shown.clone()) {
                    continue;
                }
                let (digest, drift, children) = &checked[&pending.key()];
                if let Some((text, hunks)) = drift {
                    diff.push_str(&titled(&shown, hunks));
                    native.files.push((shown, *digest, text.clone()));
                }
                // Declaration order, as rustfmt visits the children.
                stack.extend(children.iter().rev().map(|child| pending.child(child)));
            }
            if !diff.is_empty() {
                format.drift = Some(B3::of(diff.as_bytes()));
                native.diffs.push(diff);
            }
            native.roots.push(format);
        }
        Ok(native)
    }
}

/// The check of each file that `level` reaches, a level of the module tree at a time. A file keeps its record while
/// none of its reads change. The others of a level are read, then formatted together.
async fn check_all(
    cx: &mut Cx<'_>,
    mut level: Vec<Pending>,
) -> Result<BTreeMap<<Checked as Query>::Key, File>, Failure> {
    let mut checked = BTreeMap::new();
    let mut known = BTreeSet::new();
    while !level.is_empty() {
        level.retain(|pending| known.insert(pending.key()));
        if known.len() > FILES {
            return Err(vec![Diagnostic::error(
                "SR8201",
                format!("more than {FILES} files to format"),
            )]);
        }
        let (mut batch, mut bytes) = (Vec::new(), 0);
        for pending in &level {
            if let Some(saved) = cx.recall::<Checked>(&pending.key(), |_| true).await? {
                checked.insert(pending.key(), (*saved).clone());
                continue;
            }
            let Some((digest, source)) = cx.take_hashed(&pending.path()).await? else {
                let message = format!("cannot read `{}`", pending.shown());
                return Err(vec![Diagnostic::error("SR8201", message)]);
            };
            let sources = cx.get::<RustSources>(&pending.package).await?;
            bytes += source.len();
            batch.push((pending.clone(), digest, source, sources));
            if bytes >= BATCH {
                format_batch(cx, std::mem::take(&mut batch), &mut checked).await?;
                bytes = 0;
            }
        }
        format_batch(cx, batch, &mut checked).await?;
        level = (level.iter())
            .flat_map(|pending| checked[&pending.key()].2.iter().map(|child| pending.child(child)))
            .collect();
    }
    Ok(checked)
}

/// A file that the check read: what to format, the digest and the bytes of the file, and the sources of its package.
type Read = (Pending, B3, Arc<rt::Bytes>, Value<Vec<(String, PathBuf)>>);

/// Formats each file of `batch` on the threads of the jobs, and keeps the record of each in `checked` and in the engine.
async fn format_batch(
    cx: &mut Cx<'_>,
    batch: Vec<Read>,
    checked: &mut BTreeMap<<Checked as Query>::Key, File>,
) -> Result<(), Failure> {
    let jobs = cx.runtime().tokens().count();
    let bytes = batch.iter().map(|(_, _, source, _)| source.len()).sum();
    let (batch, results) = cx
        .compute(bytes, move || {
            let results = parallel(&batch, jobs, |(pending, _, source, sources)| {
                format_file(pending, source, sources)
            });
            (batch, results)
        })
        .await;
    for ((pending, digest, _, _), result) in batch.into_iter().zip(results) {
        let (drift, children) = result?;
        // The record reads the file and the sources of its package, as the check read them.
        let since = cx.mark();
        cx.get::<FileDigest>(&pending.path()).await?;
        cx.get::<RustSources>(&pending.package).await?;
        let file = (digest, drift, children);
        cx.remember::<Checked>(&pending.key(), file.clone(), since).await?;
        checked.insert(pending.key(), file);
    }
    Ok(())
}

/// Parses and formats one file, and gives its drift and the child files that its declarations select.
fn format_file(pending: &Pending, source: &[u8], sources: &[(String, PathBuf)]) -> Result<(Drift, Children), Failure> {
    let tree = rsc_syntax::parse(source, project::syntax(pending.edition));
    let output = project::format_tree(&tree, pending.options).map_err(|(range, reason)| {
        let message = format!("cannot format `{}` at {range:?} — {reason}", pending.shown());
        vec![Diagnostic::error("SR8201", message)]
    })?;
    let drift = match *output != *source {
        true => {
            let text = String::from_utf8(output.into_owned()).map_err(|_| {
                let message = format!("cannot format `{}` as UTF-8", pending.shown());
                vec![Diagnostic::error("SR8201", message)]
            })?;
            let hunks = hunks(&String::from_utf8_lossy(source), &text);
            Some((text, hunks))
        }
        false => None,
    };
    Ok((drift, declared(&tree, &pending.file, pending.base.clone(), sources)?))
}

/// `check` of each item of `work`, on at most `threads` threads that take the next item when they finish one, in the
/// order of `work`.
fn parallel<T: Sync, R: Send>(work: &[T], threads: usize, check: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.max(1).min(work.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = work.get(at) else { return done };
                        done.push((at, check(item)));
                    }
                })
            })
            .collect();
        (workers.into_iter())
            .flat_map(|worker| worker.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
            .collect()
    });
    done.sort_unstable_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, result)| result).collect()
}

/// The edition and the options of the crate root that holds the file `path` of the project at `root`, as the native
/// check formats that file. SR4003 when no crate root holds it.
pub(crate) async fn held(
    cx: &mut impl Reads,
    root: &Root,
    path: &Path,
) -> Result<(Edition, rsc_fmt::Options), Failure> {
    let roots = crate_roots(cx, root).await?;
    let formats: Vec<Format> = roots.iter().map(|(.., format)| format.clone()).collect();
    let format = crate::exec::holder(&formats, (&root.dir, path))?;
    let edition = Edition::parse(&format.edition).expect("the edition of a crate");
    Ok((edition, settings(cx, root, &format.path, edition).await?))
}

/// The options of the crate root `shown`, relative to the root, with `/`: the nearest rustfmt configuration from its
/// directory up to the root, as the editor reads it. SR8202 for an edition outside launch, or a configuration whose
/// `edition` differs from that of the crate.
async fn settings(
    cx: &mut impl Reads,
    root: &Root,
    shown: &str,
    edition: Edition,
) -> Result<rsc_fmt::Options, Failure> {
    if matches!(edition, Edition::E2015 | Edition::E2018) {
        let message = format!("`{shown}` uses Rust {}, which requires rustfmt", edition.as_str());
        return Err(vec![
            Diagnostic::error("SR8202", message).help("select rustfmt with `[format] engine = \"rustfmt\"`"),
        ]);
    }
    let dir = root
        .dir
        .join(Path::new(shown).parent().unwrap_or_else(|| Path::new("")));
    let dirs = dir.ancestors().take_while(|parent| parent.starts_with(&root.dir));
    let (configured, options) = project::format_settings(cx, dirs, edition).await?;
    if configured != edition {
        let message = format!("the format edition of `{shown}` differs from its source edition");
        return Err(vec![Diagnostic::error("SR8202", message)]);
    }
    Ok(options)
}

/// The root file of each crate of each member of the project at `root`, once for each file: its package directory
/// relative to the root, its path from there, its edition, and its check with no drift.
pub(crate) async fn crate_roots(
    cx: &mut impl Reads,
    root: &Root,
) -> Result<Vec<(PathBuf, PathBuf, Edition, Format)>, Failure> {
    let outline = cx.get::<Load>(root).await?;
    let mut roots: Vec<(PathBuf, PathBuf, Edition, Format)> = Vec::new();
    for dir in outline.packages.iter() {
        let package = cx.get::<Resolve>(&(root.clone(), dir.to_path_buf())).await?;
        let names = cx.names().read();
        for krate in &package.crates {
            let file = PathBuf::from(names.text(krate.path));
            let path = slashed(&dir.join(&file));
            if roots.iter().any(|(.., known)| known.path == path) {
                continue;
            }
            let format = Format {
                package: names.text(package.name).to_owned(),
                krate: names.text(krate.name).to_owned(),
                kind: krate.kind,
                path,
                edition: krate.edition.as_str().to_owned(),
                config: None,
                drift: None,
            };
            roots.push((dir.to_path_buf(), file, krate.edition, format));
        }
    }
    Ok(roots)
}

/// The bytes of `source`, formatted with its Rust edition and `options` on the compute worker, with no store and no
/// process. SR8201 with the range of a syntax error.
pub(crate) async fn format_buffer(
    runtime: &rt::Context,
    (path, source): (&Path, Vec<u8>),
    (edition, options): (project::Edition, rsc_fmt::Options),
) -> Result<rt::Bytes, Failure> {
    let budget = runtime.buffers().clone();
    let format = move || {
        let tree = rsc_syntax::parse(&source, project::syntax(edition));
        let output = project::format_tree(&tree, options)?;
        budget
            .read(output.as_ref(), output.len() as u64)
            .map_err(|error| (0..source.len(), error.to_string()))
    };
    runtime.compute(format).await.map_err(|(range, reason)| {
        vec![Diagnostic::error("SR8201", format!("{} at {range:?} — {reason}", slashed(path))).label(range, reason)]
    })
}

/// One line of a diff: unchanged, only in the original, or only in the formatted text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line<'a> {
    Both(&'a str),
    Original(&'a str),
    Formatted(&'a str),
}

/// The cells of the table of the longest common subsequence. A larger change gives all of its original lines, then all
/// of its formatted lines, which is what the walk below gives for a table of zeros.
const TABLE: usize = 1 << 22;

/// The lines of `original` and `formatted` in order, as `diff::lines` 0.1.13 of rustfmt gives them: `str::lines`, their
/// common prefix and suffix, the longest common subsequence of the rest walked back from its end (a formatted line first,
/// then an original line, then a common one), and one empty line for a final line end.
fn lines<'a>(original: &'a str, formatted: &'a str) -> Vec<Line<'a>> {
    let (a, b): (Vec<&str>, Vec<&str>) = (original.lines().collect(), formatted.lines().collect());
    let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (x, y) = (&a[prefix..a.len() - suffix], &b[prefix..b.len() - suffix]);
    let mut out: Vec<Line<'a>> = a[..prefix].iter().map(|&line| Line::Both(line)).collect();
    if (x.len() + 1).saturating_mul(y.len() + 1) > TABLE {
        out.extend(x.iter().map(|&line| Line::Original(line)));
        out.extend(y.iter().map(|&line| Line::Formatted(line)));
    } else {
        // `table[i * width + j]` is the length of the common subsequence of `x[..i]` and `y[..j]`.
        let width = y.len() + 1;
        let mut table = vec![0u32; (x.len() + 1) * width];
        for (i, l) in x.iter().enumerate() {
            for (j, r) in y.iter().enumerate() {
                table[(i + 1) * width + j + 1] = if l == r {
                    table[i * width + j] + 1
                } else {
                    table[i * width + j + 1].max(table[(i + 1) * width + j])
                };
            }
        }
        let (start, (mut i, mut j)) = (out.len(), (x.len(), y.len()));
        loop {
            let here = table[i * width + j];
            if j > 0 && (i == 0 || here == table[i * width + j - 1]) {
                j -= 1;
                out.push(Line::Formatted(y[j]));
            } else if i > 0 && (j == 0 || here == table[(i - 1) * width + j]) {
                i -= 1;
                out.push(Line::Original(x[i]));
            } else if i > 0 && j > 0 {
                (i, j) = (i - 1, j - 1);
                out.push(Line::Both(x[i]));
            } else {
                break;
            }
        }
        out[start..].reverse();
    }
    out.extend(a[a.len() - suffix..].iter().map(|&line| Line::Both(line)));
    match (original.ends_with('\n'), formatted.ends_with('\n')) {
        (true, true) => out.push(Line::Both("")),
        (true, false) => out.push(Line::Original("")),
        (false, true) => out.push(Line::Formatted("")),
        (false, false) => {}
    }
    out
}

/// The hunks of the diff of `rustfmt --check`: each change with three lines of context, and the number of its first line
/// in the original. `make_diff` of rustfmt gives them. None when only the line ends differ.
fn hunks(original: &str, formatted: &str) -> Vec<(usize, String)> {
    const CONTEXT: usize = 3;
    let mut hunks: Vec<(usize, String)> = Vec::new();
    let mut queue: std::collections::VecDeque<&str> = std::collections::VecDeque::with_capacity(CONTEXT);
    let mut since = CONTEXT + 1;
    let mut line_orig = 1;
    for line in lines(original, formatted) {
        let (prefix, text) = match line {
            Line::Both(text) => {
                if queue.len() >= CONTEXT {
                    queue.pop_front();
                }
                if since < CONTEXT {
                    if let Some((_, body)) = hunks.last_mut() {
                        body.extend([" ", text, "\n"]);
                    }
                } else {
                    queue.push_back(text);
                }
                line_orig += 1;
                since += 1;
                continue;
            }
            Line::Original(text) => ("-", text),
            Line::Formatted(text) => ("+", text),
        };
        if since >= CONTEXT {
            hunks.push((line_orig - queue.len(), String::new()));
        }
        let (_, body) = hunks.last_mut().expect("a hunk");
        while let Some(context) = queue.pop_front() {
            body.extend([" ", context, "\n"]);
        }
        body.extend([prefix, text, "\n"]);
        line_orig += usize::from(prefix == "-");
        since = 0;
    }
    hunks
}

/// The diff of `rustfmt --check` for the file `shown` from its `hunks`: each under the title `Diff in {shown}:{line}:`, as
/// `print_diff` of rustfmt prints it.
fn titled(shown: &str, hunks: &[(usize, String)]) -> String {
    if hunks.is_empty() {
        return format!("Incorrect newline style in {shown}\n");
    }
    (hunks.iter())
        .map(|(line, body)| format!("Diff in {shown}:{line}:\n{body}"))
        .collect()
}
