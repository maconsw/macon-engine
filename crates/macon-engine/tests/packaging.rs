//! Font và golden dành cho test không được lọt vào crate phát hành.

use std::process::Command;

mod common;

#[test]
fn test_fonts_and_goldens_are_not_packaged() {
    let _watchdog = common::watchdog!();
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "package",
            "--list",
            "--allow-dirty",
            "--offline",
            "-p",
            "macon-engine",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run cargo package --list");
    assert!(
        output.status.success(),
        "cargo package --list failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let listing = String::from_utf8_lossy(&output.stdout).replace('\\', "/");
    assert!(
        listing.lines().any(|l| l == "src/lib.rs"),
        "listing looks wrong:\n{listing}"
    );
    let leaked: Vec<&str> = listing
        .lines()
        .filter(|l| l.starts_with("tests/"))
        .collect();
    assert!(leaked.is_empty(), "test files are packaged: {leaked:?}");
}
