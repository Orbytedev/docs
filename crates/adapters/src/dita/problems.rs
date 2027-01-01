use std::collections::BTreeSet;

use docbinder_model::SourcePos;

use super::log::Entry;
use crate::{Diagnostic, Severity};

#[derive(Default)]
pub(super) struct Problems {
    diagnostics: Vec<Diagnostic>,
    only_if_not_logged: Vec<Diagnostic>,
    unreadable_files: Vec<(String, Diagnostic)>,
    reported_files: BTreeSet<String>,
    pub(super) is_incomplete: bool,
}

impl Problems {
    pub(super) fn add(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    pub(super) fn lost_content(&mut self, diagnostic: Diagnostic) {
        self.is_incomplete = true;
        self.add(diagnostic);
    }

    pub(super) fn add_if_not_logged(&mut self, diagnostic: Diagnostic) {
        self.is_incomplete = true;
        self.only_if_not_logged.push(diagnostic);
    }

    pub(super) fn unreadable_file(&mut self, file: &str, diagnostic: Diagnostic) {
        self.is_incomplete = true;
        self.unreadable_files.push((file.to_owned(), diagnostic));
    }

    pub(super) fn missing_file(&mut self, file: &str, diagnostic: Diagnostic) {
        self.reported_files.insert(file.to_owned());
        self.add(diagnostic);
    }

    pub(super) fn finish(mut self, log: Vec<Entry>) -> Vec<Diagnostic> {
        let is_logged = |place: &SourcePos| {
            let mut errors = log.iter().filter(|entry| is_error(&entry.diagnostic));
            errors.any(|entry| entry.diagnostic.source == *place)
        };
        let not_logged = self.only_if_not_logged.into_iter();
        self.diagnostics.extend(not_logged.filter(|problem| !is_logged(&problem.source)));
        let place = |problem: &Diagnostic| (problem.source.file.clone(), problem.source.line);
        let mut covered: BTreeSet<_> =
            self.unreadable_files.iter().map(|(_, problem)| place(problem)).collect();
        for (file, problem) in self.unreadable_files {
            let logged = log.iter().map(|entry| &entry.diagnostic);
            let mut errors = logged.chain(&self.diagnostics).filter(|problem| is_error(problem));
            if errors.all(|problem| problem.source.file != file) {
                self.diagnostics.push(problem);
            }
        }
        covered.extend(self.diagnostics.iter().filter(|problem| is_error(problem)).map(place));
        for Entry { diagnostic, missing_key } in log {
            let is_repeated = covered.contains(&place(&diagnostic))
                || self.reported_files.iter().any(|file| names_file(&diagnostic.message, file));
            if missing_key.is_some() || !is_repeated {
                self.diagnostics.push(diagnostic);
            }
        }
        let mut unique: Vec<Diagnostic> = Vec::new();
        for diagnostic in self.diagnostics {
            if !unique.contains(&diagnostic) {
                unique.push(diagnostic);
            }
        }
        unique
    }
}

fn names_file(message: &str, file: &str) -> bool {
    let is_in_name = |c: char| c.is_alphanumeric() || "/_-%".contains(c);
    !file.is_empty()
        && message.match_indices(file).any(|(start, _)| {
            let after = &message[start + file.len()..];
            !message[..start].ends_with(|c| is_in_name(c) || c == '.')
                && !after.starts_with(is_in_name)
                && !after.strip_prefix('.').is_some_and(|rest| rest.starts_with(is_in_name))
        })
}

pub(super) fn is_error(diagnostic: &Diagnostic) -> bool {
    diagnostic.severity == Severity::Error
}

pub(super) fn missing_key(source: SourcePos, key: &str) -> Diagnostic {
    Diagnostic::error(source, format!("key {key:?} is not defined")).suggest(format!(
        "define it in the map, such as <keydef keys=\"{key}\" href=\"leaf://...\" scope=\"external\" format=\"html\"/>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reported_file_hides_only_the_log_lines_about_that_file() {
        let error = |line, message: &str| {
            Diagnostic::error(SourcePos { file: "guide.ditamap".to_owned(), line }, message)
        };
        let messages = [
            "Check 'a.dita'.",
            "file:a.dita is empty",
            "cannot read a.dita",
            "cannot read data.dita",
            "cannot read sub/a.dita",
            "cannot read a.dita.bak",
        ];
        let log = (2..)
            .zip(messages)
            .map(|(line, message)| Entry { diagnostic: error(line, message), missing_key: None });
        let mut problems = Problems::default();
        problems.missing_file("a.dita", error(1, "topic a.dita does not exist"));
        let shown = problems.finish(log.collect());
        let shown: Vec<_> = shown.iter().map(|problem| problem.message.as_str()).collect();
        assert_eq!(shown, [&["topic a.dita does not exist"], &messages[3..]].concat());
    }

    #[test]
    fn a_file_without_a_name_hides_nothing() {
        assert!(!names_file("Check 'b.dita'", ""));
    }
}
