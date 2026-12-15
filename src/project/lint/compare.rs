//! Compare feature-name rules on one workspace graph. Only the driver decides whether the project passes.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::Path,
    sync::Arc,
};

use rsc_lint::{
    Level, Limits,
    clippy::{CratePolicy, Decision, NEGATIVE_FEATURE_NAMES, REDUNDANT_FEATURE_NAMES, workspace_features},
};

use super::{
    CargoMember, DEFINITIONS, Diagnostic, Failure, Resolve, Root,
    catalog::{Catalog, Settings},
    incomplete, level_name, slashed, syntax,
};
use crate::{
    engine::Reads,
    format::{cfg::Condition, toml},
    model::Sym,
    project::{CLIPPY, CrateKind, display},
};

pub(crate) struct Comparison {
    pub(crate) rule: &'static str,
    pub(crate) scope: String,
    pub(crate) source: String,
    pub(crate) primary: (String, Range<usize>),
    pub(crate) project: &'static str,
    pub(crate) setting: Option<(String, String)>,
    pub(crate) directive: Option<Range<usize>>,
    pub(crate) effective: &'static str,
    pub(crate) outcome: &'static str,
    pub(crate) findings: Arc<[Finding]>,
}

pub(crate) struct Finding {
    pub(crate) feature: String,
    pub(crate) message: String,
    pub(crate) help: String,
    pub(crate) manifest: Option<(String, Range<usize>)>,
}

fn unavailable(message: String) -> Failure {
    vec![Diagnostic::error("SR8102", message)]
}

// Only resolved keys can match. Read TOML again only for the members that own a navigation link.
async fn findings(
    cx: &mut impl Reads,
    root: &Root,
    members: Vec<(String, Vec<Sym>)>,
    rules: &BTreeSet<&str>,
) -> Result<BTreeMap<&'static str, Arc<[Finding]>>, Failure> {
    let mut hits = BTreeMap::<_, Vec<Finding>>::new();
    let mut remaining = Limits::default().findings;
    let selected = |name| {
        if rules.contains(name) {
            Level::Warn
        } else {
            Level::Allow
        }
    };
    {
        let names = cx.names().read();
        let keys = members.iter().flat_map(|(_, keys)| keys).map(|&key| names.text(key));
        // Each invoking crate decides whether to report these matches.
        for issue in workspace_features(
            keys,
            selected(NEGATIVE_FEATURE_NAMES),
            selected(REDUNDANT_FEATURE_NAMES),
        ) {
            remaining = remaining
                .checked_sub(1)
                .ok_or_else(|| unavailable("the workspace exceeds the finding limit".to_owned()))?;
            hits.entry(issue.rule).or_default().push(Finding {
                feature: issue.name.to_owned(),
                message: issue.to_string(),
                help: issue.help(),
                manifest: None,
            });
        }
    }
    // A prefix and a suffix can select the same key, even for different rules.
    let mut pending = BTreeMap::<_, Vec<_>>::new();
    for hit in hits.values_mut().flatten() {
        pending.entry(hit.feature.as_str()).or_default().push(&mut hit.manifest);
    }
    for (path, keys) in members {
        if pending.is_empty() {
            break;
        }
        // Remove the first occurrence even when its location is unknown.
        let mut links = {
            let names = cx.names().read();
            keys.into_iter()
                .filter_map(|key| pending.remove_entry(names.text(key)))
                .collect::<BTreeMap<_, _>>()
        };
        if links.is_empty() {
            continue;
        }
        let bytes = cx
            .read(&root.dir.join(&path))
            .await?
            .ok_or_else(|| unavailable(format!("missing manifest `{path}`")))?;
        let doc = toml::parse(&bytes).map_err(|_| unavailable(format!("cannot locate feature keys in `{path}`")))?;
        for table in ["features", if root.trial.is_some() { "dependencies" } else { "deps" }] {
            if let Ok(Some(entries)) = doc.table(doc.root(), table) {
                for (key, _) in doc.entries(entries) {
                    if let Some(targets) = links.remove(key.name.as_ref()) {
                        for link in targets {
                            *link = Some((path.clone(), key.span.range()));
                        }
                    }
                }
            }
        }
    }
    Ok(hits.into_iter().map(|(name, hits)| (name, hits.into())).collect())
}

async fn member_config(cx: &mut impl Reads, root: &Root, dir: &Path) -> Result<Option<String>, Failure> {
    for at in dir.ancestors().filter(|at| !at.as_os_str().is_empty()) {
        if let Some(config) = CLIPPY.at_root(cx, &root.dir.join(at)).await? {
            let path = config
                .strip_prefix(&root.dir)
                .expect("configuration inside the workspace");
            return Ok(Some(slashed(path)));
        }
    }
    Ok(None)
}

fn decision_name(decision: &Decision) -> &'static str {
    match decision {
        Decision::Level(level) => level_name(*level),
        Decision::Expect(_) => "expect",
    }
}

fn outcome(decision: &Decision, empty: bool) -> &'static str {
    match decision {
        Decision::Expect(_) if empty => "unmatched",
        Decision::Expect(_) => "matched",
        Decision::Level(Level::Allow) => "allowed",
        Decision::Level(_) if empty => "clean",
        Decision::Level(Level::Warn) => "warning",
        Decision::Level(Level::Deny | Level::Forbid) => "denied",
    }
}

// No invocation exists here. Resolve only conditions that hold or fail independently of target facts.
fn constant_condition(predicate: &[u8]) -> Option<bool> {
    let text = str::from_utf8(predicate).ok()?;
    if text.contains(['\\', '\r']) || text.contains("r#") {
        return None;
    }
    let condition @ Condition::Cfg(_) = Condition::parse(&format!("cfg({text})")).ok()? else {
        return None;
    };
    condition.holds("", &|_, _| None)
}

pub(crate) async fn workspace(
    cx: &mut impl Reads,
    root: &Root,
    rules: &BTreeSet<&str>,
) -> Result<(Vec<Comparison>, Vec<Diagnostic>), Failure> {
    let packages = cx.get::<Settings>(root).await?;
    let definitions = cx.read(&root.dir.join(DEFINITIONS)).await?;
    let bytes: &[u8] = definitions.as_deref().map_or(&[], |bytes| bytes);
    let catalog = Catalog::read(bytes, &packages)?;
    let root_config = crate::plan::clippy_config(cx, &root.dir).await?.map(|path| {
        slashed(
            path.strip_prefix(&root.dir)
                .expect("configuration at the workspace root"),
        )
    });
    let entries = rules
        .iter()
        .map(|name| rsc_lint::catalog::clippy(name).expect("pinned comparison rule"))
        .collect::<Vec<_>>();
    let trial = root.trial.is_some();
    let mut members = Vec::new();
    let mut work = Limits::default().work;
    let mut roots = Vec::new();
    for scope in &catalog.scopes {
        let dir = Path::new(if scope.name == "." { "" } else { scope.name });
        let package = if trial {
            cx.get::<CargoMember>(&(root.dir.to_path_buf(), slashed(dir), None))
                .await?
        } else {
            cx.get::<Resolve>(&(root.clone(), dir.to_owned())).await?
        };
        let policies = entries
            .iter()
            .map(|&entry| Ok((entry, scope.policy(entry)?)))
            .collect::<Result<Vec<_>, Failure>>()?;
        let config = member_config(cx, root, dir).await?.or_else(|| root_config.clone());
        let manifest = display(dir, if trial { "Cargo.toml" } else { crate::MANIFEST });
        work = work
            .checked_sub(package.features.len())
            .ok_or_else(|| unavailable("the workspace exceeds the feature limit".to_owned()))?;
        let names = cx.names().read();
        let mut keys: Vec<_> = package.features.iter().map(|f| f.name).collect();
        keys.sort_unstable_by_key(|&key| names.text(key));
        let mut sources = BTreeMap::new();
        for krate in &package.crates {
            if krate.kind.is_library() || krate.kind == CrateKind::Bin {
                let source = dir.join(names.text(krate.path));
                if sources
                    .insert(source, krate.edition)
                    .is_some_and(|previous| previous != krate.edition)
                {
                    return Err(unavailable(format!("ambiguous crate edition in `{manifest}`")));
                }
            }
        }
        if sources.is_empty() {
            return Err(unavailable(format!("no library or binary root in `{manifest}`")));
        }
        members.push((manifest, keys));
        roots.push((scope, policies, config, sources));
    }

    let findings = findings(cx, root, members, rules).await?;
    let mut remaining = Limits::default().findings;
    let mut reports = Vec::new();
    for (scope, policies, config, sources) in roots {
        for (path, edition) in sources {
            let source = slashed(&path);
            let bytes = cx
                .read(&root.dir.join(&path))
                .await?
                .ok_or_else(|| unavailable(format!("missing crate root `{source}`")))?;
            let tree = rsc_syntax::parse(&bytes, syntax(edition));
            let unresolved = || {
                unavailable(format!(
                    "cannot resolve conditional or forbidden crate policy in `{source}`"
                ))
            };
            let directives = CratePolicy::read(&tree, Limits::default().work, constant_condition)
                .map_err(|error| incomplete(&path, error))?
                .ok_or_else(unresolved)?;
            for (entry, policy) in &policies {
                let setting = scope.project(*entry);
                let project = if setting.is_some_and(|s| s.1 == "force-warn") {
                    "force-warn"
                } else {
                    decision_name(&policy.clone().decision().1)
                };
                let level = directives.level(policy).ok_or_else(unresolved)?;
                let decision = level.decision;
                let setting = match level.limit {
                    Some(limit) => Some(scope.limiter(limit).ok_or_else(unresolved)?),
                    None => setting,
                };
                let candidates = findings.get(entry.name);
                let outcome = outcome(&decision, candidates.is_none());
                let hits = if matches!(decision, Decision::Level(Level::Warn | Level::Deny | Level::Forbid)) {
                    candidates.cloned().unwrap_or_default()
                } else {
                    Arc::default()
                };
                remaining = remaining
                    .checked_sub(hits.len())
                    .ok_or_else(|| unavailable("the workspace exceeds the finding limit".to_owned()))?;
                reports.push(Comparison {
                    rule: entry.name,
                    scope: scope.name.to_owned(),
                    setting: setting.map(|s| (s.0.clone(), s.2.clone())),
                    primary: (config.clone().unwrap_or_else(|| source.clone()), 0..0),
                    source: source.clone(),
                    project,
                    directive: level.selector,
                    effective: decision_name(&decision),
                    outcome,
                    findings: hits,
                });
            }
        }
    }
    Ok((reports, catalog.notices))
}
