mod page;
mod target;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use suds_model::{Id, Nav, NavPage, Page, PageId, SchemaVersion, SourcePos};

use crate::files::{self, FileError};
use crate::{Adapted, Asset, Diagnostic};

pub(crate) fn read(
    root: &Path,
    docleaf: &Id,
    source_path: &str,
    page_prefix: Option<&Id>,
) -> Adapted {
    let mut source = Source {
        root,
        docleaf,
        page_prefix,
        dir: String::new(),
        assets: BTreeMap::new(),
        files: BTreeSet::new(),
        complete: true,
        diagnostics: Vec::new(),
    };
    let mut pages = source.pages(source_path);
    pages.sort_by(|a, b| a.id.as_str().split('/').cmp(b.id.as_str().split('/')));
    source
        .diagnostics
        .sort_by(|a, b| (&a.source.file, a.source.line).cmp(&(&b.source.file, b.source.line)));
    let items = pages
        .iter()
        .map(|page| NavPage {
            page: page.id.clone(),
            title: page.title.clone(),
            children: Vec::new(),
        })
        .collect();
    Adapted {
        pages,
        nav: Nav { schema: SchemaVersion, items },
        assets: source
            .assets
            .into_iter()
            .map(|(path, contents)| Asset { path, contents })
            .collect(),
        files: source.files,
        complete: source.complete,
        diagnostics: source.diagnostics,
    }
}

struct Source<'a> {
    root: &'a Path,
    docleaf: &'a Id,
    page_prefix: Option<&'a Id>,
    dir: String,
    assets: BTreeMap<String, Vec<u8>>,
    files: BTreeSet<String>,
    complete: bool,
    diagnostics: Vec<Diagnostic>,
}

impl Source<'_> {
    fn pages(&mut self, source_path: &str) -> Vec<Page> {
        let Some(dir) = files::join("", source_path).filter(|_| !source_path.starts_with('/'))
        else {
            self.file_error(source_path, "the path leaves the docleaf directory");
            return Vec::new();
        };
        match files::locate_exact_name(self.root, &dir) {
            Ok(found) if found.is_dir() => {}
            Ok(_) => {
                self.file_error(&dir, "the source of type markdown must be a directory");
                return Vec::new();
            }
            Err(FileError::NotFound) => {
                self.file_error(&dir, "cannot read the source directory: not found");
                return Vec::new();
            }
            Err(error) => {
                self.unreadable(&dir, &error);
                return Vec::new();
            }
        }
        self.dir = dir.clone();

        let mut paths = Vec::new();
        self.find_pages(&dir, &mut paths);
        if paths.is_empty() && self.diagnostics.is_empty() {
            let shown = if dir.is_empty() { "." } else { &dir };
            self.file_error(shown, "the source has no .md files");
        }
        paths.iter().filter_map(|path| self.page(path)).collect()
    }

    fn find_pages(&mut self, dir: &str, found: &mut Vec<String>) {
        let entries = match fs::read_dir(self.root.join(dir)).and_then(Iterator::collect) {
            Ok(entries) => entries,
            Err(error) => {
                self.unreadable(dir, &FileError::Io(error));
                return;
            }
        };
        let entries: Vec<fs::DirEntry> = entries;
        for entry in entries {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                self.file_error(dir, format!("the name of {name:?} is not UTF-8"));
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let path = if dir.is_empty() { name.to_owned() } else { format!("{dir}/{name}") };
            if entry.path().is_dir() {
                if entry.path().is_symlink() {
                    self.file_error(&path, "a symbolic link to a directory is not supported");
                } else {
                    self.find_pages(&path, found);
                }
            } else if name.ends_with(".md") {
                found.push(path);
            } else if name.to_ascii_lowercase().ends_with(".md") {
                self.file_error(&path, "the file extension must be lowercase .md");
            }
        }
    }

    fn page(&mut self, path: &str) -> Option<Page> {
        let id = match PageId::new(self.page_name(path)?) {
            Ok(id) => id,
            Err(error) => {
                self.file_error(path, error.to_string());
                return None;
            }
        };
        let bytes = match files::read(self.root, path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.unreadable(path, &error);
                return None;
            }
        };
        self.files.insert(path.to_owned());
        match String::from_utf8(bytes) {
            Ok(text) => Some(page::read(self, path, id, &text)),
            Err(error) => {
                let valid = &error.as_bytes()[..error.utf8_error().valid_up_to()];
                self.complete = false;
                let line = 1 + valid.iter().filter(|byte| **byte == b'\n').count();
                self.diagnostics
                    .push(Diagnostic::error(position(path, line), "the file is not UTF-8"));
                None
            }
        }
    }

    fn page_name(&self, path: &str) -> Option<String> {
        let inside = if self.dir.is_empty() {
            path
        } else {
            path.strip_prefix(&self.dir)?.strip_prefix('/')?
        };
        let name = inside.strip_suffix(".md")?;
        Some(match self.page_prefix {
            Some(prefix) => format!("{prefix}/{name}"),
            None => name.to_owned(),
        })
    }

    fn unreadable(&mut self, path: &str, error: &FileError) {
        let message = match error {
            FileError::Outside => "the path leaves the docleaf directory".to_owned(),
            FileError::NotFound => "the file does not exist".to_owned(),
            FileError::Io(error) => format!("cannot read the file: {error}"),
        };
        self.file_error(path, message);
    }

    fn file_error(&mut self, path: &str, message: impl Into<String>) {
        self.complete = false;
        self.diagnostics.push(Diagnostic::error(position(path, 1), message));
    }
}

fn position(file: &str, line: usize) -> SourcePos {
    SourcePos { file: file.to_owned(), line: u32::try_from(line).unwrap_or(u32::MAX) }
}
