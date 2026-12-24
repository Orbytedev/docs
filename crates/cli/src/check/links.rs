use std::collections::BTreeSet;

use indexmap::IndexMap;
use suds_link::{Context, Reader, ResolveError, resolve};
use suds_model::{Id, Ref};

use super::workspace::{LocalDocleaf, LocalDocspace, Workspace};
use crate::problem::Problem;

pub(super) fn check(
    workspace: &Workspace,
    docleaf: &LocalDocleaf,
    docspaces: &BTreeSet<Option<usize>>,
) -> Vec<Problem> {
    let readings: Vec<_> = docspaces
        .iter()
        .map(|index| {
            Reading::new(workspace, docleaf, index.map(|index| &workspace.docspaces[index]))
        })
        .collect();
    let mut problems = Vec::new();
    for link in &docleaf.content().links {
        let mut wrong: IndexMap<Wrong, Vec<&Id>> = IndexMap::new();
        for reading in &readings {
            if let Err(error) = reading.check(&link.target) {
                let read_in = wrong.entry(error).or_default();
                read_in.extend(reading.docspace.map(|docspace| &docspace.config.id));
            }
        }
        for (Wrong { mut message, help }, read_in) in wrong {
            if !read_in.is_empty() && read_in.len() < readings.len() {
                let names: Vec<_> = read_in.iter().map(|id| id.as_str()).collect();
                message += &format!(" (when read in {})", names.join(" and "));
            }
            let problem = Problem::error(message).at_source(link.source.clone());
            problems.push(match help {
                Some(help) => problem.help(help),
                None => problem,
            });
        }
    }
    problems
}

#[derive(PartialEq, Eq, Hash)]
struct Wrong {
    message: String,
    help: Option<String>,
}

struct Reading<'a> {
    workspace: &'a Workspace,
    docleaf: &'a LocalDocleaf,
    docspace: Option<&'a LocalDocspace>,
    reader: Reader,
}

impl<'a> Reading<'a> {
    fn new(
        workspace: &'a Workspace,
        docleaf: &'a LocalDocleaf,
        docspace: Option<&'a LocalDocspace>,
    ) -> Self {
        let context = match docspace {
            Some(LocalDocspace { config, .. }) => {
                Context::Docspace { id: config.id.clone(), version: config.version.clone() }
            }
            None => Context::Standalone { version: docleaf.config.version.clone() },
        };
        let reader = Reader { context, docleaf: docleaf.config.id.clone() };
        Self { workspace, docleaf, docspace, reader }
    }

    fn check(&self, link: &Ref) -> Result<(), Wrong> {
        let target = match resolve(&self.workspace.catalog, &self.reader, link) {
            Ok(target) => target,
            Err(error) if self.is_reported_for_the_docspace(link, &error) => return Ok(()),
            Err(error) => return Err(self.no_target(link, &error)),
        };
        let Some(id) = target.as_ref().and_then(|target| target.docleaf()) else {
            return Ok(());
        };
        let Some(docleaf) = self.local(id) else {
            let root = &self.workspace.root;
            let message =
                format!("cannot check {link}: docleaf \"{id}\" was not found in \"{root}\"");
            return Err(Wrong { message, help: None });
        };
        let content = docleaf.content();
        content.contents.find(link).map(drop).map_err(|error| {
            if content.is_complete {
                Wrong { message: error.to_string(), help: error.suggestion() }
            } else {
                Wrong {
                    message: format!("cannot check {link}: docleaf \"{id}\" has errors"),
                    help: Some(format!(
                        "fix the errors in {} and its sources first",
                        docleaf.shown_file()
                    )),
                }
            }
        })
    }

    fn local(&self, id: &Id) -> Option<&'a LocalDocleaf> {
        if *id == self.docleaf.config.id {
            return Some(self.docleaf);
        }
        self.workspace.docleaf(id).map(|index| &self.workspace.docleafs[index])
    }

    fn is_reported_for_the_docspace(&self, link: &Ref, error: &ResolveError) -> bool {
        let (ResolveError::DocspaceNotFound(docspace)
        | ResolveError::VersionNotFound { docspace, .. }) = error
        else {
            return false;
        };
        let names_a_version = matches!(link, Ref::Space { version: Some(_), .. });
        !names_a_version
            && self.docspace.is_some_and(|reading| reading.missing_uses.contains(docspace))
    }

    fn no_target(&self, link: &Ref, error: &ResolveError) -> Wrong {
        let look_elsewhere = || {
            format!(
                "docleafs and docspaces are looked up in \"{}\", use --root to choose another directory",
                self.workspace.root
            )
        };
        match (link, error) {
            (
                Ref::Leaf { leaf, .. } | Ref::Sym { leaf, .. },
                ResolveError::DocspaceNotFound(id),
            ) => {
                let message = format!(
                    "docleaf \"{leaf}\" has the primary docspace \"{id}\", which does not exist"
                );
                Wrong { message, help: Some(look_elsewhere()) }
            }
            (_, ResolveError::DocleafNotFound(id)) if self.local(id).is_some() => {
                let file = self.local(id).map(LocalDocleaf::shown_file).unwrap_or_default();
                let help = format!("add it to a docspace, or set primary_docspace in {file}");
                Wrong { message: error.to_string(), help: Some(help) }
            }
            (_, ResolveError::DocleafNotInDocspace { .. }) => Wrong {
                message: error.to_string(),
                help: self.workspace.catalog.suggest(&self.reader, error),
            },
            _ => Wrong {
                message: error.to_string(),
                help: self
                    .workspace
                    .catalog
                    .suggest(&self.reader, error)
                    .or_else(|| Some(look_elsewhere())),
            },
        }
    }
}
