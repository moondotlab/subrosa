//! Personal tools use the normal resolver in a user workspace. The installed directory owns executable copies.
//! One directory exchange publishes every changed name, its receipt and one previous version.

use super::query::{self, Request};
use crate::{
    diagnostic::Diagnostic,
    digest::B3,
    engine::{Engine, Failure},
    format::{
        lock,
        semver::{Version, VersionReq},
        toml,
    },
    project::{self, config},
    sys::{fs as files, rt},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    io::{self, Read as _},
    path::{Path, PathBuf},
};

/// One verified build, or a copy from a previous installation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Tool {
    pub(crate) package: String,
    pub(crate) request: String,
    pub(crate) version: String,
    pub(crate) bin: String,
    pub(crate) digest: B3,
    pub(crate) path: PathBuf,
}

impl Tool {
    fn receipt(&self) -> String {
        let mut text = String::new();
        for (key, value) in [
            ("package", &self.package),
            ("request", &self.request),
            ("version", &self.version),
            ("bin", &self.bin),
            ("digest", &self.digest.to_string()),
        ] {
            writeln!(text, "{key} = {}", toml::quote(value)).unwrap_or_default();
        }
        text
    }

    fn read(path: &Path) -> io::Result<Self> {
        let (file, _) = files::open_regular(path)?.ok_or_else(|| invalid(path))?;
        let mut bytes = Vec::new();
        file.take(16385).read_to_end(&mut bytes)?;
        let doc = toml::parse(&bytes).map_err(|_| invalid(path))?;
        let field = |key| {
            doc.string(doc.root(), key)
                .ok()
                .flatten()
                .map(str::to_owned)
                .ok_or_else(|| invalid(path))
        };
        let tool = Self {
            package: field("package")?,
            request: field("request")?,
            version: field("version")?,
            bin: field("bin")?,
            digest: field("digest")?.parse().map_err(|_| invalid(path))?,
            path: PathBuf::new(),
        };
        if !project::is_name(&tool.package)
            || !project::is_crate_name(&tool.bin, false)
            || VersionReq::parse(&tool.request).is_err()
            || Version::parse(&tool.version).is_err()
            || tool.receipt().as_bytes() != bytes
            || bytes.len() > 16384
        {
            return Err(invalid(path));
        }
        Ok(tool)
    }

    fn file(&self, previous: bool) -> String {
        if previous {
            format!(".{}.previous", self.package)
        } else {
            format!("{}{}", self.bin, std::env::consts::EXE_SUFFIX)
        }
    }

    fn metadata(&self, previous: bool) -> String {
        if previous {
            format!(".{}.previous.toml", self.package)
        } else {
            format!(".{}.toml", self.package)
        }
    }

    fn verify(&self) -> io::Result<()> {
        let (mut file, _) = files::open_regular(&self.path)?.ok_or_else(|| invalid(&self.path))?;
        if B3::read(&mut file)? != self.digest {
            return Err(invalid(&self.path));
        }
        Ok(())
    }
}

fn invalid(path: &Path) -> io::Error {
    io::Error::other(format!("unowned or modified file `{}`", path.display()))
}

fn failed(error: io::Error) -> Failure {
    let diagnostic = Diagnostic::error("SR5013", format!("cannot publish tools: {error}"));
    #[cfg(windows)]
    if matches!(
        error.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ResourceBusy
    ) || error.raw_os_error().and_then(|code| u32::try_from(code).ok())
        == Some(windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION)
    {
        return vec![diagnostic.help("close running tools and check write access to the installation directory")];
    }
    vec![diagnostic]
}

/// The original requirement remains the update constraint, including an explicit exact pin.
pub(crate) fn selector(text: &str) -> Result<(&str, &str), Failure> {
    let (package, version) = text.split_once('@').unwrap_or((text, "*"));
    if !project::is_name(package) || version.len() > 4096 || VersionReq::parse(version).is_err() {
        return Err(vec![Diagnostic::error(
            "SR0004",
            format!("invalid tool requirement `{text}`"),
        )]);
    }
    Ok((package, version))
}

/// Read the checkout lock once for a preview of all tools. Never resolve to repair a locked request.
pub(crate) async fn read_lock(
    runtime: &rt::Context,
    engine: &mut Engine,
    root: &project::Root,
    locked: bool,
) -> Result<Option<lock::Lock>, Failure> {
    let Some(bytes) = engine.read(runtime, &root.native().join(crate::LOCK)).await? else {
        if locked {
            return Err(vec![
                Diagnostic::error("SR6008", "the checkout needs a lock").help("run `sr lock` first"),
            ]);
        }
        return Ok(None);
    };
    match lock::read(&bytes) {
        Ok(lock::Read::One(held)) => Ok(Some(held)),
        _ => Err(vec![Diagnostic::error(
            "SR6007",
            "the tool needs a complete project lock",
        )]),
    }
}

/// Read a tool choice without resolving, fetching or executing anything. A locked request cannot
/// turn an earlier disposable solution into a declaration.
pub(crate) async fn choice(
    runtime: &rt::Context,
    engine: &mut Engine,
    root: &project::Root,
    selector: &str,
    requested: Option<&str>,
    (locked, held): (bool, Option<&lock::Lock>),
) -> Result<(Option<String>, Option<String>), Failure> {
    let (name, _) = self::selector(selector)?;
    let exact = selector.split_once('@').map(|(_, version)| version);
    if exact.is_some_and(|version| Version::parse(version).is_err()) {
        return Err(vec![Diagnostic::error(
            "SR0004",
            format!("invalid exact version in `{selector}`"),
        )]);
    }
    let tools = engine.get::<project::ProjectTools>(runtime, root).await?;
    let declared = {
        let names = engine.names().read();
        tools.iter().find(|(spec, ..)| names.text(spec.name) == name)
    };
    let Some((spec, from, bin)) = declared else {
        if locked {
            return Err(vec![
                Diagnostic::error("SR6008", format!("tool `{name}` is not declared in [tools]"))
                    .help(format!("run `sr add --tool {name}` first")),
            ]);
        }
        return Ok((requested.map(str::to_owned), exact.map(str::to_owned)));
    };
    let binary = bin.map(|id| engine.names().read().text(id).to_owned());
    if locked && requested.is_some() && bin.is_some() && requested != binary.as_deref() {
        return Err(vec![Diagnostic::error(
            "SR6008",
            format!("the declared binary of `{name}` differs from `--bin`"),
        )]);
    }
    let binary = requested.map(str::to_owned).or(binary);
    let Some(held) = held else { return Ok((binary, None)) };
    let outline = engine.get::<project::Load>(runtime, root).await?;
    let declaration = crate::resolve::ToolDeclaration::new(spec, *from, *bin, &engine.names().read());
    let selected = held
        .tools
        .iter()
        .find(|tool| tool.name == name)
        .and_then(|tool| declaration.selected(tool, &held.packages, &outline))
        .map(ToString::to_string);
    if locked && selected.is_none() || exact.zip(selected.as_deref()).is_some_and(|(want, got)| want != got) {
        return Err(vec![
            Diagnostic::error("SR6008", format!("the lock does not select `{selector}`"))
                .help("check the root tool declaration and run `sr lock`"),
        ]);
    }
    Ok((binary, selected))
}

/// A preview reports the eligibility policy. Only the build can check the complete action identity.
pub(crate) async fn acquisition(runtime: &rt::Context, request: &Request<'_>) -> Result<String, Failure> {
    let machine = query::machine_of(runtime, request).await?;
    if machine.net.offline {
        return Ok("local only".to_owned());
    }
    if cfg!(all(target_os = "macos", target_arch = "aarch64"))
        && let Some(remote) = config::value(&machine.settings, "remote")
    {
        let (_, key) = crate::store::team::Team::trust(remote)
            .map_err(|error| vec![Diagnostic::error("SR1016", error.to_string())])?;
        return Ok(format!(
            "verify {} if eligible, otherwise build from source",
            key.name()
        ));
    }
    Ok("build from source".to_owned())
}

pub(crate) fn home(request: &Request<'_>) -> Result<PathBuf, Failure> {
    config::file(&request.env.vars)
        .filter(|path| path.is_absolute())
        .map(|path| path.with_file_name("tools"))
        .ok_or_else(|| {
            vec![Diagnostic::error(
                "SR5001",
                "no absolute user configuration directory for tools",
            )]
        })
}

/// An explicit workspace stops discovery at its own root, even when the home lies inside a checkout.
pub(crate) async fn workspace(
    runtime: &rt::Context,
    request: &Request<'_>,
    (package, version, bin): (&str, &str, Option<&str>),
    disposable: bool,
) -> Result<PathBuf, Failure> {
    let base = if disposable {
        query::machine_of(runtime, request)
            .await?
            .store
            .ok_or_else(|| vec![Diagnostic::error("SR5001", "no store for disposable tools")])?
            .join("disposable")
    } else {
        home(request)?.join("solutions")
    };
    let choice = bin
        .map(|name| format!(", bin = {}", toml::quote(name)))
        .unwrap_or_default();
    let manifest = format!(
        "[workspace]\nmembers = []\n[package]\nname = \"personal-tools\"\n[tools]\n{package} = {{ version = {}{choice} }}\n",
        toml::quote(version)
    );
    let root = base.join(B3::of(manifest.as_bytes()).hex().digits(64));
    runtime
        .blocking(0, move || {
            fs::create_dir_all(&root)?;
            let path = root.join(crate::MANIFEST);
            if !path.try_exists()? {
                let edit = files::Edit {
                    path: path.clone(),
                    base: None,
                    bytes: Some(manifest.as_bytes().to_vec()),
                };
                if let Err((_, error)) = files::apply(&[edit], None)
                    && !path.try_exists()?
                {
                    return Err(error);
                }
            }
            let (mut file, info) = files::open_regular(&path)?.ok_or_else(|| invalid(&path))?;
            if info.len() != manifest.len() as u64 || B3::read(&mut file)? != B3::of(manifest.as_bytes()) {
                return Err(invalid(&path));
            }
            Ok(root)
        })
        .await
        .map_err(failed)
}

type Installed = BTreeMap<(String, bool), Tool>;

/// Enumerate only owned regular files. Never drop an unrelated entry in a directory exchange.
fn installed(dir: &Path) -> io::Result<Installed> {
    let mut tools = Installed::new();
    let mut files = BTreeSet::new();
    match fs::symlink_metadata(dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(tools),
        Ok(info) if info.is_dir() => {}
        Ok(_) => return Err(invalid(dir)),
        Err(error) => return Err(error),
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if files.len() >= 16384 || !entry.file_type()?.is_file() {
            return Err(invalid(&entry.path()));
        }
        let name = entry.file_name().into_string().map_err(|_| invalid(&entry.path()))?;
        if name.starts_with('.') && name.ends_with(".toml") {
            let previous = name.ends_with(".previous.toml");
            let mut tool = Tool::read(&entry.path())?;
            if name != tool.metadata(previous) {
                return Err(invalid(&entry.path()));
            }
            tool.path = dir.join(tool.file(previous));
            tools.insert((tool.package.clone(), previous), tool);
        }
        files.insert(name);
    }
    for ((_, previous), tool) in &tools {
        if !files.remove(&tool.metadata(*previous)) || !files.remove(&tool.file(*previous)) {
            return Err(invalid(&tool.path));
        }
    }
    if let Some(file) = files.first() {
        return Err(invalid(&dir.join(file)));
    }
    Ok(tools)
}

pub(crate) struct Selection {
    dir: PathBuf,
    before: Installed,
    next: Installed,
}

impl Selection {
    pub(crate) async fn open(runtime: &rt::Context, dir: PathBuf, preview: bool) -> Result<Self, Failure> {
        runtime
            .blocking(0, move || {
                let owner = dir.parent().ok_or_else(|| invalid(&dir))?.join("tool-owners");
                let staging = owner.join("staging");
                let guard = if !preview && (dir.try_exists()? || staging.try_exists()?) {
                    let lock = files::workspace_lock(&owner, files::wait_workspace)?;
                    files::recover_directory(&dir, &staging)?;
                    Some(lock)
                } else {
                    None
                };
                let before = installed(&dir)?;
                for tool in before.values() {
                    tool.verify()?;
                }
                drop(guard);
                Ok(Self {
                    dir,
                    next: before.clone(),
                    before,
                })
            })
            .await
            .map_err(failed)
    }

    pub(crate) fn current(&self) -> impl Iterator<Item = &Tool> {
        self.next
            .iter()
            .filter_map(|((_, previous), tool)| (!previous).then_some(tool))
    }

    pub(crate) fn get(&self, name: &str) -> Option<&Tool> {
        self.next.get(&(name.to_owned(), false))
    }

    pub(crate) fn destination(&self, tool: &Tool) -> PathBuf {
        self.dir.join(tool.file(false))
    }

    pub(crate) fn change(&mut self, tool: Tool, legacy: bool) -> Result<(), Failure> {
        let key = (tool.package.clone(), false);
        if let Some(old) = self.next.get(&key)
            && old.receipt() == tool.receipt()
        {
            return Ok(());
        }
        if self
            .current()
            .any(|other| other.bin.eq_ignore_ascii_case(&tool.bin) && (legacy || other.package != tool.package))
        {
            return Err(vec![
                Diagnostic::error("SR5013", format!("another installation owns `{}`", tool.bin))
                    .help("use `sr tool run` to run the workspace version by identity"),
            ]);
        }
        if let Some(old) = self.next.insert(key, tool) {
            self.next.insert((old.package.clone(), true), old);
        }
        Ok(())
    }

    pub(crate) fn remove(&mut self, name: &str, rollback: bool) -> Result<Tool, Failure> {
        let missing = || {
            vec![Diagnostic::error(
                "SR4006",
                format!("no {}installation of `{name}`", if rollback { "previous " } else { "" }),
            )]
        };
        let previous = self.next.remove(&(name.to_owned(), true));
        if rollback {
            let tool = previous.ok_or_else(missing)?;
            self.change(tool.clone(), false)?;
            Ok(tool)
        } else {
            self.next.remove(&(name.to_owned(), false)).ok_or_else(missing)
        }
    }

    pub(crate) async fn commit(self, runtime: &rt::Context) -> Result<(), Failure> {
        runtime
            .blocking(usize::MAX, move || self.publish())
            .await
            .map_err(failed)
    }

    fn publish(self) -> io::Result<()> {
        let root = self.dir.parent().ok_or_else(|| invalid(&self.dir))?;
        let _guard = files::workspace_lock(&root.join("tool-owners"), files::wait_workspace)?;
        files::recover_directory(&self.dir, &root.join("tool-owners/staging"))?;
        let current = installed(&self.dir)?;
        for tool in current.values() {
            tool.verify()?;
        }
        if current != self.before {
            if current.len() == self.next.len()
                && current
                    .iter()
                    .all(|(key, tool)| self.next.get(key).is_some_and(|next| next.receipt() == tool.receipt()))
            {
                return Ok(());
            }
            return Err(io::Error::other("the installed tools changed during the build"));
        }
        if self.before == self.next {
            return Ok(());
        }
        files::publish_directory(&self.dir, &root.join("tool-owners/staging"), |stage| {
            fs::create_dir(stage)?;
            for ((_, previous), tool) in &self.next {
                let path = stage.join(tool.file(*previous));
                if tool.path.parent() == Some(self.dir.as_path()) {
                    fs::hard_link(&tool.path, &path)?;
                } else {
                    files::materialize(&tool.path, &path, None)?;
                }
                if files::digest(&path)? != tool.digest {
                    return Err(invalid(&path));
                }
                fs::write(stage.join(tool.metadata(*previous)), tool.receipt())?;
            }
            if installed(stage)?.len() != self.next.len() || installed(&self.dir)? != current {
                return Err(invalid(&self.dir));
            }
            Ok(())
        })
    }
}

pub(crate) async fn legacy_bin(runtime: &rt::Context, request: &Request<'_>) -> Result<PathBuf, Failure> {
    query::machine_of(runtime, request)
        .await?
        .store
        .map(|path| path.join("bin"))
        .ok_or_else(|| vec![Diagnostic::error("SR5001", "no store for project tools")])
}
