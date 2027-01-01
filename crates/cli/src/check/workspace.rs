use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use docbinder_link::{Catalog, Contents};
use docbinder_model::{Docleaf, Docspace, Id, PageLink, id_in_yaml};

use crate::content::{self, CONFIG as DOCLEAF};
use crate::problem::{Problem, path_in};

const DOCSPACE: &str = "docspace.yaml";

pub(crate) struct Workspace {
    pub(crate) root: String,
    pub(crate) catalog: Catalog,
    pub(crate) docleafs: Vec<LocalDocleaf>,
    pub(crate) docspaces: Vec<LocalDocspace>,
    pub(crate) problems: Vec<Problem>,
    pub(crate) docleafs_with_errors: BTreeMap<Id, String>,
    pub(crate) docspaces_with_errors: BTreeMap<Id, String>,
    pub(crate) unread_docleafs: Vec<String>,
    pub(crate) unread_directories: Vec<String>,
    configs: Vec<PathBuf>,
}

pub(crate) struct LocalDocleaf {
    pub(crate) config: Docleaf,
    pub(crate) shown_dir: String,
    file: PathBuf,
    content: OnceCell<Content>,
}

pub(crate) struct Content {
    pub(crate) contents: Contents,
    pub(crate) links: Vec<PageLink>,
    pub(crate) is_complete: bool,
    pub(crate) problems: Vec<Problem>,
}

pub(crate) struct LocalDocspace {
    pub(crate) config: Docspace,
    pub(crate) docleafs: BTreeSet<Id>,
    pub(crate) missing_uses: BTreeSet<Id>,
    pub(crate) shown_file: String,
    file: PathBuf,
}

struct Config {
    file: PathBuf,
    shown_dir: String,
    name: &'static str,
}

impl Workspace {
    pub(crate) fn read(root: &Path) -> io::Result<Self> {
        let real_root = root.canonicalize()?;
        fs::read_dir(&real_root)?;
        let shown_root = root.display().to_string();
        let shown_dir = if shown_root == "." { "" } else { &shown_root };
        let mut workspace = Self {
            root: shown_root.clone(),
            catalog: Catalog::default(),
            docleafs: Vec::new(),
            docspaces: Vec::new(),
            problems: Vec::new(),
            docleafs_with_errors: BTreeMap::new(),
            docspaces_with_errors: BTreeMap::new(),
            unread_docleafs: Vec::new(),
            unread_directories: Vec::new(),
            configs: Vec::new(),
        };
        let mut configs = Vec::new();
        let mut unread = Vec::new();
        find_configs(&real_root, shown_dir, &mut configs, &mut unread);
        for (directory, problem) in unread {
            workspace.unread_directories.push(directory);
            workspace.problems.push(problem);
        }
        for config in configs {
            workspace.configs.push(config.file.clone());
            let added = match config.name {
                DOCLEAF => {
                    let file = path_in(&config.shown_dir, DOCLEAF);
                    let before = workspace.docleafs.len();
                    let added = workspace.add_docleaf(config);
                    if workspace.docleafs.len() == before {
                        workspace.unread_docleafs.push(file);
                    }
                    added
                }
                _ => workspace.add_docspace(config),
            };
            workspace.problems.extend(added.err());
        }
        workspace.check_docspaces();
        Problem::sort_by_place(&mut workspace.problems);
        Ok(workspace)
    }

    fn add_docleaf(&mut self, found: Config) -> Result<(), Problem> {
        let in_directory = |problem: Problem| problem.in_directory(&found.shown_dir);
        let text = read(&found).map_err(in_directory)?;
        let config = content::parse_config(&text).map_err(|problem| {
            let file = path_in(&found.shown_dir, DOCLEAF);
            self.docleafs_with_errors.extend(id_in_yaml(&text).map(|id| (id, file)));
            in_directory(problem)
        })?;
        let first = self.docleaf(&config.id).map(|first| self.docleafs[first].shown_file());
        if first.is_none()
            && let Some(primary) = &config.primary_docspace
        {
            self.catalog.set_primary(config.id.clone(), primary.clone());
        }
        let docleaf = LocalDocleaf {
            config,
            shown_dir: found.shown_dir,
            file: found.file,
            content: OnceCell::new(),
        };
        let duplicate = first.map(|first| {
            let message =
                format!("docleaf id \"{}\" is already used by {first}", docleaf.config.id);
            Problem::error(message).at(docleaf.shown_file())
        });
        self.docleafs.push(docleaf);
        duplicate.map_or(Ok(()), Err)
    }

    fn add_docspace(&mut self, found: Config) -> Result<(), Problem> {
        let shown_file = path_in(&found.shown_dir, DOCSPACE);
        let error = |message: String| Problem::error(message).at(&shown_file);
        let text = read(&found).map_err(|problem| problem.in_directory(&found.shown_dir))?;
        let config = Docspace::from_yaml(&text).map_err(|e| {
            self.docspaces_with_errors.extend(id_in_yaml(&text).map(|id| (id, shown_file.clone())));
            error(e.to_string())
        })?;
        if let Some(first) = self.docspace(&config.id) {
            let message =
                format!("docspace id \"{}\" is already used by {}", config.id, first.shown_file);
            return Err(error(message));
        }
        self.catalog.add_docspace(&config).map_err(|e| error(e.to_string()))?;
        self.catalog.set_latest(&config.id, &config.version).map_err(|e| error(e.to_string()))?;
        let docleafs = config.docleafs().map_err(|e| error(e.to_string()))?.into_keys().collect();
        self.docspaces.push(LocalDocspace {
            config,
            docleafs,
            missing_uses: BTreeSet::new(),
            file: found.file,
            shown_file,
        });
        Ok(())
    }

    fn check_docspaces(&mut self) {
        let mut all_missing_uses = Vec::new();
        for docspace in &self.docspaces {
            let mut missing_uses = BTreeSet::new();
            let mut messages = Vec::new();
            for (id, version) in &docspace.config.uses {
                match self.docspace(id) {
                    None if self.docspaces_with_errors.contains_key(id) => {}
                    None => messages.push(format!(
                        "docspace \"{id}\" in uses was not found in \"{}\"",
                        self.root
                    )),
                    Some(used) if used.config.version != *version => messages.push(format!(
                        "uses has docspace \"{id}\" {version}, but {} is version {}",
                        used.shown_file, used.config.version
                    )),
                    Some(_) => continue,
                }
                missing_uses.insert(id.clone());
            }
            for (id, version) in docspace.config.docleafs().unwrap_or_default() {
                match self.docleaf(&id).map(|index| &self.docleafs[index]) {
                    None if self.docleafs_with_errors.contains_key(&id) => {}
                    None => messages.push(format!(
                        "docleaf \"{id}\" in the menu was not found in \"{}\"",
                        self.root
                    )),
                    Some(docleaf) if docleaf.config.version != version => messages.push(format!(
                        "the menu has docleaf \"{id}\" {version}, but {} is version {}",
                        docleaf.shown_file(),
                        docleaf.config.version
                    )),
                    Some(_) => {}
                }
            }
            self.problems.extend(
                messages.into_iter().map(|text| Problem::error(text).at(&docspace.shown_file)),
            );
            all_missing_uses.push(missing_uses);
        }
        for (docspace, missing) in self.docspaces.iter_mut().zip(all_missing_uses) {
            docspace.missing_uses = missing;
        }
    }

    pub(crate) fn check_primary_docspace(&self, docleaf: &LocalDocleaf) -> Option<Problem> {
        let primary = docleaf.config.primary_docspace.as_ref()?;
        let message = match self.docspace(primary) {
            None if self.docspaces_with_errors.contains_key(primary) => return None,
            None => format!("primary docspace \"{primary}\" was not found in \"{}\"", self.root),
            Some(docspace) if !docspace.docleafs.contains(&docleaf.config.id) => {
                format!("primary docspace \"{primary}\" does not contain this docleaf")
            }
            Some(_) => return None,
        };
        Some(Problem::warning(message).at(DOCLEAF))
    }

    pub(crate) fn docleaf(&self, id: &Id) -> Option<usize> {
        self.docleafs.iter().position(|docleaf| docleaf.config.id == *id)
    }

    pub(crate) fn docspace(&self, id: &Id) -> Option<&LocalDocspace> {
        self.docspaces.iter().find(|docspace| docspace.config.id == *id)
    }

    pub(crate) fn has_config_in(&self, path: &Path) -> bool {
        self.configs.iter().any(|config| config.starts_with(path))
    }

    pub(crate) fn readings_in(&self, path: &Path) -> BTreeMap<usize, BTreeSet<Option<usize>>> {
        let mut readings: BTreeMap<usize, BTreeSet<Option<usize>>> = BTreeMap::new();
        for (index, docleaf) in self.docleafs.iter().enumerate() {
            let is_chosen = docleaf.file.starts_with(path);
            let docspaces: Vec<_> = (0..self.docspaces.len())
                .filter(|docspace| self.docspaces[*docspace].docleafs.contains(&docleaf.config.id))
                .collect();
            let chosen = docspaces.iter().copied().filter(|docspace| {
                let is_first = self.docleaf(&docleaf.config.id) == Some(index);
                is_chosen || (is_first && self.docspaces[*docspace].file.starts_with(path))
            });
            let mut chosen: BTreeSet<_> = chosen.map(Some).collect();
            if is_chosen && chosen.is_empty() {
                chosen.insert(None);
            }
            if !chosen.is_empty() {
                readings.insert(index, chosen);
            }
        }
        readings
    }
}

impl LocalDocleaf {
    pub(crate) fn dir(&self) -> &Path {
        self.file.parent().unwrap_or(&self.file)
    }

    pub(crate) fn shown_file(&self) -> String {
        path_in(&self.shown_dir, DOCLEAF)
    }

    pub(crate) fn content(&self) -> &Content {
        self.content.get_or_init(|| {
            let mut problems = Vec::new();
            let adapted = content::read_sources(self.dir(), &self.config, &mut problems);
            let problems_in_sources = problems.len();
            let index = content::index(&self.config, &adapted, &mut problems);
            Content {
                contents: Contents::new(index.xref, &adapted.nav),
                links: index.links.links,
                is_complete: adapted.complete && problems.len() == problems_in_sources,
                problems,
            }
        })
    }
}

fn read(config: &Config) -> Result<String, Problem> {
    fs::read_to_string(&config.file)
        .map_err(|error| Problem::error(format!("cannot read the file: {error}")).at(config.name))
}

fn find_configs(
    dir: &Path,
    shown_dir: &str,
    found: &mut Vec<Config>,
    unread: &mut Vec<(String, Problem)>,
) {
    let entries = fs::read_dir(dir).and_then(Iterator::collect::<io::Result<Vec<_>>>);
    let mut entries = match entries {
        Ok(entries) => entries,
        Err(error) => {
            let message = format!("cannot read the directory: {error}");
            unread.push((shown_dir.to_owned(), Problem::error(message).at(shown_dir)));
            return;
        }
    };
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let path = entry.path();
        if path.is_dir() {
            if !name.starts_with('.') && !path.is_symlink() {
                find_configs(&path, &path_in(shown_dir, &name), found, unread);
            }
        } else if let Some(name) = [DOCLEAF, DOCSPACE].into_iter().find(|known| *known == name) {
            found.push(Config { file: path, shown_dir: shown_dir.to_owned(), name });
        }
    }
}
