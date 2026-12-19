//! The native check of `sr fmt`: each crate root and each module file that it declares, formatted by rsc with the
//! settings of the nearest rustfmt configuration up to the root. It runs unless `[format] engine` selects rustfmt.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use crate::{
    diagnostic::Diagnostic,
    digest::B3,
    engine::{Cx, Failure, Query, Reads},
    exec::Format,
    format::state::persist,
    project::{
        self, Edition, Load, Resolve, Root, RustSources,
        modules::{declared, module_dir},
    },
    sys::{fs::slashed, rt},
};

/// The files of one project that one check reads at most.
const FILES: usize = 100_000;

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

impl Query for Natively {
    const NAME: &'static str = "NativeFormatted";
    type Key = Root;
    type Value = Native;

    async fn compute(cx: &mut Cx<'_>, root: &Root) -> Result<Native, Failure> {
        let outline = cx.get::<Load>(root).await?;
        let mut native = Native::default();
        // A file that two crate roots declare is formatted once, for the first root.
        let mut seen = BTreeSet::new();
        for dir in outline.packages.iter() {
            let package = cx.get::<Resolve>(&(root.clone(), dir.to_path_buf())).await?;
            let crates: Vec<_> = {
                let names = cx.names().read();
                (package.crates.iter())
                    .map(|krate| {
                        let file = PathBuf::from(names.text(krate.path));
                        let format = Format {
                            package: names.text(package.name).to_owned(),
                            krate: names.text(krate.name).to_owned(),
                            kind: krate.kind,
                            path: slashed(&dir.join(&file)),
                            edition: krate.edition.as_str().to_owned(),
                            config: None,
                            drift: None,
                        };
                        (file, krate.edition, format)
                    })
                    .collect()
            };
            let package_dir = root.dir.join(dir);
            let sources = cx.get::<RustSources>(&package_dir).await?;
            for (file, edition, mut format) in crates {
                if native.roots.iter().any(|known| known.path == format.path) {
                    continue;
                }
                let options = settings(cx, root, &format.path, edition).await?;
                let mut diff = String::new();
                let mut pending = vec![(file.clone(), module_dir(&file, true))];
                while let Some((file, base)) = pending.pop() {
                    let shown = slashed(&dir.join(&file));
                    if !seen.insert(shown.clone()) {
                        continue;
                    }
                    if seen.len() > FILES {
                        return Err(vec![Diagnostic::error(
                            "SR8201",
                            format!("more than {FILES} files to format"),
                        )]);
                    }
                    let Some((digest, bytes)) = cx.take_hashed(&package_dir.join(&file)).await? else {
                        return Err(vec![Diagnostic::error("SR8201", format!("cannot read `{shown}`"))]);
                    };
                    // Parsing, layout and the diff run on the compute worker, so the engine keeps its turn.
                    let (sources, named, size) = (sources.clone(), shown.clone(), bytes.len());
                    let (formatted, children) = cx
                        .compute(size, move || {
                            let source: &[u8] = &bytes;
                            let tree = rsc_syntax::parse(source, project::syntax(edition));
                            let output = project::format_tree(&tree, options).map_err(|(range, reason)| {
                                let message = format!("cannot format `{named}` at {range:?} — {reason}");
                                vec![Diagnostic::error("SR8201", message)]
                            })?;
                            let formatted = match *output != *source {
                                true => {
                                    let text = String::from_utf8(output.into_owned()).map_err(|_| {
                                        vec![Diagnostic::error("SR8201", format!("cannot format `{named}` as UTF-8"))]
                                    })?;
                                    let diff = rustfmt_diff(&named, &String::from_utf8_lossy(source), &text);
                                    Some((text, diff))
                                }
                                false => None,
                            };
                            Ok::<_, Failure>((formatted, declared(&tree, &file, base, &sources)?))
                        })
                        .await?;
                    if let Some((text, file_diff)) = formatted {
                        diff.push_str(&file_diff);
                        native.files.push((shown, digest, text));
                    }
                    // Declaration order, as rustfmt visits the children.
                    pending.extend(children.into_iter().rev().map(|(_, child, base)| (child, base)));
                }
                if !diff.is_empty() {
                    format.drift = Some(B3::of(diff.as_bytes()));
                    native.diffs.push(diff);
                }
                native.roots.push(format);
            }
        }
        Ok(native)
    }
}

/// The edition and the options of the crate root that holds the file `path` of the project at `root`, as the native
/// check formats that file. SR4003 when no crate root holds it.
pub(crate) async fn held(
    cx: &mut impl Reads,
    root: &Root,
    path: &Path,
) -> Result<(Edition, rsc_fmt::Options), Failure> {
    let roots = crate_roots(cx, root).await?;
    let format = crate::exec::holder(&roots, (&root.dir, path))?;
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

/// The root file of each crate of each member of the project at `root`, once for each file, with no drift.
pub(crate) async fn crate_roots(cx: &mut impl Reads, root: &Root) -> Result<Vec<Format>, Failure> {
    let outline = cx.get::<Load>(root).await?;
    let mut roots: Vec<Format> = Vec::new();
    for dir in outline.packages.iter() {
        let package = cx.get::<Resolve>(&(root.clone(), dir.to_path_buf())).await?;
        let names = cx.names().read();
        let dir = slashed(dir);
        for krate in &package.crates {
            let file = names.text(krate.path);
            let path = if dir.is_empty() {
                file.to_owned()
            } else {
                format!("{dir}/{file}")
            };
            if roots.iter().any(|known| known.path == path) {
                continue;
            }
            roots.push(Format {
                package: names.text(package.name).to_owned(),
                krate: names.text(krate.name).to_owned(),
                kind: krate.kind,
                path,
                edition: krate.edition.as_str().to_owned(),
                config: None,
                drift: None,
            });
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

/// The diff of `rustfmt --check` for the file `shown`: each change with three lines of context, under the title
/// `Diff in {shown}:{line}:` with its first line in the original. `make_diff` and `print_diff` of rustfmt give it.
fn rustfmt_diff(shown: &str, original: &str, formatted: &str) -> String {
    const CONTEXT: usize = 3;
    let lines = lines(original, formatted);
    if lines.iter().all(|line| matches!(line, Line::Both(_))) {
        return format!("Incorrect newline style in {shown}\n");
    }
    let mut hunks: Vec<(usize, String)> = Vec::new();
    let mut queue: std::collections::VecDeque<&str> = std::collections::VecDeque::with_capacity(CONTEXT);
    let mut since = CONTEXT + 1;
    let mut line_orig = 1;
    for line in lines {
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
        .into_iter()
        .map(|(line, body)| format!("Diff in {shown}:{line}:\n{body}"))
        .collect()
}
