//! Compile one freestanding C object with the target compiler. It needs no system headers.

use std::{env, path::PathBuf, process::Command};

fn main() {
    let target = env::var("TARGET").unwrap();
    let compiler = env::var_os(format!("CC_{target}")).or_else(|| env::var_os("CC")).expect("set a target CC");
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("answer.o");
    let status = Command::new(compiler)
        .args([&format!("--target={target}"), "-ffreestanding", "-c", "answer.c", "-o"])
        .arg(&object)
        .status()
        .unwrap();
    assert!(status.success());
    println!("cargo:rerun-if-changed=answer.c");
    println!("cargo:rustc-link-arg={}", object.display());
}
