use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CHANGELOG: &str = "# Changelog\n\n## [Unreleased]\n\n- A thing.\n";

fn release(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_docbinder-release"))
        .arg("--root")
        .arg(root)
        .args(args)
        .output()
        .unwrap()
}

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "Cargo.toml",
        "[workspace]\nresolver = \"3\"\nmembers = [\"tool\"]\n\n[workspace.package]\nversion = \"0.0.0\"\n",
    );
    write(
        "tool/Cargo.toml",
        "[package]\nname = \"tool\"\nversion.workspace = true\nedition = \"2024\"\n",
    );
    write("tool/src/lib.rs", "");
    write("CHANGELOG.md", CHANGELOG);
    let locked = Command::new(env!("CARGO"))
        .args(["generate-lockfile", "--offline"])
        .current_dir(dir.path())
        .status()
        .unwrap();
    assert!(locked.success());
    dir
}

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn prepare_updates_the_manifest_the_lock_file_and_the_changelog() {
    let dir = workspace();
    let output = release(dir.path(), &["prepare", "0.1.0"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(read(dir.path(), "Cargo.toml").contains("version = \"0.1.0\""));
    assert!(read(dir.path(), "Cargo.lock").contains("name = \"tool\"\nversion = \"0.1.0\""));
    assert!(read(dir.path(), "CHANGELOG.md").contains("## [0.1.0] - 20"));
    assert!(release(dir.path(), &["check", "--tag", "v0.1.0"]).status.success());
}

#[test]
fn a_refused_release_changes_nothing() {
    let dir = workspace();
    let manifest = read(dir.path(), "Cargo.toml");
    let output = release(dir.path(), &["prepare", "0.0.0"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(read(dir.path(), "Cargo.toml"), manifest);
    assert_eq!(read(dir.path(), "CHANGELOG.md"), CHANGELOG);
}

#[test]
fn a_release_whose_lock_file_cannot_be_updated_changes_nothing() {
    let dir = workspace();
    let before =
        ["Cargo.toml", "Cargo.lock", "CHANGELOG.md"].map(|path| (path, read(dir.path(), path)));
    let output = Command::new(env!("CARGO_BIN_EXE_docbinder-release"))
        .arg("--root")
        .arg(dir.path())
        .args(["prepare", "0.1.0"])
        .env("CARGO", dir.path().join("no-such-cargo"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    for (path, text) in before {
        assert_eq!(read(dir.path(), path), text, "{path}");
    }
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_restored_does_not_stop_the_others() {
    use std::os::unix::fs::PermissionsExt;

    let dir = workspace();
    let lock = read(dir.path(), "Cargo.lock");
    let cargo = dir.path().join("broken-cargo");
    fs::write(
        &cargo,
        "#!/bin/sh\nrm Cargo.toml && mkdir Cargo.toml\necho torn >Cargo.lock\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_docbinder-release"))
        .arg("--root")
        .arg(dir.path())
        .args(["prepare", "0.1.0"])
        .env("CARGO", cargo)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(read(dir.path(), "CHANGELOG.md"), CHANGELOG);
    assert_eq!(read(dir.path(), "Cargo.lock"), lock);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("`cargo update --workspace` failed"), "{error}");
    assert!(error.contains("cannot write") && error.contains("Cargo.toml"), "{error}");
}

#[test]
fn check_fails_on_a_tag_that_does_not_match() {
    let dir = workspace();
    let output = release(dir.path(), &["check", "--tag", "v0.1.0"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("does not match"));
}

#[test]
fn the_repository_has_a_consistent_version_and_changelog() {
    let output = release(&repository(), &["check"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn every_crate_has_the_same_version() {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--no-deps", "--offline", "--format-version", "1"])
        .current_dir(repository())
        .output()
        .unwrap();
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    for package in metadata["packages"].as_array().unwrap() {
        assert_eq!(package["version"], env!("CARGO_PKG_VERSION"), "{}", package["name"]);
    }
}

#[test]
fn tag_prints_only_the_name_of_a_new_tag() {
    let dir = workspace();
    let previous = dir.path().join("previous.toml");
    fs::write(&previous, read(dir.path(), "Cargo.toml")).unwrap();
    let tag = || release(dir.path(), &["tag", "--previous", previous.to_str().unwrap()]);
    let unchanged = tag();
    assert!(unchanged.status.success());
    assert_eq!(String::from_utf8_lossy(&unchanged.stdout), "");
    assert!(release(dir.path(), &["prepare", "0.1.0"]).status.success());
    let raised = tag();
    assert!(raised.status.success());
    assert_eq!(String::from_utf8_lossy(&raised.stdout), "v0.1.0\n");
}
