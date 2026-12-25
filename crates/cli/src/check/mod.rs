mod links;
mod workspace;

use std::path::Path;
use std::process::ExitCode;

use crate::problem::Problem;
use workspace::Workspace;

const WRONG_ARGUMENTS: u8 = 2;

pub(crate) fn run(root: &Path, path: Option<&Path>) -> ExitCode {
    let report = match read(root, path) {
        Ok(report) => report,
        Err(problem) => {
            eprintln!("{problem}");
            return ExitCode::from(WRONG_ARGUMENTS);
        }
    };
    for problem in &report.problems {
        eprintln!("{problem}");
    }
    let errors = report.problems.iter().filter(|problem| problem.is_error()).count();
    println!(
        "Checked {}: {}, {}",
        count(report.docleafs, "docleaf"),
        count(errors, "error"),
        count(report.problems.len() - errors, "warning")
    );
    if errors == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn count(number: usize, noun: &str) -> String {
    let plural = if number == 1 { "" } else { "s" };
    format!("{number} {noun}{plural}")
}

struct Report {
    docleafs: usize,
    problems: Vec<Problem>,
}

fn read(root: &Path, path: Option<&Path>) -> Result<Report, Problem> {
    let path = path.unwrap_or(root);
    let cannot_read =
        |path: &Path, error| Problem::error(format!("cannot read {}: {error}", path.display()));
    let workspace = Workspace::read(root).map_err(|error| cannot_read(root, error))?;
    let real_path = path.canonicalize().map_err(|error| cannot_read(path, error))?;
    let is_inside = root.canonicalize().is_ok_and(|root| real_path.starts_with(root));
    if !is_inside {
        let message = format!("{} is not inside the root {}", path.display(), root.display());
        return Err(Problem::error(message).help("use --root to choose a directory that holds it"));
    }
    if !workspace.has_config_in(&real_path) {
        let message = format!("{} has no docleaf.yaml or docspace.yaml", path.display());
        return Err(Problem::error(message));
    }
    Ok(check(workspace, &real_path))
}

fn check(workspace: Workspace, path: &Path) -> Report {
    let readings = workspace.readings_in(path);
    let mut problems = workspace.problems.clone();
    for (index, docspaces) in &readings {
        let docleaf = &workspace.docleafs[*index];
        let mut found = docleaf.content().problems.clone();
        found.extend(workspace.check_primary_docspace(docleaf));
        found.extend(links::check(&workspace, docleaf, docspaces));
        Problem::sort_by_place(&mut found);
        found.dedup();
        problems.extend(found.into_iter().map(|problem| problem.in_directory(&docleaf.shown_dir)));
    }
    Report { docleafs: readings.len(), problems }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use suds_link::Contents;
    use suds_model::{Id, Nav, NavPage, SchemaVersion, Xref};

    use super::workspace::Content;
    use super::*;

    fn check_example(path: &str) -> Vec<String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let root: PathBuf = root.canonicalize().unwrap();
        let mut workspace = Workspace::read(&root).unwrap();
        let xref: Xref =
            serde_json::from_str(include_str!("../../tests/xref/mesh-guide.json")).unwrap();
        use_sample(&mut workspace, xref);
        let report = check(workspace, &root.join(path));
        assert_eq!(report.docleafs, 1);
        let shown_root = format!("{}/", root.display());
        report.problems.iter().map(|p| p.to_string().replace(&shown_root, "")).collect()
    }

    fn use_sample(workspace: &mut Workspace, xref: Xref) {
        let id: &Id = &xref.id;
        let docleaf = workspace.docleaf(id).unwrap();
        let first = &xref.pages[0];
        let item =
            NavPage { page: first.id.clone(), title: first.title.clone(), children: Vec::new() };
        let nav = Nav { schema: SchemaVersion, items: vec![item] };
        workspace.docleafs[docleaf].set_content(Content {
            contents: Contents::new(xref, &nav),
            links: Vec::new(),
            is_complete: true,
            problems: Vec::new(),
        });
    }

    #[test]
    fn the_shared_docleaf_has_no_broken_links_in_any_docspace() {
        assert_eq!(check_example("docleafs/bootloader-guide"), Vec::<String>::new());
    }

    #[test]
    fn the_api_example_has_no_broken_links() {
        assert_eq!(check_example("docleafs/zigbee-api"), Vec::<String>::new());
    }

    #[test]
    fn broken_link_in_a_header_is_reported() {
        assert_eq!(
            check_example("broken/doxygen"),
            [
                "error: unable to resolve reference to 'example_missing' for \\ref command\n  --> broken/doxygen/broken.h:3",
                "error: page \"09-missing\" does not exist in leaf://bootloader-guide\n  --> broken/doxygen/broken.h:4"
            ]
        );
    }

    #[test]
    fn every_broken_markdown_link_is_reported() {
        let place = |line: u32| format!("\n  --> broken/markdown/docs/index.md:{line}");
        assert_eq!(
            check_example("broken/markdown"),
            [
                format!(
                    "error: page \"missing\" does not exist in leaf://broken-markdown{}",
                    place(3)
                ),
                format!(
                    "error: anchor \"heeder\" does not exist in leaf://bootloader-guide/02-format{}\n  help: did you mean \"header\"?",
                    place(4)
                ),
                format!(
                    "error: docleaf \"bootloader-gide\" is not in the docspace being read, in its uses or in a primary docspace{}\n  help: did you mean \"bootloader-guide\"?",
                    place(5)
                ),
                format!(
                    "error: docspace \"zigbe\" does not exist{}\n  help: did you mean \"zigbee\"?",
                    place(6)
                ),
                format!(
                    "error: docspace \"zigbee\" has no version 1.0.0{}\n  help: it has 9.1.0",
                    place(7)
                ),
                format!(
                    "error: symbol \"example_network_strat\" does not exist in leaf://zigbee-api{}\n  help: did you mean \"example_network_start\"?",
                    place(8)
                ),
                format!(
                    "error: \"leaf:bootloader-guide\": write leaf:// with two slashes{}",
                    place(9)
                ),
                format!(
                    "warning: the link always opens docs.silabs.com, whatever docspace is being read{}\n  help: use leaf://bootloader-guide/02-format",
                    place(10)
                ),
            ]
        );
    }
}
