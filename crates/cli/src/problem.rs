use std::fmt;

use docbinder_adapters::{Diagnostic, Severity};
use docbinder_model::SourcePos;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    severity: Severity,
    message: String,
    place: Option<Place>,
    help: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    file: String,
    line: Option<u32>,
}

impl Problem {
    pub(crate) fn error(message: impl Into<String>) -> Self {
        Self { severity: Severity::Error, message: message.into(), place: None, help: None }
    }

    pub(crate) fn warning(message: impl Into<String>) -> Self {
        Self { severity: Severity::Warning, ..Self::error(message) }
    }

    pub(crate) fn at(self, file: impl Into<String>) -> Self {
        Self { place: Some(Place { file: file.into(), line: None }), ..self }
    }

    pub(crate) fn at_source(self, source: SourcePos) -> Self {
        Self { place: Some(Place { file: source.file, line: Some(source.line) }), ..self }
    }

    pub(crate) fn in_directory(mut self, dir: &str) -> Self {
        if let Some(place) = &mut self.place {
            place.file = path_in(dir, &place.file);
        }
        self
    }

    pub(crate) fn help(self, help: impl Into<String>) -> Self {
        Self { help: Some(help.into()), ..self }
    }

    pub(crate) fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    pub(crate) fn sort_by_place(problems: &mut [Self]) {
        problems.sort_by(|a, b| a.place.cmp(&b.place));
    }
}

pub(crate) fn path_in(dir: &str, path: &str) -> String {
    match (dir, path) {
        ("", _) => path.to_owned(),
        (_, "") => dir.to_owned(),
        _ => format!("{}/{path}", dir.trim_end_matches('/')),
    }
}

impl From<Diagnostic> for Problem {
    fn from(diagnostic: Diagnostic) -> Self {
        let problem = Self {
            severity: diagnostic.severity,
            message: diagnostic.message,
            place: None,
            help: diagnostic.suggestion,
        };
        problem.at_source(diagnostic.source)
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        write!(f, "{severity}: {}", self.message)?;
        if let Some(place) = &self.place {
            write!(f, "\n  --> {}", place.file)?;
            if let Some(line) = place.line {
                write!(f, ":{line}")?;
            }
        }
        if let Some(help) = &self.help {
            write!(f, "\n  help: {help}")?;
        }
        Ok(())
    }
}
