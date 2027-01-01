#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const TARGET: &str = "x86_64-unknown-linux-musl";

fn run(command: &mut Command) -> Output {
    command.output().unwrap()
}

fn published(docs_script: &str) -> tempfile::TempDir {
    published_with(docs_script, &["THIRD-PARTY-LICENSES.md"])
}

fn published_with(docs_script: &str, notices: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let name = format!("docbinder-cli-{TARGET}");
    let unpacked = dir.path().join(&name);
    fs::create_dir(&unpacked).unwrap();
    for notice in notices {
        fs::write(unpacked.join(notice), "notices").unwrap();
    }
    let docs = unpacked.join("docs");
    fs::write(&docs, docs_script).unwrap();
    fs::set_permissions(&docs, fs::Permissions::from_mode(0o755)).unwrap();
    let archive = format!("{name}.tar.xz");
    let packed = run(Command::new("tar").args(["-cJf", &archive, &name]).current_dir(dir.path()));
    assert!(packed.status.success());
    let checksum = run(Command::new("sha256sum").args(["-b", &archive]).current_dir(dir.path()));
    fs::write(dir.path().join(format!("{archive}.sha256")), checksum.stdout).unwrap();
    fs::remove_dir_all(unpacked).unwrap();
    dir
}

fn verify(download: &Path, version: &str) -> Output {
    let tool = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    run(Command::new("bash")
        .arg(tool.join("verify-release.sh"))
        .arg(download)
        .args([TARGET, version])
        .arg(tool.join("fixtures/smoke")))
}

const WORKING: &str =
    "#!/bin/sh\nif [ \"$1\" = --version ]; then echo docs 1.2.3; else echo \"$@\"; fi\n";

#[test]
fn accepts_a_binary_with_the_released_version_and_checks_the_docleaf_with_it() {
    let output = verify(published(WORKING).path(), "1.2.3");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(String::from_utf8_lossy(&output.stdout).contains("check --root"));
}

#[test]
fn refuses_another_version() {
    assert!(!verify(published(WORKING).path(), "1.2.4").status.success());
}

#[test]
fn refuses_a_download_that_does_not_match_its_checksum() {
    let download = published(WORKING);
    let archive = download.path().join(format!("docbinder-cli-{TARGET}.tar.xz"));
    let mut bytes = fs::read(&archive).unwrap();
    bytes.push(0);
    fs::write(&archive, bytes).unwrap();
    assert!(!verify(download.path(), "1.2.3").status.success());
}

#[test]
fn refuses_a_docleaf_that_the_released_binary_rejects() {
    let failing = "#!/bin/sh\nif [ \"$1\" = --version ]; then echo docs 1.2.3; else exit 1; fi\n";
    assert!(!verify(published(failing).path(), "1.2.3").status.success());
}

#[test]
fn refuses_an_archive_without_the_notices_of_third_party_licenses() {
    let download = published_with(WORKING, &[]);
    assert!(!verify(download.path(), "1.2.3").status.success());
}
