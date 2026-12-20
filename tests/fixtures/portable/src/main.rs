//! A dependency-free release fixture. File metadata exercises the stat ABI on older Linux systems.

fn main() -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    assert!(std::fs::metadata("/proc/self/exe")?.is_file());
    println!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    Ok(())
}
