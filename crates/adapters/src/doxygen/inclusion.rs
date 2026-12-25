use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex_lite::Regex;
use suds_model::SourcePos;

use super::config::Settings;
use super::run::Failure;
use crate::Diagnostic;

static COMMENTS_OF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^CommentCnv: (.+?)(?: curPos=\d+)?$").expect("pattern is valid"));

static CODE_OF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^Preprocessor output of (.+) \(size: \d+ bytes\):$").expect("pattern is valid")
});

pub(super) struct Included {
    pub(super) files: BTreeSet<String>,
    pub(super) outside: Vec<Diagnostic>,
}

pub(super) struct Search<'a> {
    pub(super) root: &'a Path,
    pub(super) directory: &'a Path,
    pub(super) settings: &'a Settings,
    pub(super) doxyfile: &'a SourcePos,
}

impl Search<'_> {
    pub(super) fn run<'f>(
        &self,
        log: &str,
        inputs: impl Iterator<Item = &'f str>,
    ) -> Result<Included, Failure> {
        let commented = self.files_with_comments(log);
        let example_paths = self.settings.example_paths(self.directory);
        let mut finder = Finder {
            search: self,
            examples: self.examples(&example_paths),
            example_paths,
            include_paths: self.settings.include_paths(self.directory),
            preprocessed: preprocessed_names(log),
            waiting: Vec::new(),
            seen: BTreeSet::new(),
            outside: Vec::new(),
        };
        finder.read_comments(log, self.doxyfile);
        for input in inputs {
            if !commented.contains(input) {
                return Err(Failure::new(format!(
                    "cannot check which files {input} includes, because this version of Doxygen does not show its comments"
                )));
            }
            finder.read_code(&self.root.join(input));
        }
        while let Some(path) = finder.waiting.pop() {
            finder.read_code(&path);
            if let Ok(bytes) = fs::read(&path) {
                finder.read_comments(&String::from_utf8_lossy(&bytes), &self.start_of(&path));
            }
        }
        Ok(Included {
            files: finder.seen.iter().filter_map(|path| self.relative(path)).collect(),
            outside: finder.outside,
        })
    }

    fn files_with_comments(&self, log: &str) -> BTreeSet<String> {
        log.lines()
            .filter_map(|line| COMMENTS_OF.captures(line))
            .filter_map(|found| self.relative(Path::new(&found[1])))
            .collect()
    }

    fn examples(&self, paths: &[PathBuf]) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut waiting = paths.to_vec();
        let mut seen = HashSet::new();
        while let Some(path) = waiting.pop() {
            let is_new = fs::canonicalize(&path).is_ok_and(|path| seen.insert(path));
            match fs::read_dir(&path) {
                Ok(entries) if is_new => {
                    let children = entries.filter_map(Result::ok).map(|entry| entry.path());
                    let is_deep = self.settings.searches_examples_deeply();
                    waiting.extend(children.filter(|child| is_deep || !child.is_dir()));
                }
                Ok(_) => {}
                Err(_) => found.push(path),
            }
        }
        found
    }

    fn relative(&self, path: &Path) -> Option<String> {
        path.strip_prefix(self.root).ok()?.to_str().map(str::to_owned)
    }

    fn start_of(&self, path: &Path) -> SourcePos {
        match self.relative(path) {
            Some(file) => SourcePos { file, line: 1 },
            None => self.doxyfile.clone(),
        }
    }
}

fn preprocessed_names(log: &str) -> BTreeSet<String> {
    static INCLUDE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*#include (.+?): ").expect("pattern is valid"));
    log.lines()
        .filter_map(|line| INCLUDE.captures(line))
        .map(|found| found[1].trim_matches(['"', '<', '>']).to_owned())
        .collect()
}

struct Finder<'a> {
    search: &'a Search<'a>,
    examples: Vec<PathBuf>,
    example_paths: Vec<PathBuf>,
    include_paths: Vec<PathBuf>,
    preprocessed: BTreeSet<String>,
    waiting: Vec<PathBuf>,
    seen: BTreeSet<PathBuf>,
    outside: Vec<Diagnostic>,
}

impl Finder<'_> {
    fn read_comments(&mut self, text: &str, start: &SourcePos) {
        static COMMAND: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(concat!(
                r"[@\\](?:(?:dont|verb|html|latex|rtf|man|docbook|xml)?include|includelineno",
                r"|includedoc|snippet|snippetlineno|snippetdoc|example)\b(?:\{[^}]*\})?",
                r#"(?:\s|\*|\\ilinebr|\\iline \d+)*(?:"([^"\n]*)"|([^\n]*))"#,
            ))
            .expect("pattern is valid")
        });
        let mut places = Places::new(self.search, start);
        let mut read_to = 0;
        for command in COMMAND.captures_iter(text) {
            let start = command.get(0).map_or(0, |found| found.start());
            places.advance(&text[read_to..start]);
            read_to = start;
            let mut names = BTreeSet::new();
            if let Some(quoted) = command.get(1) {
                names.insert(quoted.as_str());
            } else if let Some(line) = command.get(2) {
                names.insert(line.as_str().trim());
                names.extend(line.as_str().split_whitespace().next());
            }
            for name in names.into_iter().filter(|name| !name.is_empty()) {
                for path in self.example_files(name) {
                    self.include(name, &path, places.current());
                }
            }
        }
    }

    fn example_files(&self, name: &str) -> Vec<PathBuf> {
        let directories = self.example_paths.iter().map(PathBuf::as_path);
        let joined = directories.chain([self.search.directory]).map(|path| path.join(name));
        let last = Path::new(name).file_name();
        let same_name = self.examples.iter().filter(|path| {
            path.file_name().zip(last).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
        });
        joined.chain(same_name.cloned()).collect()
    }

    fn read_code(&mut self, path: &Path) {
        static INCLUDE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"^\s*#\s*(?:include|include_next|import)\s*["<]([^">]+)[">]"#)
                .expect("pattern is valid")
        });
        static ANY_INCLUDE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"#\s*(?:include|import)").expect("pattern is valid"));
        if !self.search.settings.follows_includes() {
            return;
        }
        let Ok(bytes) = fs::read(path) else { return };
        let mut place = self.search.start_of(path);
        for (line, text) in (1..).zip(String::from_utf8_lossy(&bytes).lines()) {
            let names = match INCLUDE.captures(text) {
                Some(found) => BTreeSet::from([found[1].to_owned()]),
                None if ANY_INCLUDE.is_match(text) => self.preprocessed.clone(),
                None => continue,
            };
            place.line = line;
            for name in names {
                let parent = path.parent().into_iter().map(Path::to_owned);
                let mut candidates =
                    parent.chain(self.include_paths.clone()).map(|parent| parent.join(&name));
                if let Some(included) = candidates.find(|path| path.is_file()) {
                    self.include(&name, &included, place.clone());
                }
            }
        }
    }

    fn include(&mut self, name: &str, path: &Path, place: SourcePos) {
        let Some(found) = fs::canonicalize(path).ok().filter(|path| path.is_file()) else {
            return;
        };
        if !found.starts_with(self.search.root) {
            let message = format!("{name:?} is a file outside the docleaf, it cannot be included");
            let error = Diagnostic::error(place, message);
            if !self.outside.contains(&error) {
                self.outside.push(error);
            }
        } else if self.seen.insert(found.clone()) {
            self.waiting.push(found);
        }
    }
}

struct Places<'a> {
    search: &'a Search<'a>,
    place: SourcePos,
    line: String,
}

impl<'a> Places<'a> {
    fn new(search: &'a Search<'a>, start: &SourcePos) -> Self {
        Self { search, place: start.clone(), line: String::new() }
    }

    fn advance(&mut self, text: &str) {
        let mut lines = text.split('\n');
        self.line += lines.next().unwrap_or_default();
        for next in lines {
            self.place = self.current();
            if COMMENTS_OF.is_match(&self.line) || CODE_OF.is_match(&self.line) {
                self.place.line = 0;
            } else if !["output=[", "---------"].contains(&self.line.as_str())
                || self.place.line != 0
            {
                self.place.line += 1;
            } else {
                self.place.line = 1;
            }
            next.clone_into(&mut self.line);
        }
    }

    fn current(&self) -> SourcePos {
        static MARK: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"\\ifile "([^"]+)"|\\iline (\d+)"#).expect("pattern is valid")
        });
        if let Some(file) = COMMENTS_OF.captures(&self.line).or(CODE_OF.captures(&self.line)) {
            return self.search.start_of(Path::new(&file[1]));
        }
        let mut place = self.place.clone();
        for mark in MARK.captures_iter(&self.line) {
            if let Some(file) = mark.get(1) {
                place = self.search.start_of(Path::new(file.as_str()));
            }
            if let Some(line) = mark.get(2).and_then(|line| line.as_str().parse().ok()) {
                place.line = line;
            }
        }
        place
    }
}
