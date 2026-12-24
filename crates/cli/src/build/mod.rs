mod git;
mod index;
mod package;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use suds_adapters::{Adapted, adapt};
use suds_model::{Docleaf, Git, Manifest, Nav, PageId, SchemaVersion, apply_aliases};

use crate::problem::Problem;
use package::Package;

const CONFIG: &str = "docleaf.yaml";

pub(crate) fn run(root: &Path, out: &Path) -> ExitCode {
    let mut problems = Vec::new();
    let built = build(root, out, &mut problems);
    for problem in &problems {
        eprintln!("{problem}");
    }
    match built {
        Some((docleaf, path)) => {
            println!("Built {} {} in {}", docleaf.id, docleaf.version, path.display());
            ExitCode::SUCCESS
        }
        None => ExitCode::FAILURE,
    }
}

fn build(root: &Path, out: &Path, problems: &mut Vec<Problem>) -> Option<(Docleaf, PathBuf)> {
    let docleaf = keep(read_config(root), problems)?;
    let target = out.join(docleaf.id.as_str()).join(docleaf.version.as_str());
    let git = keep(git::read(root, out), problems);
    let content = read_sources(root, &docleaf, problems);
    if git.is_some() {
        warn_about_ignored_files(root, &content.files, problems);
    }
    let package = assemble(&docleaf, content, problems);
    let checkout = git?;
    if checkout.has_changes {
        problems.push(
            Problem::warning("the docleaf has changes that are not committed")
                .help("docs publish will refuse this package"),
        );
    }
    let mut package = package?;
    package.add_json("manifest.json", &manifest(&docleaf, checkout.git, &package));
    keep(package.write(out, &target), problems)?;
    Some((docleaf, target))
}

fn keep<T>(result: Result<T, Problem>, problems: &mut Vec<Problem>) -> Option<T> {
    result.map_err(|problem| problems.push(problem)).ok()
}

fn warn_about_ignored_files(root: &Path, files: &BTreeSet<String>, problems: &mut Vec<Problem>) {
    let Some(ignored) = keep(git::ignored_files(root), problems) else { return };
    for file in files {
        let real = git::path_inside(root, &root.join(file)).filter(|real| real != file);
        let problem = if ignored.contains(file) {
            Problem::warning("git ignores this file, but it is in the package")
                .help("commit it with git add --force, or remove it")
        } else if let Some(real) = real.filter(|real| ignored.contains(real)) {
            let message = format!("git ignores {real}, but this link puts it in the package");
            Problem::warning(message)
                .help(format!("commit {real} with git add --force, or remove the link"))
        } else {
            continue;
        };
        problems.push(problem.at(file));
    }
}

fn read_config(root: &Path) -> Result<Docleaf, Problem> {
    let text = fs::read_to_string(root.join(CONFIG)).map_err(|error| {
        Problem::error(format!("cannot read {CONFIG}: {error}"))
            .help(format!("run docs build on a directory that has a {CONFIG}"))
    })?;
    let docleaf =
        Docleaf::from_yaml(&text).map_err(|error| Problem::error(error.to_string()).at(CONFIG))?;
    if docleaf.sources.is_empty() {
        return Err(Problem::error("the docleaf has no sources").at(CONFIG));
    }
    Ok(docleaf)
}

fn read_sources(root: &Path, docleaf: &Docleaf, problems: &mut Vec<Problem>) -> Adapted {
    let mut all = Adapted {
        pages: Vec::new(),
        nav: Nav { schema: SchemaVersion, items: Vec::new() },
        assets: Vec::new(),
        files: BTreeSet::from([CONFIG.to_owned()]),
        diagnostics: Vec::new(),
    };
    let mut origins: BTreeMap<PageId, &str> = BTreeMap::new();
    for source in &docleaf.sources {
        let read = adapt(root, &docleaf.id, source, docleaf.page_prefix(source));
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
    }
    all
}

fn assemble(docleaf: &Docleaf, content: Adapted, problems: &mut Vec<Problem>) -> Option<Package> {
    let index::Index { mut xref, symbols, links } = index::read(docleaf, &content.pages);
    if let Err(errors) = apply_aliases(&docleaf.aliases, &mut xref.pages) {
        problems.extend(errors.iter().map(|e| Problem::error(e.to_string()).at(CONFIG)));
    }

    let mut package = Package::default();
    package.add_json("nav.json", &content.nav);
    package.add_json("symbols.json", &symbols);
    package.add_json("xref.json", &xref);
    package.add_json("links.json", &links);
    for page in &content.pages {
        package.add_json(&format!("pages/{}.json", page.id), page);
    }
    for asset in content.assets {
        package.add(format!("assets/{}", asset.path), asset.contents);
    }
    problems.extend(package::case_conflicts(package.names()));
    (!problems.iter().any(Problem::is_error)).then_some(package)
}

fn manifest(docleaf: &Docleaf, git: Git, package: &Package) -> Manifest {
    Manifest {
        schema: SchemaVersion,
        id: docleaf.id.clone(),
        version: docleaf.version.clone(),
        title: docleaf.title.clone(),
        owner: docleaf.owner.clone(),
        primary_docspace: docleaf.primary_docspace.clone(),
        chip: docleaf.chip().cloned(),
        git,
        tools: BTreeMap::from([("docs".to_owned(), env!("CARGO_PKG_VERSION").to_owned())]),
        files: package.hashes(),
    }
}
