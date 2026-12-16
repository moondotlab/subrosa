//! Both clients render the same checked report. Protocol positions never enter the analysis key.

use super::{Method, message::Fault, text::Lines};
use crate::{
    format::json::Writer,
    ops::editor::{
        syntax::{Report, ResultKind},
        workspace::Source,
    },
    project,
};
use rsc_syntax::{Element, Kind, Literal, NodeKind, SyntaxNode};
use std::ops::Range;

pub(super) fn fits(out: &Writer) -> Result<(), Fault> {
    if out.text().len() > super::MESSAGE_BYTES {
        return Err(Fault::failed("SR8301: response exceeds 4 MiB"));
    }
    Ok(())
}

pub(super) fn identity(out: &mut Writer, source: &Source, report: &Report<'_>) {
    out.key("path");
    out.display(report.path.display());
    out.key("version");
    out.i64(i64::from(report.version));
    out.key("digest");
    out.display(report.digest);
    out.key("project");
    out.display(source.project);
    out.key("revision");
    out.display(report.revision);
    out.key("coverage");
    out.string(match report.result {
        ResultKind::Lint(_) => "syntax-and-structural-lints",
        ResultKind::Format(_) => "format",
        _ => "syntax",
    });
    if let ResultKind::Incomplete(errors) = &report.result {
        out.key("reason");
        out.string(&super::failed(errors).1);
    }
}

struct Diagnostics<'a, 'b> {
    lines: &'a Lines<'a>,
    source: &'a Source,
    report: &'a Report<'b>,
}

impl Diagnostics<'_, '_> {
    fn emit(
        &self,
        out: &mut Writer,
        range: Range<usize>,
        code: &str,
        message: &str,
        severity: u64,
    ) -> Result<(), Fault> {
        out.object_start();
        out.key("range");
        self.lines.range(out, range.clone());
        out.key("source");
        out.string("sr");
        out.key("severity");
        out.u64(severity);
        out.key("code");
        out.string(code);
        out.key("message");
        out.string(message);
        out.key("data");
        out.object_start();
        identity(out, self.source, self.report);
        out.key("start");
        out.u64(range.start as u64);
        out.key("end");
        out.u64(range.end as u64);
        out.object_end();
        out.object_end();
        fits(out)
    }

    fn write(&self, out: &mut Writer, id: &str) -> Result<(), Fault> {
        out.object_start();
        if !id.is_empty() {
            out.key("resultId");
            out.string(id);
        }
        out.key("kind");
        if matches!(self.report.result, ResultKind::Unchanged) {
            out.string("unchanged");
        } else {
            out.string("full");
            out.key("items");
            out.array_start();
            let diagnostics = self.report.tree.diagnostics();
            for diagnostic in diagnostics {
                let reason = project::syntax_reason(diagnostic.reason);
                self.emit(
                    out,
                    diagnostic.range.clone(),
                    "syntax",
                    &reason,
                    if diagnostic.rejects_parse() { 1 } else { 2 },
                )?;
            }
            match &self.report.result {
                ResultKind::Lint(findings) => {
                    for (index, range, _) in &findings.hits {
                        let (rule, level, message) = &findings.rules[*index];
                        self.emit(out, range.clone(), rule, message, if level == "warn" { 2 } else { 1 })?;
                    }
                }
                ResultKind::Incomplete(errors)
                    if diagnostics.is_empty() || errors.first().is_none_or(|error| error.code != "SR8102") =>
                {
                    return Err(super::failed(errors));
                }
                _ => {}
            }
            out.array_end();
        }
        out.object_end();
        Ok(())
    }
}

pub(super) fn result(
    method: &Method,
    lines: &Lines<'_>,
    source: &Source,
    report: &Report<'_>,
    id: &str,
) -> Result<String, Fault> {
    let mut out = Writer::new();
    let root = report.tree.root();
    match method {
        Method::Diagnostics => Diagnostics { lines, source, report }.write(&mut out, id)?,
        Method::Format => {
            let changes = match &report.result {
                ResultKind::Format(changes) => changes,
                ResultKind::Incomplete(errors) => return Err(super::failed(errors)),
                _ => return Err(Fault::STALE),
            };
            out.array_start();
            for (range, text) in changes.edits() {
                let value = std::str::from_utf8(text).map_err(|_| Fault::failed("SR8201: invalid format output"))?;
                out.object_start();
                out.key("range");
                lines.range(&mut out, range);
                out.key("newText");
                out.string(value);
                out.object_end();
                fits(&out)?;
            }
            out.array_end();
        }
        Method::Folds => {
            out.array_start();
            let mut previous = None;
            for node in root
                .descendants()
                .filter(|n| matches!(n.kind(), NodeKind::Block | NodeKind::Item | NodeKind::TokenTree))
            {
                let range = node.range();
                let (start, _) = lines.position(range.start);
                let (end, _) = lines.position(range.end.saturating_sub(1));
                if end <= start || previous == Some(start) {
                    continue;
                }
                previous = Some(start);
                out.object_start();
                out.key("startLine");
                out.u64(start as u64);
                out.key("endLine");
                out.u64(end as u64);
                out.object_end();
                fits(&out)?;
            }
            out.array_end();
        }
        Method::Selection(positions) => {
            out.array_start();
            for &(line, col) in positions {
                let at = lines.offset(line, col).ok_or(Fault::PARAMS)?;
                let mut chain = Vec::new();
                chain.push(0..report.tree.source().len());
                for node in root.descendants() {
                    let range = node.range();
                    if range.contains(&at) && chain.last() != Some(&range) && chain.len() < 96 {
                        chain.push(range);
                    }
                }
                let mut depth = 0;
                for range in chain.into_iter().rev() {
                    if depth > 0 {
                        out.key("parent");
                    }
                    out.object_start();
                    out.key("range");
                    lines.range(&mut out, range);
                    depth += 1;
                }
                for _ in 0..depth {
                    out.object_end();
                }
            }
            out.array_end();
        }
        Method::Tokens => tokens(&mut out, root, lines)?,
        Method::Symbols => {
            out.array_start();
            for item in root.descendants().filter(|node| node.kind() == NodeKind::Item) {
                let Some((kind, name)) = symbol(item) else { continue };
                let text = std::str::from_utf8(&item.source()[name.clone()]).map_err(|_| Fault::PARAMS)?;
                out.object_start();
                out.key("name");
                out.string(text);
                out.key("kind");
                out.u64(kind);
                out.key("range");
                lines.range(&mut out, item.range());
                out.key("selectionRange");
                lines.range(&mut out, name);
                out.object_end();
                fits(&out)?;
            }
            out.array_end();
        }
    }
    fits(&out)?;
    Ok(out.finish())
}

/// Only report an item when rsc places its declaration keyword and its name directly on the item.
fn symbol(item: SyntaxNode<'_>) -> Option<(u64, Range<usize>)> {
    let mut kind = None;
    for child in item.children() {
        let Element::Token(token, range) = child else { continue };
        match token {
            Kind::Whitespace | Kind::LineComment(_) | Kind::BlockComment(_) => continue,
            Kind::Ident | Kind::RawIdent if kind.is_some() => return Some((kind?, range)),
            Kind::Keyword | Kind::Ident => {
                kind = match &item.source()[range] {
                    b"fn" => Some(12),
                    b"struct" | b"union" => Some(23),
                    b"enum" => Some(10),
                    b"mod" => Some(2),
                    b"trait" => Some(11),
                    b"const" => Some(14),
                    b"static" => Some(13),
                    b"mut" => kind,
                    b"use" | b"impl" => return None,
                    _ => None,
                };
            }
            _ => {}
        }
    }
    None
}

/// The legend uses keyword, comment, string, number and lifetime in this order.
/// Split multiline tokens at physical lines. The client needs no multiline token support.
fn tokens(out: &mut Writer, root: SyntaxNode<'_>, lines: &Lines<'_>) -> Result<(), Fault> {
    out.object_start();
    out.key("data");
    out.array_start();
    let mut previous = (0, 0);
    for (token, range) in root.tokens() {
        let kind = match token {
            Kind::Keyword | Kind::ForcedKeyword => 0,
            Kind::LineComment(_) | Kind::BlockComment(_) | Kind::Shebang => 1,
            Kind::Literal(Literal::Integer(_) | Literal::Float) => 3,
            Kind::Literal(_) => 2,
            Kind::Lifetime | Kind::RawLifetime => 4,
            _ => continue,
        };
        let (first, start) = lines.position(range.start);
        let (last, end) = lines.position(range.end);
        for line in first..=last {
            let column = if line == first { start } else { 0 };
            let stop = if line == last { end } else { lines.width(line) };
            if stop <= column {
                continue;
            }
            let delta = if line == previous.0 {
                column - previous.1
            } else {
                column
            };
            for value in [line - previous.0, delta, stop - column, kind, 0] {
                out.u64(value as u64);
            }
            previous = (line, column);
            fits(out)?;
        }
    }
    out.array_end();
    out.object_end();
    Ok(())
}
