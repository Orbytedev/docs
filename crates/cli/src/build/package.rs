use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use docbinder_model::Sha256;
use serde::Serialize;
use sha2::{Digest, Sha256 as Hasher};

use crate::problem::Problem;

#[derive(Default)]
pub(crate) struct Package {
    files: BTreeMap<String, Vec<u8>>,
}

impl Package {
    pub(super) fn add(&mut self, name: String, contents: Vec<u8>) {
        self.files.insert(name, contents);
    }

    pub(crate) fn add_json(&mut self, name: &str, value: &impl Serialize) {
        let mut contents = serde_json::to_vec_pretty(value).expect("package types become JSON");
        contents.push(b'\n');
        self.add(name.to_owned(), contents);
    }

    pub(crate) fn file(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(Vec::as_slice)
    }

    pub(crate) fn hash_of(&self, name: &str) -> Option<Sha256> {
        self.file(name).map(hash)
    }

    pub(super) fn hashes(&self) -> BTreeMap<String, Sha256> {
        self.files.iter().map(|(name, contents)| (name.clone(), hash(contents))).collect()
    }

    pub(super) fn write(&self, out: &Path, target: &Path) -> Result<(), Problem> {
        let replaces = target.symlink_metadata().is_ok();
        if replaces && !is_package(target) {
            return Err(Problem::error(format!(
                "{} exists but is not a package",
                target.display()
            ))
            .help("remove it, or choose another directory with --out"));
        }

        let cannot =
            |name: &str, error: io::Error| Problem::error(format!("cannot write {name}: {error}"));
        let cannot_write_target = |error| cannot(&target.display().to_string(), error);

        fs::create_dir_all(out).map_err(|error| cannot(&out.display().to_string(), error))?;
        let temporary = tempfile::Builder::new()
            .prefix(".docs-build-")
            .tempdir_in(out)
            .map_err(|error| cannot(&out.display().to_string(), error))?;
        let new = temporary.path().join("new");
        for (name, contents) in &self.files {
            write_file(&new.join(name), contents).map_err(|error| cannot(name, error))?;
        }

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(cannot_write_target)?;
        }
        let old = temporary.path().join("old");
        if replaces {
            fs::rename(target, &old).map_err(cannot_write_target)?;
        }
        fs::rename(&new, target).map_err(|error| {
            if replaces && fs::rename(&old, target).is_err() {
                let kept = temporary.keep().join("old");
                return cannot_write_target(error)
                    .help(format!("the package that was there is now in {}", kept.display()));
            }
            cannot_write_target(error)
        })
    }
}

pub(super) fn all_in(out: &Path) -> Vec<PathBuf> {
    let entries = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten();
    entries(out)
        .flat_map(|docleaf| entries(&docleaf.path()))
        .map(|version| version.path())
        .filter(|path| is_package(path))
        .collect()
}

fn is_package(path: &Path) -> bool {
    path.join("manifest.json").is_file()
}

fn write_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, contents)
}

fn hash(contents: &[u8]) -> Sha256 {
    let hex = Hasher::digest(contents).iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").expect("a string can be written to");
        hex
    });
    Sha256::new(hex).expect("a SHA-256 is 64 hex digits")
}
