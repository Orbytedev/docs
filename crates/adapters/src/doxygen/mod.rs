mod config;
mod inclusion;
mod outline;
mod run;
mod symbol;
mod tag;
mod text;
mod warnings;
mod xml;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use docbinder_model::{Block, Docleaf, Inline, Nav, Page, SchemaVersion, SourcePos};

use crate::files::{self, FileError};
use crate::{Adapted, Asset, Diagnostic};
use inclusion::Search;
use outline::{Anchors, Settings};
use run::Failure;
use tag::TagFile;
use text::Reader;
use xml::{Compounds, element};

pub(crate) fn read(root: &Path, docleaf: &Docleaf, source: &docbinder_model::Source) -> Adapted {
    let mut adapted = Adapted {
        pages: Vec::new(),
        nav: Nav { schema: SchemaVersion, items: Vec::new() },
        assets: Vec::new(),
        files: BTreeSet::new(),
        tools: BTreeMap::new(),
        complete: true,
        tool_unavailable: false,
        diagnostics: Vec::new(),
    };
    let leaf = Leaf { root, docleaf, source };
    if let Err(failure) = leaf.read(&mut adapted) {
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
    docleaf: &'a Docleaf,
    source: &'a docbinder_model::Source,
}

impl Leaf<'_> {
    fn read(&self, adapted: &mut Adapted) -> Result<(), Failure> {
        let source_path = &self.source.path;
        let page_prefix = self.docleaf.page_prefix(self.source);
        let cannot_read = |error: FileError| Failure::new(error.to_string());
        let doxyfile = files::join("", source_path)
            .filter(|_| !source_path.starts_with('/'))
            .ok_or_else(|| cannot_read(FileError::Outside))?;
        let found = files::locate_exact_name(self.root, &doxyfile).map_err(cannot_read)?;
        if found.is_dir() {
            return Err(Failure::new("the source of type doxygen must be a Doxyfile"));
        }

        let version = run::version().inspect_err(|_| adapted.tool_unavailable = true)?;
        adapted.tools.insert(run::PROGRAM.to_owned(), version);
        let root = fs::canonicalize(self.root).map_err(|error| cannot_read(error.into()))?;
        let config = config::read(&root, &doxyfile)?;
        adapted.files.extend(config.files);
        let directory = files::parent(&doxyfile);
        let working_directory = root.join(directory);
        let given = run::settings(&working_directory, &config.text)?;
        given.check_directories(&root, &working_directory)?;
        let doxyfile = start_of(&doxyfile);
        for name in given.ignored() {
            let message = format!("{name} is ignored, because it makes Doxygen run a program");
            adapted.diagnostics.push(Diagnostic::warning(doxyfile.clone(), message));
        }
        let tags = tag::read_all(&root, directory, &given)?;
        let run = |tags: &[TagFile]| run::run(&root, &working_directory, &config.text, tags);
        let own_names = if tags.is_empty() {
            BTreeSet::new()
        } else {
            let texts = xml::load(&run(&[])?.xml())?;
            tag::names_in(&Compounds::new(&xml::parse_all(&texts)?))
        };
        let tags: Vec<_> = tags.into_iter().map(|tag| tag.without(&own_names)).collect();
        adapted.files.extend(tags.iter().map(|tag| tag.path.clone()));
        let output = run(&tags)?;

        let texts = xml::load(&output.xml())?;
        let documents = xml::parse_all(&texts)?;
        let compounds = Compounds::new(&documents);
        for file in compounds.input_files() {
            let is_outside = matches!(files::locate(&root, file), Err(FileError::Outside));
            if is_outside || Path::new(file).is_absolute() {
                let message = format!("Doxygen reads {file}, which is outside the docleaf");
                return Err(Failure::new(message));
            }
            adapted.files.insert(file.to_owned());
        }
        let search = Search {
            root: &root,
            directory: &working_directory,
            settings: &given,
            doxyfile: &doxyfile,
        };
        let included = search.run(&output.log, compounds.input_files())?;
        adapted.files.extend(included.files);
        if !included.outside.is_empty() {
            adapted.diagnostics.extend(included.outside);
            adapted.complete = false;
            return Ok(());
        }
        adapted.diagnostics.extend(warnings::read(&output.warnings, &root, &doxyfile));
        let settings = Settings { root: &root, directory, doxyfile, page_prefix };
        let outline = outline::read(&compounds, &settings);
        adapted.complete = outline.is_complete;
        adapted.diagnostics.extend(outline.diagnostics);
        if outline.pages.is_empty() && adapted.complete {
            return Err(Failure::new("Doxygen found no documented groups, headers or pages"));
        }
        adapted.nav.items = outline::menu(&compounds, &outline.pages);
        let anchors = Anchors::new(&outline.pages);
        let contents = tag::write(self.docleaf, self.source, &outline.pages, &anchors, directory);
        let chip = page_prefix.map(|chip| format!(".{chip}")).unwrap_or_default();
        let path = format!("{}{chip}.tag", settings.doxyfile.file);
        adapted.assets.push(Asset { path, contents });
        let mut reader = Reader::new(&self.docleaf.id, &anchors, &tags, settings.doxyfile);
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
        element(plan.node, "title").into_iter().for_each(|title| reader.check_title(title));
        for description in outline::descriptions(plan.node) {
            content.extend(reader.blocks(description));
        }
        for (index, section) in plan.sections.iter().enumerate() {
            if let Some(text) = &section.title {
                section.header.into_iter().for_each(|title| reader.check_title(title));
                let anchor = reader.anchors.section(&plan.id, index);
                content.push(Block::Heading { level: 2, anchor, children: title(text) });
            }
            if let Some(description) = section.description {
                reader.start(&plan.place, 2);
                content.extend(reader.blocks(description));
            }
            for symbol in &section.symbols {
                content.push(symbol::block(symbol, self.source.chip.as_ref(), reader));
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
