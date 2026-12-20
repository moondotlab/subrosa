fn main() {
    let host = std::env::var("HOST").unwrap();
    let target = std::env::var("TARGET").unwrap();
    assert!(host.starts_with(std::env::consts::ARCH));
    assert_eq!(target, "aarch64-unknown-linux-gnu");
    println!("cargo:rustc-env=BUILD_HOST={host}");
    println!("cargo:rustc-env=BUILD_TARGET={target}");
}
