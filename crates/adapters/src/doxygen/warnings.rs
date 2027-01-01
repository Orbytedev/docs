use std::path::Path;

use docbinder_model::SourcePos;

use crate::Diagnostic;

pub(super) const FORMAT: &str = "docbinder-doxygen|$file|$line|$text";

const PREFIX: &str = "docbinder-doxygen|";

const LOST_CONTENT: &[&str] = &[
    "@copybrief",
    "@copydetails",
    "@copydoc",
    "\\copybrief",
    "\\copydetails",
    "\\copydoc",
    "Check your EXAMPLE_PATH",
    "block marked with",
    "could not be resolved",
    "unable to resolve",
];

pub(super) fn read(text: &str, root: &Path, doxyfile: &SourcePos) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for line in text.lines() {
        let Some(diagnostic) = read_line(line, root, doxyfile) else { continue };
        if !found.contains(&diagnostic) {
            found.push(diagnostic);
        }
    }
    found
}

fn read_line(line: &str, root: &Path, doxyfile: &SourcePos) -> Option<Diagnostic> {
    let mut parts = line.strip_prefix(PREFIX)?.splitn(3, '|');
    let (file, line, text) = (parts.next()?, parts.next()?, parts.next()?);
    let path = Path::new(file);
    let file = path.strip_prefix(root).ok().or_else(|| path.is_relative().then_some(path));
    let place = match file.filter(|file| root.join(file).is_file()).and_then(Path::to_str) {
        Some(file) => SourcePos { file: file.to_owned(), line: line.parse().unwrap_or(1).max(1) },
        None => doxyfile.clone(),
    };
    let message = text
        .trim_start_matches("warning: ")
        .trim_start_matches("error: ")
        .replace(&format!("{}/", root.display()), "");
    for command in ["leaf", "space"] {
        if message.starts_with(&format!("Found unexpanded alias '@{command}'"))
            || message.starts_with(&format!("Found unexpanded alias '\\{command}'"))
        {
            let message =
                format!("@{command} needs an address and a text: @{command}{{address,text}}");
            return Some(
                Diagnostic::error(place, message).suggest("write a comma in the text as \\,"),
            );
        }
    }
    let is_lost = LOST_CONTENT.iter().any(|part| message.contains(part));
    Some(if is_lost {
        Diagnostic::error(place, message)
    } else {
        Diagnostic::warning(place, message)
    })
}
