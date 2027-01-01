mod index;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use docbinder_adapters::{Adapted, adapt};
use docbinder_model::{Docleaf, Nav, PageId, SchemaVersion, apply_aliases};

use crate::problem::Problem;
pub(crate) use index::Index;

pub(crate) const CONFIG: &str = "docleaf.yaml";

pub(crate) fn parse_config(text: &str) -> Result<Docleaf, Problem> {
    let docleaf =
        Docleaf::from_yaml(text).map_err(|error| Problem::error(error.to_string()).at(CONFIG))?;
    if docleaf.sources.is_empty() {
        return Err(Problem::error("the docleaf has no sources").at(CONFIG));
    }
    Ok(docleaf)
}

pub(crate) fn read_sources(root: &Path, docleaf: &Docleaf, problems: &mut Vec<Problem>) -> Adapted {
    let mut all = Adapted {
        pages: Vec::new(),
        nav: Nav { schema: SchemaVersion, items: Vec::new() },
        assets: Vec::new(),
        files: BTreeSet::from([CONFIG.to_owned()]),
        tools: BTreeMap::new(),
        complete: true,
        tool_unavailable: false,
        diagnostics: Vec::new(),
    };
    let mut origins: BTreeMap<PageId, &str> = BTreeMap::new();
    for source in &docleaf.sources {
        let read = adapt(root, docleaf, source);
        problems.extend(read.diagnostics.into_iter().map(Problem::from));
        for page in &read.pages {
            if let Some(first) = origins.insert(page.id.clone(), &source.path) {
                let message =
                    format!("page \"{}\" is in two sources: {first} and {}", page.id, source.path);
                problems.push(
                    Problem::error(message)
                        .at(CONFIG)
                        .help("rename one of the pages, or give the sources different chips"),
                );
            }
        }
        all.pages.extend(read.pages);
        all.nav.items.extend(read.nav.items);
        all.assets.extend(read.assets);
        all.files.extend(read.files);
        all.tools.extend(read.tools);
        all.complete &= read.complete;
        all.tool_unavailable |= read.tool_unavailable;
    }
    all
}

pub(crate) fn index(docleaf: &Docleaf, content: &Adapted, problems: &mut Vec<Problem>) -> Index {
    let mut index = index::read(docleaf, &content.pages);
    if let Err(errors) = apply_aliases(&docleaf.aliases, &mut index.xref.pages) {
        problems.extend(errors.iter().map(|e| Problem::error(e.to_string()).at(CONFIG)));
    }
    let pages = content.pages.iter().map(|page| page_file(&page.id));
    let assets = content.assets.iter().map(|asset| asset_file(&asset.path));
    let names: BTreeSet<_> = pages.chain(assets).collect();
    let conflicts = case_conflicts(names.iter().map(String::as_str));
    problems.extend(conflicts.into_iter().map(|problem| problem.at(CONFIG)));
    index
}

pub(crate) fn page_file(page: &PageId) -> String {
    format!("pages/{page}.json")
}

pub(crate) fn asset_file(path: &str) -> String {
    format!("assets/{path}")
}

fn case_conflicts<'a>(names: impl Iterator<Item = &'a str>) -> Vec<Problem> {
    let mut seen: BTreeMap<String, &str> = BTreeMap::new();
    let mut reported = BTreeSet::new();
    let mut problems = Vec::new();
    for name in names {
        let ends = name.match_indices('/').map(|(end, _)| end).chain([name.len()]);
        for path in ends.map(|end| &name[..end]) {
            let first = *seen.entry(path.to_lowercase()).or_insert(path);
            if first != path {
                if reported.insert(path) {
                    problems.push(
                        Problem::error(format!("{first:?} and {path:?} differ only in case"))
                            .help("some systems cannot store both, rename one of them"),
                    );
                }
                break;
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_differ_only_in_case_are_errors() {
        let conflicts = |names: &[&str]| -> Vec<String> {
            case_conflicts(names.iter().copied()).iter().map(ToString::to_string).collect()
        };
        let problem = |first: &str, second: &str| {
            format!(
                "error: \"{first}\" and \"{second}\" differ only in case\n  help: some systems cannot store both, rename one of them"
            )
        };
        assert_eq!(
            conflicts(&["pages/P.json", "pages/p.json", "pages/q.json"]),
            [problem("pages/P.json", "pages/p.json")]
        );
        assert_eq!(
            conflicts(&["assets/Img/a.png", "assets/img/b.png", "assets/img/c.png"]),
            [problem("assets/Img", "assets/img")]
        );
        assert_eq!(conflicts(&["assets/a/x.png", "assets/a/y.png"]), Vec::<String>::new());
    }
}
