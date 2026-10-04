//! Reserved helper entry point. No privileged writes are permitted in this release.
fn main() {
    eprintln!("SysCtrl manual fan control is disabled. A supervised helper with verified automatic-mode recovery is required before this feature can be enabled.");
    std::process::exit(1);
}
