use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256 as Hasher};
use suds_model::Sha256;

use crate::problem::Problem;

#[derive(Default)]
pub(super) struct Package {
    files: BTreeMap<String, Vec<u8>>,
}

impl Package {
    pub(super) fn add(&mut self, name: String, contents: Vec<u8>) {
        self.files.insert(name, contents);
    }

    pub(super) fn add_json(&mut self, name: &str, value: &impl Serialize) {
        let mut contents = serde_json::to_vec_pretty(value).expect("package types become JSON");
        contents.push(b'\n');
        self.add(name.to_owned(), contents);
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub(super) fn hashes(&self) -> BTreeMap<String, Sha256> {
        self.files.iter().map(|(name, contents)| (name.clone(), hash(contents))).collect()
    }

    pub(super) fn write(&self, out: &Path, target: &Path) -> Result<(), Problem> {
        let replaces = target.symlink_metadata().is_ok();
        if replaces && !target.join("manifest.json").is_file() {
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

pub(super) fn case_conflicts<'a>(names: impl Iterator<Item = &'a str>) -> Vec<Problem> {
    let mut seen: BTreeMap<String, &str> = BTreeMap::new();
    let mut problems = Vec::new();
    for name in names {
        if let Some(first) = seen.insert(name.to_lowercase(), name) {
            problems.push(
                Problem::error(format!("{first:?} and {name:?} differ only in case"))
                    .help("some systems cannot store both, rename one of them"),
            );
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_differ_only_in_case_are_errors() {
        let names = ["assets/A/i.png", "assets/a/i.png", "pages/P.json", "pages/q.json"];
        let problems: Vec<_> =
            case_conflicts(names.into_iter()).iter().map(ToString::to_string).collect();
        assert_eq!(
            problems,
            [
                "error: \"assets/A/i.png\" and \"assets/a/i.png\" differ only in case\n  help: some systems cannot store both, rename one of them"
            ]
        );
    }
}
