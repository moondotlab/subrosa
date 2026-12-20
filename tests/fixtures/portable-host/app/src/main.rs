#[cfg(not(all(target_arch = "aarch64", target_os = "linux", target_env = "gnu")))]
compile_error!("the application needs an ARM64 GNU/Linux target");

fn main() {
    assert!(env!("BUILD_HOST").starts_with(derive::compiler!()));
    println!("{} -> {}", env!("BUILD_HOST"), env!("BUILD_TARGET"));
}
