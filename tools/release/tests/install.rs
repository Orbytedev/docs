#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

fn tool(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)
}

#[test]
fn refuses_a_download_of_dist_with_another_checksum_and_installs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let curl = dir.path().join("curl");
    fs::write(
        &curl,
        "#!/bin/sh\nwhile [ \"$1\" != --output ]; do shift; done\necho tampered >\"$2\"\n",
    )
    .unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", dir.path().display(), std::env::var("PATH").unwrap());
    let output = Command::new("bash")
        .arg(tool("install-dist.sh"))
        .env("PATH", path)
        .env("CARGO_HOME", dir.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("checksum"));
    assert!(!dir.path().join("bin/dist").exists());
}

#[test]
fn installs_the_version_of_dist_that_the_configuration_names() {
    let script = fs::read_to_string(tool("install-dist.sh")).unwrap();
    let config = fs::read_to_string(tool("../../dist-workspace.toml")).unwrap();
    let version = script.lines().find_map(|line| line.strip_prefix("version=")).unwrap();
    assert!(config.contains(&format!("cargo-dist-version = \"{version}\"")));
}
