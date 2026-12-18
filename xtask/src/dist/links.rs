//! Collect each image before rustc removes its link inputs. Only the archive rehearsal selects this linker.

use std::{
    env,
    ffi::OsString,
    fmt::Write as _,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use subrosa::{
    format::{response, toml},
    ops::release,
};

use crate::run::{child, named, probe, read, root, step, write};

/// Select an instrumented linker in a private checkout. Leave the reviewed source and the normal build alone.
pub(super) fn prepare(dir: &Path, revision: &str, target: &str) -> Result<PathBuf, String> {
    let work = dir.join(target);
    fs::create_dir(&work).map_err(named(&work))?;
    let source = work.join("src");
    step(
        "materialize the reviewed source",
        Command::new("git")
            .args(["clone", "--local", "--quiet", "--no-checkout"])
            .arg(root())
            .arg(&source),
    )?;
    step(
        "select the release commit",
        Command::new("git")
            .current_dir(&source)
            .args(["checkout", "--quiet", "--detach", revision]),
    )?;
    let driver = work.join("link-driver");
    fs::create_dir(&driver).map_err(named(&driver))?;
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let install = |name: &str| {
        let path = driver.join(name);
        fs::hard_link(&exe, &path).map_err(named(&path))?;
        Ok::<_, String>(toml::quote(path.to_str().ok_or("expected a Unicode linker path")?))
    };
    let manifest = source.join(subrosa::MANIFEST);
    let mut text = read(&manifest)?;
    let linker = if cfg!(target_os = "macos") {
        write(
            driver.join("driver"),
            probe("xcrun", &["--sdk", "macosx", "--find", "clang"])?,
        )?;
        write(
            driver.join("sdk"),
            probe("xcrun", &["--sdk", "macosx", "--show-sdk-path"])?,
        )?;
        install("clang")?
    } else {
        let host = release::HOST.ok_or("missing release host")?;
        let rustlib = Path::new(&probe("rustc", &["--print", "sysroot"])?).join("lib/rustlib");
        if target.ends_with("-linux-musl") {
            // musl has two free.lo objects. LLD names both by member name alone.
            let path = rustlib.join(target).join("lib/self-contained/libc.a");
            if fs::metadata(&path).map_err(named(&path))?.len() > 256 << 20 {
                return Err("the musl archive exceeds 256 MiB".into());
            }
            let mut bytes = fs::read(&path).map_err(named(&path))?;
            release::distinguish_members(&mut bytes).map_err(named(&path))?;
            write(driver.join("libc.a"), bytes)?;
        }
        let bin = rustlib.join(host).join("bin");
        write(driver.join("bin"), bin.to_str().ok_or("expected a Unicode sysroot")?)?;
        let lld = install(&format!("rust-lld{}", env::consts::EXE_SUFFIX))?;
        text = text.replacen("[env]\n", &format!("[env]\nSR_TRACER_LLD = {lld}\n"), 1);
        if cfg!(windows) { lld } else { install("cc")? }
    };
    writeln!(text, "\n[target.{target}]\nlinker = {linker}").map_err(named(&manifest))?;
    write(manifest, text)?;
    Ok(source)
}

// Read the output path without changing the response file given to the linker.
fn arguments(args: &[OsString]) -> Result<Vec<String>, String> {
    let mut result = Vec::new();
    let mut remaining = 32_u64 << 20;
    for arg in args {
        let arg = arg.to_str().ok_or("expected Unicode linker arguments")?;
        let Some(path) = arg.strip_prefix('@').filter(|p| Path::new(p).is_file()) else {
            result.push(arg.to_owned());
            continue;
        };
        remaining = remaining
            .checked_sub(fs::metadata(path).map_err(named(path))?.len())
            .ok_or("linker response files exceed 32 MiB")?;
        let bytes = fs::read(path).map_err(named(path))?;
        if cfg!(windows) {
            let wide = if let Some(data) = bytes.strip_prefix(&[0xff, 0xfe]) {
                let (pairs, rest) = data.as_chunks::<2>();
                if !rest.is_empty() {
                    return Err("short UTF-16 linker response file".into());
                }
                pairs.iter().copied().map(u16::from_le_bytes).collect::<Vec<_>>()
            } else {
                std::str::from_utf8(&bytes)
                    .map_err(named(path))?
                    .encode_utf16()
                    .collect()
            };
            for word in response::parse_windows(&wide) {
                result.push(String::from_utf16(&word).map_err(named(path))?);
            }
        } else {
            for word in response::parse(&bytes) {
                result.push(String::from_utf8(word).map_err(named(path))?);
            }
        }
    }
    Ok(result)
}

fn option<'a>(word: &'a str, prefix: &str) -> Option<&'a str> {
    let (key, value) = word.split_at_checked(prefix.len())?;
    key.eq_ignore_ascii_case(prefix).then_some(value)
}

fn invoke(dir: &Path, exe: &Path, args: &[OsString]) -> Result<(), String> {
    let target = dir
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .ok_or("missing release target")?;
    let direct = exe.file_stem().is_some_and(|name| name == "rust-lld");
    let mut command = if cfg!(target_os = "macos") {
        // A nested rustc can invoke the driver without SDKROOT. Direct Clang bypasses Apple's SDK launcher.
        let mut clang = Command::new(read(dir.join("driver"))?);
        clang.env("SDKROOT", read(dir.join("sdk"))?);
        clang
    } else {
        let bin = PathBuf::from(read(dir.join("bin"))?);
        if direct {
            Command::new(bin.join(exe.file_name().ok_or("missing linker name")?))
        } else {
            let mut cc = if target.ends_with("-linux-gnu") {
                Command::new(read(dir.join("driver"))?)
            } else {
                let mut musl = Command::new("/usr/bin/cc");
                musl.arg("-L").arg(dir);
                musl
            };
            cc.arg(format!("-B{}", bin.join("gcc-ld").display()))
                .arg("-fuse-ld=lld");
            cc
        }
    };
    command.args(args);
    let words = arguments(args)?;
    let output = words
        .windows(2)
        .find(|pair| pair[0] == "-o")
        .map(|pair| pair[1].as_str())
        .or_else(|| {
            words
                .iter()
                .find_map(|arg| option(arg, "/out:").or_else(|| option(arg, "-out:")))
        })
        .map(Path::new);
    let image = output.and_then(Path::file_name).and_then(|name| name.to_str());
    let (Some(file), Some(name @ ("sr" | "sr.exe" | "tracer" | "tracer-musl"))) = (output, image) else {
        return child("link a build dependency", &mut command);
    };
    let stage = root().join("target/dist/inputs").join(target);
    let note = name.trim_end_matches(".exe");
    let objects = stage.join("objects").join(note);
    fs::create_dir_all(objects.parent().ok_or("missing private input directory")?).map_err(named(&objects))?;
    fs::create_dir(&objects).map_err(named(&objects))?;
    let map = stage.join(format!("{note}.note.map"));
    let flag = if cfg!(windows) {
        "/lldmap:"
    } else if cfg!(target_os = "macos") {
        "-Wl,-map,"
    } else if direct {
        "-Map="
    } else {
        "-Wl,-Map="
    };
    let reproduction = cfg!(windows).then(|| root().join("target/dist").join(target).join(format!("{note}.tar")));
    if let Some(tar) = &reproduction {
        if !words.iter().any(|arg| arg.eq_ignore_ascii_case("/Brepro")) {
            command.arg("/Brepro");
        }
        command.arg(format!("/reproduce:{}", tar.display()));
    }
    child(
        "link the release image",
        command.arg(format!("{flag}{}", map.display())),
    )?;
    let len = fs::metadata(&map).map_err(named(&map))?.len();
    if len > subrosa::format::log::link::MAP_LIMIT as u64 {
        return Err(format!("the {len}-byte link map exceeds the release limit"));
    }
    let bytes = fs::read(&map).map_err(named(&map))?;
    let inputs = release::retain_link(&bytes, target, &objects, reproduction.as_deref())
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    let index = stage.join(format!("{note}.inputs"));
    let mut rows = fs::File::create(&index).map_err(named(&index))?;
    for (id, digest, name) in inputs {
        writeln!(rows, "{}\t{}\t{name}", id.hex().digits(64), digest.hex().digits(64)).map_err(named(&index))?;
    }
    fs::copy(file, stage.join(name)).map_err(named(file))?;
    Ok(())
}

/// Run as the compiler's selected linker.
pub(crate) fn link(dir: &Path, exe: &Path, args: &[OsString]) -> ExitCode {
    match invoke(dir, exe, args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("cannot collect the release link: {message}");
            ExitCode::FAILURE
        }
    }
}

pub(super) fn transfer(seal: bool, target: &str, run: &str, dir: &Path) -> Result<(), String> {
    if !release::TARGETS.contains(&target) || run.parse::<u64>().is_err() {
        return Err("expected a release target and rehearsal run ID".into());
    }
    let sha = env::var("GITHUB_SHA").map_err(|e| e.to_string())?;
    let repository = env::var("GITHUB_REPOSITORY").map_err(|e| e.to_string())?;
    let context = format!("subrosa-link-inputs {repository} {sha} {run} {target}");
    let archive = dir.join(format!("{target}.tar.gz"));
    let encrypted = archive.with_added_extension("enc");
    let (from, to) = if seal {
        (archive, encrypted)
    } else {
        (encrypted, archive)
    };
    let limit = if seal { 512 << 20 } else { (512 << 20) + 28 };
    if fs::metadata(&from).map_err(named(&from))?.len() > limit {
        return Err("expected a link archive up to 512 MiB".into());
    }
    let data = fs::read(&from).map_err(named(&from))?;
    write(to, release::transfer_links(seal, context.as_bytes(), &data)?)
}
