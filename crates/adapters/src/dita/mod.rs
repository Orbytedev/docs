mod doctype;
mod job;
mod link;
mod log;
mod menu;
mod pages;
mod problems;
mod run;
mod sources;
mod table;
mod text;
mod xml;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use docbinder_model::{Id, Nav, NavPage, PageId, SchemaVersion, SourcePos};

use crate::assets::Assets;
use crate::files::{self, FileError};
use crate::flow::is_deeper_than;
use crate::{Adapted, Diagnostic, MAX_DEPTH};
use job::Job;
use log::TemporaryNames;
use menu::Menu;
use pages::{Page, Targets};
use problems::Problems;
use sources::Sources;
use text::Reader;
use xml::Node;

struct Failure {
    message: String,
    suggestion: Option<&'static str>,
}

impl Failure {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), suggestion: None }
    }

    fn suggest(self, suggestion: &'static str) -> Self {
        Self { suggestion: Some(suggestion), ..self }
    }
}

impl From<FileError> for Failure {
    fn from(error: FileError) -> Self {
        Self::new(error.to_string())
    }
}

pub(crate) fn read(
    root: &Path,
    docleaf: &Id,
    source_path: &str,
    page_prefix: Option<&Id>,
) -> Adapted {
    let mut adapted = Adapted {
        pages: Vec::new(),
        nav: Nav { schema: SchemaVersion, items: Vec::new() },
        assets: Vec::new(),
        files: BTreeSet::new(),
        tools: BTreeMap::new(),
        complete: true,
        tool_unavailable: false,
        diagnostics: Vec::new(),
    };
    let leaf = Leaf { root, docleaf, page_prefix };
    if let Err(failure) = leaf.read(source_path, &mut adapted) {
        let place = SourcePos { file: source_path.to_owned(), line: 1 };
        let mut error = Diagnostic::error(place, failure.message);
        error.suggestion = failure.suggestion.map(str::to_owned);
        adapted.diagnostics.push(error);
        adapted.complete = false;
    }
    adapted
        .diagnostics
        .sort_by(|a, b| (&a.source.file, a.source.line).cmp(&(&b.source.file, b.source.line)));
    adapted
}

struct Leaf<'a> {
    root: &'a Path,
    docleaf: &'a Id,
    page_prefix: Option<&'a Id>,
}

impl Leaf<'_> {
    fn read(&self, source_path: &str, adapted: &mut Adapted) -> Result<(), Failure> {
        let (root, map) = self.locate(source_path)?;
        let version = run::version().inspect_err(|_| adapted.tool_unavailable = true)?;
        adapted.tools.insert(run::NAME.to_owned(), version);
        let run = run::run(&root.join(&map))?;
        let directory = &run.directory;
        let sources = Sources::new(&root, directory);
        let map_place = SourcePos { file: map.clone(), line: 1 };
        let names = log::temporary_names(&run.log);
        let mut log = log::read(&run.log, &sources, &names, &map_place);
        let job = match Job::read(directory) {
            Ok(job) => job,
            Err(failure) => {
                if log.is_empty() {
                    return Err(failure);
                }
                adapted.diagnostics.extend(log.into_iter().map(|entry| entry.diagnostic));
                adapted.complete = false;
                return Ok(());
            }
        };
        let source =
            Source { root: &root, sources: &sources, job: &job, names: &names, map: map_place };
        let refused = source.refused_files(directory, &mut adapted.files);
        if !refused.is_empty() {
            adapted.diagnostics.extend(refused);
            adapted.complete = false;
            return Ok(());
        }
        let has_errors = log.iter().any(|entry| problems::is_error(&entry.diagnostic));
        if !run.succeeded {
            if !has_errors {
                return Err(Failure::new("DITA-OT failed without saying why"));
            }
            adapted.diagnostics.extend(log.drain(..).map(|entry| entry.diagnostic));
            adapted.complete = false;
            return Ok(());
        }

        let missing_keys = log.iter().filter_map(|entry| entry.missing_key.clone()).collect();
        let is_log_complete = log
            .iter()
            .all(|entry| entry.missing_key.is_some() || !problems::is_error(&entry.diagnostic));
        let mut problems = Problems::default();
        self.pages(&source, directory, &missing_keys, &mut problems, adapted)?;
        adapted.complete = is_log_complete && !problems.is_incomplete;
        adapted.diagnostics = problems.finish(log);
        Ok(())
    }

    fn locate(&self, source_path: &str) -> Result<(PathBuf, String), Failure> {
        let map = files::join("", source_path)
            .filter(|_| !source_path.starts_with('/'))
            .ok_or(FileError::Outside)?;
        if !map.ends_with(".ditamap") {
            return Err(Failure::new("the source of type dita must be a .ditamap file"));
        }
        files::locate_exact_name(self.root, &map)?;
        let root = fs::canonicalize(self.root).map_err(FileError::from)?;
        Ok((root, map))
    }

    fn pages(
        &self,
        source: &Source,
        directory: &Path,
        missing_keys: &BTreeSet<String>,
        problems: &mut Problems,
        adapted: &mut Adapted,
    ) -> Result<(), Failure> {
        let map_text = xml::load(directory, &decode(&source.job.map))?;
        let map = xml::parse(&map_text)?;
        let entries = menu::read(map.root_element(), &source.job.map);
        menu::check_not_empty(&entries)?;

        let mut texts: Vec<(&str, PageId, String)> = Vec::new();
        for (uri, node) in menu::topics(&entries) {
            let place = source.place(node);
            match xml::load(directory, &decode(uri)) {
                Ok(text) => match PageId::new(self.page_name(source, uri)) {
                    Ok(id) => match texts.iter().find(|(_, other, _)| *other == id) {
                        Some((other, _, _)) => {
                            let (file, other) = (source.file(uri), source.file(other));
                            let message =
                                format!("{file} and {other} have the same page ID \"{id}\"");
                            let error =
                                Diagnostic::error(place, message).suggest("rename one of them");
                            problems.lost_content(error);
                        }
                        None => texts.push((uri, id, text)),
                    },
                    Err(error) => {
                        problems.lost_content(Diagnostic::error(place, error.to_string()));
                    }
                },
                Err(_) => source.no_topic(uri, place, problems),
            }
        }
        let mut documents = Vec::new();
        for (uri, id, text) in &texts {
            documents.push((*uri, id, xml::parse(text)?));
        }
        let mut pages: Vec<Page> = Vec::new();
        for (uri, id, document) in &documents {
            let root = document.root_element();
            if is_deeper_than(MAX_DEPTH, root) {
                let message = "the content is nested too deeply";
                problems.lost_content(Diagnostic::error(source.place(root), message));
                continue;
            }
            pages.push(Page { uri, id: (*id).clone(), root });
        }

        let nav_page = |uri: &str| {
            let page = pages.iter().find(|page| page.uri == uri)?;
            Some(NavPage { page: page.id.clone(), title: page.title(), children: Vec::new() })
        };
        let mut menu = Menu {
            page: &nav_page,
            file: &|uri| source.file(uri),
            place: &|node| source.place(node),
            problems,
            shown: BTreeSet::new(),
        };
        adapted.nav.items = menu.items(&entries);

        let targets = Targets::new(&pages);
        let mut assets = Assets::default();
        for page in &pages {
            let mut reader = Reader {
                source,
                targets: &targets,
                missing_keys,
                docleaf: self.docleaf,
                page,
                problems,
                assets: &mut assets,
                topic: "",
                level: 1,
            };
            let content = reader.page();
            adapted.pages.push(docbinder_model::Page {
                schema: SchemaVersion,
                id: page.id.clone(),
                title: page.title(),
                description: xml::topics(page.root).first().copied().and_then(text::description),
                content,
            });
        }
        adapted.files.extend(assets.paths().cloned());
        adapted.assets = assets.finish();
        Ok(())
    }

    fn page_name(&self, source: &Source, uri: &str) -> String {
        let result = source.job.get(uri).map(|file| file.result.as_str()).unwrap_or(uri);
        let path = source.sources.path(result).unwrap_or_else(|| uri.to_owned());
        let directory = files::parent(&source.map.file);
        let inside = path.strip_prefix(directory).and_then(|path| path.strip_prefix('/'));
        let path = inside.unwrap_or(&path);
        let name = path.rsplit_once('.').map_or(path, |(name, _)| name);
        match self.page_prefix {
            Some(prefix) => format!("{prefix}/{name}"),
            None => name.to_owned(),
        }
    }
}

fn decode(uri: &str) -> String {
    percent_encoding::percent_decode_str(uri).decode_utf8_lossy().into_owned()
}

struct Source<'a> {
    root: &'a Path,
    sources: &'a Sources<'a>,
    job: &'a Job,
    names: &'a TemporaryNames,
    map: SourcePos,
}

impl Source<'_> {
    fn place(&self, node: Node) -> SourcePos {
        self.sources.place(node).unwrap_or_else(|| self.map.clone())
    }

    fn path(&self, uri: &str) -> Option<String> {
        self.sources.path(&self.job.get(uri)?.source)
    }

    fn file(&self, uri: &str) -> String {
        self.path(uri).unwrap_or_else(|| decode(uri))
    }

    fn exists(&self, uri: &str) -> bool {
        self.path(uri).is_some_and(|path| self.root.join(path).is_file())
    }

    fn no_topic(&self, uri: &str, place: SourcePos, problems: &mut Problems) {
        let file = self.file(uri);
        if self.exists(uri) {
            if !doctype::is_declared(&self.root.join(&file)) {
                let start = SourcePos { file: file.clone(), line: 1 };
                let error = Diagnostic::error(start, "the topic has no DITA document type")
                    .suggest("start the file with the <!DOCTYPE> of the topic");
                problems.missing_file(&file, error);
            }
            let error = Diagnostic::error(place, format!("cannot read topic {file}"));
            problems.unreadable_file(&file, error);
        } else {
            let error = Diagnostic::error(place, format!("topic {file} does not exist"));
            problems.missing_file(&file, error);
        }
    }

    fn refused_files(&self, directory: &Path, read: &mut BTreeSet<String>) -> Vec<Diagnostic> {
        let parsed_in_job = self.job.files().filter(|file| file.is_parsed());
        let mut parsed: BTreeSet<String> = parsed_in_job.map(|file| file.source.clone()).collect();
        parsed.extend(self.names.values().cloned());
        for uri in self.job.uris() {
            parsed.extend(merged_sources(directory, uri));
        }
        let local =
            self.job.files().filter(|file| file.is_code() || file.source.starts_with("file:"));
        let mut uris: BTreeSet<&String> = local.map(|file| &file.source).collect();
        uris.extend(&parsed);
        let is_code = |uri: &str| self.job.files().any(|file| file.source == uri && file.is_code());
        let mut refused = Vec::new();
        for uri in uris {
            let path = self.sources.path(uri);
            let found = path.as_ref().map(|path| files::read(self.root, path));
            match (path, found) {
                (Some(path), Some(Ok(bytes))) => {
                    if parsed.contains(uri) {
                        refused.extend(doctype::check(self.root, &path, &bytes));
                    }
                    if parsed.contains(uri) || is_code(uri) {
                        read.insert(path);
                    }
                }
                (None, _) | (_, Some(Err(FileError::Outside))) => {
                    let file = self.sources.shown(uri);
                    let message = format!("DITA-OT reads {file}, which is outside the docleaf");
                    refused.push(Diagnostic::error(self.map.clone(), message));
                }
                _ => {}
            }
        }
        refused
    }
}

fn merged_sources(directory: &Path, uri: &str) -> BTreeSet<String> {
    let Ok(text) = xml::load(directory, &decode(uri)) else { return BTreeSet::new() };
    let Ok(document) = xml::parse(&text) else { return BTreeSet::new() };
    let sources = document.descendants().filter_map(|node| node.attribute("xtrf"));
    sources.map(str::to_owned).collect()
}
