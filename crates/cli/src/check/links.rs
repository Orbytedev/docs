use std::collections::BTreeSet;

use docbinder_link::{Context, Reader, ResolveError, resolve};
use docbinder_model::{Id, Ref};
use indexmap::IndexMap;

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
            Err(error) => return Err(self.no_target(link, &error)),
        };
        let Some(id) = target.as_ref().and_then(|target| target.docleaf()) else {
            return Ok(());
        };
        let Some(docleaf) = self.local(id) else {
            if let Some(file) = self.workspace.docleafs_with_errors.get(id) {
                return Err(cannot_check(link, &format!("docleaf \"{id}\" has errors"), file));
            }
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
                let place = format!("{} and its sources", docleaf.shown_file());
                cannot_check(link, &format!("docleaf \"{id}\" has errors"), &place)
            }
        })
    }

    fn local(&self, id: &Id) -> Option<&'a LocalDocleaf> {
        if *id == self.docleaf.config.id {
            return Some(self.docleaf);
        }
        self.workspace.docleaf(id).map(|index| &self.workspace.docleafs[index])
    }

    fn blocked_by_errors(&self, link: &Ref, error: &ResolveError) -> Option<Wrong> {
        match error {
            ResolveError::DocleafNotFound(id) if self.local(id).is_none() => {
                let file = self.workspace.docleafs_with_errors.get(id)?;
                Some(cannot_check(link, &format!("docleaf \"{id}\" has errors"), file))
            }
            ResolveError::DocspaceNotFound(id) => {
                match self.workspace.docspaces_with_errors.get(id) {
                    Some(file) => {
                        let reason = format!("docspace \"{id}\" has errors");
                        Some(cannot_check(link, &reason, file))
                    }
                    None => self.blocked_by_uses(link, id),
                }
            }
            ResolveError::VersionNotFound { docspace, .. } => self.blocked_by_uses(link, docspace),
            _ => None,
        }
    }

    fn blocked_by_uses(&self, link: &Ref, docspace: &Id) -> Option<Wrong> {
        let names_a_version = matches!(link, Ref::Space { version: Some(_), .. });
        let reading = self
            .docspace
            .filter(|reading| !names_a_version && reading.missing_uses.contains(docspace))?;
        let file = &reading.shown_file;
        Some(cannot_check(link, &format!("the uses in {file} have errors"), file))
    }

    fn no_target(&self, link: &Ref, error: &ResolveError) -> Wrong {
        if let Some(wrong) = self.blocked_by_errors(link, error) {
            return wrong;
        }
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

fn cannot_check(link: &Ref, reason: &str, place: &str) -> Wrong {
    Wrong {
        message: format!("cannot check {link}: {reason}"),
        help: Some(format!("fix the errors in {place} first")),
    }
}
