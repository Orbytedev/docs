use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex_lite::Regex;

use super::run::Failure;
use crate::files::{self, FileError};

const DEEPEST_INCLUDE: usize = 10;

const PROGRAM_SETTINGS: &[&str] =
    &["CITE_BIB_FILES", "FILE_VERSION_FILTER", "FILTER_PATTERNS", "INPUT_FILTER"];

const SEARCHED_DIRECTORIES: &[&str] = &["EXAMPLE_PATH", "IMAGE_PATH", "INCLUDE_PATH"];

#[derive(Default)]
pub(super) struct Config {
    pub(super) text: Vec<u8>,
    pub(super) files: BTreeSet<String>,
    include_path: Vec<String>,
}

pub(super) fn read(root: &Path, doxyfile: &str) -> Result<Config, Failure> {
    let mut config = Config::default();
    let contents = files::read(root, doxyfile).map_err(|error| Failure::new(error.to_string()))?;
    config.files.insert(doxyfile.to_owned());
    config.add(root, files::parent(doxyfile), &contents, 0)?;
    Ok(config)
}

impl Config {
    fn add(
        &mut self,
        root: &Path,
        directory: &str,
        contents: &[u8],
        depth: usize,
    ) -> Result<(), Failure> {
        static INCLUDE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^\s*@INCLUDE(_PATH)?\s*\+?=(.*)$").expect("pattern is valid")
        });
        for line in contents.split(|byte| *byte == b'\n') {
            let text = String::from_utf8_lossy(line);
            let Some(found) = INCLUDE.captures(&text) else {
                if text.contains("@INCLUDE") && !text.trim_start().starts_with('#') {
                    return Err(Failure::new(format!("cannot read {:?}", text.trim())));
                }
                self.text.extend_from_slice(line);
                self.text.push(b'\n');
                continue;
            };
            let values = words(&found[2]);
            if found.get(1).is_some() {
                self.include_path.extend(values);
                continue;
            }
            let name = values.first().map(String::as_str).unwrap_or_default();
            if depth == DEEPEST_INCLUDE {
                return Err(Failure::new(format!("{name:?} is included too deeply")));
            }
            let (path, contents) = self
                .find(root, directory, name)
                .map_err(|error| Failure::new(format!("cannot include {name:?}: {error}")))?;
            self.files.insert(path);
            self.add(root, directory, &contents, depth + 1)?;
            self.text.push(b'\n');
        }
        Ok(())
    }

    fn find(
        &self,
        root: &Path,
        directory: &str,
        name: &str,
    ) -> Result<(String, Vec<u8>), FileError> {
        if Path::new(name).is_absolute() {
            return Err(FileError::Outside);
        }
        let searched = self.include_path.iter().map(String::as_str).chain(["."]);
        for parent in searched {
            if Path::new(parent).is_absolute() {
                return Err(FileError::Outside);
            }
            let path = files::join(directory, &format!("{parent}/{name}"));
            let path = path.ok_or(FileError::Outside)?;
            match files::read(root, &path) {
                Err(FileError::NotFound) => {}
                found => return found.map(|contents| (path, contents)),
            }
        }
        Err(FileError::NotFound)
    }
}

pub(super) struct Settings(BTreeMap<String, Vec<String>>);

impl Settings {
    pub(super) fn parse(text: &str) -> Self {
        let mut settings = BTreeMap::new();
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let Some((name, value)) = line.split_once('=').filter(|_| !line.starts_with('#'))
            else {
                continue;
            };
            let mut value = value.trim().to_owned();
            while let Some(start) = value.strip_suffix('\\') {
                value = format!("{start} {}", lines.next().unwrap_or_default().trim());
            }
            settings.insert(name.trim().to_owned(), words(&value));
        }
        Self(settings)
    }

    fn values(&self, name: &str) -> &[String] {
        self.0.get(name).map_or(&[], Vec::as_slice)
    }

    fn is(&self, name: &str, value: &str) -> bool {
        self.values(name).first().is_some_and(|found| found == value)
    }

    pub(super) fn ignored(&self) -> impl Iterator<Item = &'static str> {
        PROGRAM_SETTINGS.iter().copied().filter(|name| !self.values(name).is_empty())
    }

    pub(super) fn check_directories(&self, root: &Path, directory: &Path) -> Result<(), Failure> {
        for name in SEARCHED_DIRECTORIES {
            for value in self.values(name) {
                let found = fs::canonicalize(directory.join(value));
                if found.is_ok_and(|found| !found.starts_with(root)) {
                    let message = format!("{name} has {value:?}, which is outside the docleaf");
                    return Err(Failure::new(message));
                }
            }
        }
        Ok(())
    }

    pub(super) fn example_paths(&self, directory: &Path) -> Vec<PathBuf> {
        self.values("EXAMPLE_PATH").iter().map(|path| directory.join(path)).collect()
    }

    pub(super) fn searches_examples_deeply(&self) -> bool {
        self.is("EXAMPLE_RECURSIVE", "YES")
    }

    pub(super) fn include_paths(&self, directory: &Path) -> Vec<PathBuf> {
        self.values("INCLUDE_PATH").iter().map(|path| directory.join(path)).collect()
    }

    pub(super) fn tag_files(&self) -> impl Iterator<Item = &str> {
        let written = self.values("TAGFILES").iter();
        written.map(|value| value.split_once('=').map_or(value.as_str(), |(file, _)| file).trim())
    }

    pub(super) fn expands_macros(&self) -> bool {
        self.is("MACRO_EXPANSION", "YES")
    }

    pub(super) fn follows_includes(&self) -> bool {
        !self.is("ENABLE_PREPROCESSING", "NO") && !self.is("SEARCH_INCLUDES", "NO")
    }
}

fn words(text: &str) -> Vec<String> {
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""((?:[^"\\]|\\.)*)"?|[^\s"]+"#).expect("pattern is valid"));
    WORD.captures_iter(text)
        .map(|word| match word.get(1) {
            Some(quoted) => quoted.as_str().replace("\\\"", "\""),
            None => word[0].to_owned(),
        })
        .collect()
}
