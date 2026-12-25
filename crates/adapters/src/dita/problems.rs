use std::collections::BTreeSet;

use suds_model::SourcePos;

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
                || self.reported_files.iter().any(|file| diagnostic.message.contains(file));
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

pub(super) fn is_error(diagnostic: &Diagnostic) -> bool {
    diagnostic.severity == Severity::Error
}

pub(super) fn missing_key(source: SourcePos, key: &str) -> Diagnostic {
    Diagnostic::error(source, format!("key {key:?} is not defined")).suggest(format!(
        "define it in the map, such as <keydef keys=\"{key}\" href=\"leaf://...\" scope=\"external\" format=\"html\"/>"
    ))
}
