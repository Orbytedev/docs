#![allow(dead_code)]

#[cfg(unix)]
pub mod server;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use tempfile::TempDir;

pub const REMOTE: &str = "https://github.com/example/docs";

pub struct Checkout {
    temp: TempDir,
}

pub struct Run {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Checkout {
    pub fn without_git(files: &[(&str, &str)]) -> Self {
        let checkout = Self { temp: tempfile::tempdir().unwrap() };
        for (path, contents) in files {
            checkout.write(path, contents);
        }
        checkout
    }

    pub fn new(files: &[(&str, &str)]) -> Self {
        let checkout = Self::without_git(files);
        checkout.git(&["init", "--quiet"]);
        checkout.git(&["remote", "add", "origin", REMOTE]);
        checkout.commit();
        checkout
    }

    pub fn path(&self) -> PathBuf {
        self.temp.path().join("checkout")
    }

    pub fn write(&self, path: &str, contents: impl AsRef<[u8]>) {
        let path = self.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    pub fn commit(&self) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", "Docs"]);
    }

    pub fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=A", "-c", "user.email=a@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(self.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    pub fn docs(&self, args: &[&str]) -> Run {
        self.docs_with_path(args, &std::env::var("PATH").unwrap())
    }

    pub fn docs_with_path(&self, args: &[&str], path: &str) -> Run {
        let output = Command::new(env!("CARGO_BIN_EXE_docs"))
            .args(args)
            .env("PATH", path)
            .current_dir(self.path())
            .env("GIT_CEILING_DIRECTORIES", self.temp.path())
            .output()
            .unwrap();
        Run {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }

    pub fn build(&self) -> Run {
        self.docs(&["build", "."])
    }

    pub fn build_package(&self) -> BTreeMap<String, Vec<u8>> {
        let run = self.build();
        assert_eq!((run.code, run.stderr.as_str()), (Some(0), ""));
        files_in(&self.path().join("dist/guide/1.0"))
    }
}

pub fn files_in(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn collect(root: &Path, dir: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(root, &path, found);
            } else {
                let name = path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
                found.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    let mut found = BTreeMap::new();
    collect(root, root, &mut found);
    found
}

pub fn example_files(directory: &str) -> BTreeMap<String, Vec<u8>> {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files = files_in(&examples.join(directory));
    files.retain(|path, _| !path.split('/').any(|name| name.starts_with('.')));
    files
}

pub fn json(package: &BTreeMap<String, Vec<u8>>, name: &str) -> Value {
    serde_json::from_slice(&package[name]).unwrap()
}

pub fn config(rest: &str) -> String {
    format!("schema: 1\nid: guide\nversion: '1.0'\ntitle: Guide\nowner: team-docs\n{rest}")
}

pub fn markdown_config() -> String {
    config("sources: [{ type: markdown, path: docs }]\n")
}
