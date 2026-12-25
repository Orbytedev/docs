//! Source adapters: turn Markdown, Doxygen XML and DITA into pages.

mod address;
mod doxygen;
mod files;
mod html;
mod markdown;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use suds_model::{Id, Nav, Page, SchemaVersion, Source, SourceKind, SourcePos};

const MAX_DEPTH: usize = 52;

/// Everything read from one source of a docleaf.
///
/// Problems never stop the reading, so that one run reports all of them. The
/// caller must refuse to use the pages when a diagnostic is an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adapted {
    pub pages: Vec<Page>,
    pub nav: Nav,
    pub assets: Vec<Asset>,
    /// Every file that was read, as a path in the docleaf.
    pub files: BTreeSet<String>,
    /// Version of each program that was run, by name.
    pub tools: BTreeMap<String, String>,
    /// Whether all content was read. When `false`, a page or anchor that is not in
    /// `pages` may still exist in the source.
    pub complete: bool,
    pub diagnostics: Vec<Diagnostic>,
}

/// A file in the package that is not a page: one that pages show, or the tag
/// file that other docleafs use in the `TAGFILES` of Doxygen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// Path under `assets/`: the path of the file in the docleaf, or of
    /// the Doxyfile followed by `.tag`.
    pub path: String,
    pub contents: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub source: SourcePos,
    pub message: String,
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Diagnostic {
    pub(crate) fn error(source: SourcePos, message: impl Into<String>) -> Self {
        Self { severity: Severity::Error, source, message: message.into(), suggestion: None }
    }

    pub(crate) fn warning(source: SourcePos, message: impl Into<String>) -> Self {
        Self { severity: Severity::Warning, ..Self::error(source, message) }
    }

    pub(crate) fn suggest(self, suggestion: impl Into<String>) -> Self {
        Self { suggestion: Some(suggestion.into()), ..self }
    }
}

/// Reads one source of the docleaf in the directory `root`.
///
/// `page_prefix` goes before every page ID of the source, and before the pages
/// of its relative links. Get it from [`suds_model::Docleaf::page_prefix`].
pub fn adapt(root: &Path, docleaf: &Id, source: &Source, page_prefix: Option<&Id>) -> Adapted {
    match source.kind {
        SourceKind::Markdown => markdown::read(root, docleaf, &source.path, page_prefix),
        SourceKind::Doxygen => doxygen::read(root, docleaf, source, page_prefix),
        SourceKind::Dita => not_implemented(source, "dita"),
    }
}

fn not_implemented(source: &Source, kind: &str) -> Adapted {
    let place = SourcePos { file: source.path.clone(), line: 1 };
    Adapted {
        pages: Vec::new(),
        nav: Nav { schema: SchemaVersion, items: Vec::new() },
        assets: Vec::new(),
        files: BTreeSet::new(),
        tools: BTreeMap::new(),
        complete: false,
        diagnostics: vec![Diagnostic::error(
            place,
            format!("sources of type {kind} are not implemented yet"),
        )],
    }
}
