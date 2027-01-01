mod git;
mod package;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use docbinder_adapters::Adapted;
use docbinder_model::{Docleaf, Git, Manifest, SchemaVersion};

use crate::content::{self, CONFIG, Index};
use crate::problem::Problem;
pub(crate) use package::Package;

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
    let content = content::read_sources(root, &docleaf, problems);
    if git.is_some() {
        warn_about_ignored_files(root, &content.files, problems);
    }
    let mut tools = content.tools.clone();
    tools.insert("docs".to_owned(), env!("CARGO_PKG_VERSION").to_owned());
    let assembled = assemble(&docleaf, content, problems);
    let package = (!problems.iter().any(Problem::is_error)).then_some(assembled);
    let checkout = git?;
    if checkout.has_changes {
        problems.push(
            Problem::warning("the docleaf has changes that are not committed")
                .help("docs publish will refuse this package"),
        );
    }
    let mut package = package?;
    package.add_json("manifest.json", &manifest(&docleaf, checkout.git, tools, &package));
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
    content::parse_config(&text)
}

pub(crate) fn assemble(
    docleaf: &Docleaf,
    content: Adapted,
    problems: &mut Vec<Problem>,
) -> Package {
    let Index { xref, symbols, links } = content::index(docleaf, &content, problems);
    let mut package = Package::default();
    package.add_json("nav.json", &content.nav);
    package.add_json("symbols.json", &symbols);
    package.add_json("xref.json", &xref);
    package.add_json("links.json", &links);
    for page in &content.pages {
        package.add_json(&content::page_file(&page.id), page);
        package.add(format!("html/{}.html", page.id), docbinder_render::html(page).into_bytes());
        package.add(format!("md/{}.md", page.id), docbinder_render::markdown(page).into_bytes());
    }
    for asset in content.assets {
        package.add(content::asset_file(&asset.path), asset.contents);
    }
    package
}

pub(crate) fn manifest(
    docleaf: &Docleaf,
    git: Git,
    tools: BTreeMap<String, String>,
    package: &Package,
) -> Manifest {
    Manifest {
        schema: SchemaVersion,
        id: docleaf.id.clone(),
        version: docleaf.version.clone(),
        title: docleaf.title.clone(),
        owner: docleaf.owner.clone(),
        primary_docspace: docleaf.primary_docspace.clone(),
        chip: docleaf.chip().cloned(),
        git,
        tools,
        files: package.hashes(),
    }
}
