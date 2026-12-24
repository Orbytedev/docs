mod outline;
mod run;
mod symbol;
mod text;
mod xml;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use suds_model::{Block, Id, Inline, Nav, Page, SchemaVersion, SourcePos};

use crate::files::{self, FileError};
use crate::{Adapted, Diagnostic};
use outline::{Anchors, Settings};
use run::Failure;
use text::Reader;
use xml::Compounds;

pub(crate) fn read(
    root: &Path,
    docleaf: &Id,
    source: &suds_model::Source,
    page_prefix: Option<&Id>,
) -> Adapted {
    let mut adapted = Adapted {
        pages: Vec::new(),
        nav: Nav { schema: SchemaVersion, items: Vec::new() },
        assets: Vec::new(),
        files: BTreeSet::new(),
        tools: BTreeMap::new(),
        complete: true,
        diagnostics: Vec::new(),
    };
    let leaf = Leaf { root, docleaf, page_prefix, chip: source.chip.as_ref() };
    if let Err(failure) = leaf.read(&source.path, &mut adapted) {
        let mut error = Diagnostic::error(start_of(&source.path), failure.message);
        error.suggestion = failure.suggestion.map(str::to_owned);
        adapted.diagnostics.push(error);
        adapted.complete = false;
    }
    adapted
        .diagnostics
        .sort_by(|a, b| (&a.source.file, a.source.line).cmp(&(&b.source.file, b.source.line)));
    adapted
}

fn start_of(file: &str) -> SourcePos {
    SourcePos { file: file.to_owned(), line: 1 }
}

struct Leaf<'a> {
    root: &'a Path,
    docleaf: &'a Id,
    page_prefix: Option<&'a Id>,
    chip: Option<&'a Id>,
}

impl Leaf<'_> {
    fn read(&self, source_path: &str, adapted: &mut Adapted) -> Result<(), Failure> {
        let cannot_read = |error: FileError| Failure::new(error.to_string());
        let doxyfile = files::join("", source_path)
            .filter(|_| !source_path.starts_with('/'))
            .ok_or_else(|| cannot_read(FileError::Outside))?;
        let found = files::locate_exact_name(self.root, &doxyfile).map_err(cannot_read)?;
        if found.is_dir() {
            return Err(Failure::new("the source of type doxygen must be a Doxyfile"));
        }
        let config = files::read(self.root, &doxyfile).map_err(cannot_read)?;
        adapted.files.insert(doxyfile.clone());

        let version = run::version()?;
        adapted.tools.insert(run::PROGRAM.to_owned(), version);
        let root = fs::canonicalize(self.root).map_err(|error| cannot_read(error.into()))?;
        let directory = files::parent(&doxyfile);
        let output = run::run(&root, &root.join(directory), &config)?;

        let texts = xml::load(&output.path())?;
        let documents = texts.iter().map(|text| xml::parse(text)).collect::<Result<Vec<_>, _>>()?;
        let compounds = Compounds::new(&documents);
        for file in compounds.input_files() {
            if Path::new(file).is_absolute() {
                let message = format!("Doxygen reads {file}, which is outside the docleaf");
                return Err(Failure::new(message));
            }
            adapted.files.insert(file.to_owned());
        }
        let settings = Settings {
            root: &root,
            directory,
            doxyfile: start_of(&doxyfile),
            page_prefix: self.page_prefix,
        };
        let outline = outline::read(&compounds, &settings);
        adapted.complete = outline.is_complete;
        adapted.diagnostics = outline.diagnostics;
        if outline.pages.is_empty() && adapted.complete {
            return Err(Failure::new("Doxygen found no documented groups, headers or pages"));
        }
        adapted.nav.items = outline::menu(&compounds, &outline.pages);
        let anchors = Anchors::new(&outline.pages);
        let mut reader = Reader::new(self.docleaf, &anchors, settings.doxyfile);
        adapted.pages = outline.pages.iter().map(|page| self.page(page, &mut reader)).collect();
        adapted.complete &= reader.is_complete;
        adapted.diagnostics.extend(reader.diagnostics);
        Ok(())
    }

    fn page<'a>(&self, plan: &outline::Page<'a>, reader: &mut Reader<'a, '_>) -> Page {
        let title = |text: &str| vec![Inline::Text { value: text.to_owned() }];
        let anchor = reader.anchors.title(&plan.id);
        let mut content = vec![Block::Heading { level: 1, anchor, children: title(&plan.title) }];
        reader.start(&plan.place, 1);
        for description in outline::descriptions(plan.node) {
            content.extend(reader.blocks(description));
        }
        for (index, section) in plan.sections.iter().enumerate() {
            if let Some(text) = &section.title {
                let anchor = reader.anchors.section(&plan.id, index);
                content.push(Block::Heading { level: 2, anchor, children: title(text) });
            }
            if let Some(description) = section.description {
                reader.start(&plan.place, 2);
                content.extend(reader.blocks(description));
            }
            for symbol in &section.symbols {
                content.push(symbol::block(symbol, self.chip, reader));
            }
        }
        Page {
            schema: SchemaVersion,
            id: plan.id.clone(),
            title: plan.title.clone(),
            description: None,
            content,
        }
    }
}
