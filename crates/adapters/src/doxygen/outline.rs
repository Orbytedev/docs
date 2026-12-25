use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use comrak::Anchorizer;
use suds_model::{Id, NavPage, PageId, SourcePos, SymbolKind};

use super::xml::{
    Compound, Compounds, Node, element, elements, is_documented, is_generated_name, place, plain,
    plain_code,
};
use crate::Diagnostic;

pub(super) const MAIN_PAGE: &str = "indexpage";

const HEADER_EXTENSIONS: &[&str] = &["h", "hh", "hpp", "hxx"];

const COMPOUND_PARTS: &[&str] = &[
    "briefdescription",
    "collaborationgraph",
    "compoundname",
    "detaileddescription",
    "incdepgraph",
    "includedby",
    "includes",
    "innerclass",
    "innergroup",
    "innernamespace",
    "innerpage",
    "invincdepgraph",
    "listofallmembers",
    "location",
    "programlisting",
    "sectiondef",
    "tableofcontents",
    "title",
];

const MEMBER_PARTS: &[&str] = &[
    "argsstring",
    "bitfield",
    "briefdescription",
    "definition",
    "detaileddescription",
    "enumvalue",
    "inbodydescription",
    "initializer",
    "location",
    "name",
    "param",
    "qualifiedname",
    "referencedby",
    "references",
    "type",
];

pub(super) struct Page<'a> {
    pub(super) id: PageId,
    pub(super) title: String,
    pub(super) place: SourcePos,
    pub(super) node: Node<'a>,
    pub(super) sections: Vec<Section<'a>>,
}

impl<'a> Page<'a> {
    pub(super) fn symbols(&self) -> impl Iterator<Item = &Symbol<'a>> {
        self.sections.iter().flat_map(|section| &section.symbols)
    }
}

pub(super) struct Section<'a> {
    pub(super) title: Option<String>,
    pub(super) header: Option<Node<'a>>,
    pub(super) description: Option<Node<'a>>,
    pub(super) symbols: Vec<Symbol<'a>>,
}

pub(super) struct Symbol<'a> {
    pub(super) node: Node<'a>,
    pub(super) kind: SymbolKind,
    pub(super) name: String,
    pub(super) place: SourcePos,
    pub(super) typedefs: Vec<Typedef<'a>>,
}

pub(super) struct Typedef<'a> {
    pub(super) node: Node<'a>,
    pub(super) place: SourcePos,
}

impl<'a> Symbol<'a> {
    pub(super) fn typedefs_with_own_description(&self) -> impl Iterator<Item = &Typedef<'a>> {
        let text = |node| {
            descriptions(node).map(plain).filter(|text| !text.is_empty()).collect::<Vec<_>>()
        };
        self.typedefs.iter().filter(move |typedef| text(typedef.node) != text(self.node))
    }
}

pub(super) struct Settings<'a> {
    pub(super) root: &'a Path,
    pub(super) directory: &'a str,
    pub(super) doxyfile: SourcePos,
    pub(super) page_prefix: Option<&'a Id>,
}

pub(super) struct Outline<'a> {
    pub(super) pages: Vec<Page<'a>>,
    pub(super) diagnostics: Vec<Diagnostic>,
    pub(super) is_complete: bool,
}

pub(super) fn read<'a>(compounds: &'a Compounds<'a>, settings: &Settings) -> Outline<'a> {
    let mut planner = Planner {
        compounds,
        settings,
        commands: Commands::read(settings.root, compounds.input_files()),
        shown: BTreeSet::new(),
        ids: BTreeMap::new(),
        diagnostics: Vec::new(),
        is_complete: true,
    };
    planner.check_kinds();
    let mut written: Vec<_> =
        compounds.of_kind("page").filter(|page| !is_generated_list(page)).collect();
    written.sort_by_key(|page| page.id != MAIN_PAGE);
    let compounds = written.into_iter().chain(compounds.of_kind("group"));
    let compounds = compounds.chain(planner.compounds.of_kind("file").filter(|f| is_header(f)));
    let mut pages: Vec<_> = compounds.filter_map(|compound| planner.page(compound)).collect();
    merge_repeated_typedefs(&mut pages);
    Outline { pages, diagnostics: planner.diagnostics, is_complete: planner.is_complete }
}

fn is_generated_list(page: &Compound) -> bool {
    page.file() == Some(&page.name)
}

fn is_header(file: &Compound) -> bool {
    let extension = file.name.rsplit_once('.').map_or("", |(_, extension)| extension);
    HEADER_EXTENSIONS.iter().any(|known| extension.eq_ignore_ascii_case(known))
}

struct Planner<'a, 's> {
    compounds: &'a Compounds<'a>,
    settings: &'s Settings<'s>,
    commands: Commands,
    shown: BTreeSet<&'a str>,
    ids: BTreeMap<PageId, SourcePos>,
    diagnostics: Vec<Diagnostic>,
    is_complete: bool,
}

impl<'a> Planner<'a, '_> {
    fn check_kinds(&mut self) {
        for compound in &self.compounds.all {
            match compound.kind {
                "file" | "group" | "page" | "struct" | "union" => {}
                "dir" => {
                    if is_documented(compound.node) {
                        let message = format!(
                            "the description of directory \"{}\" is not shown",
                            compound.name
                        );
                        self.diagnostics.push(
                            Diagnostic::warning(self.settings.doxyfile.clone(), message)
                                .suggest("write it in a @page or @mainpage"),
                        );
                    }
                }
                kind => {
                    let place = self.place(compound.node);
                    let message = format!("{kind} \"{}\" is not supported", compound.name);
                    self.error(place, message);
                }
            }
        }
    }

    fn page(&mut self, compound: &'a Compound<'a>) -> Option<Page<'a>> {
        let sections = self.sections(compound.node);
        let symbols = || sections.iter().flat_map(|section| &section.symbols);
        let describes_itself = ["briefdescription", "detaileddescription"]
            .into_iter()
            .filter_map(|name| element(compound.node, name))
            .any(is_documented);
        let has_content = match compound.kind {
            "page" => true,
            "group" => {
                describes_itself
                    || symbols().next().is_some()
                    || element(compound.node, "innergroup").is_some()
            }
            _ => describes_itself || symbols().any(|symbol| is_documented(symbol.node)),
        };
        if !has_content {
            return None;
        }
        let place = self.page_place(compound);
        self.check_parts(compound.node, COMPOUND_PARTS, &place);
        for symbol in symbols() {
            let is_member = symbol.node.has_tag_name("memberdef");
            let parts = if is_member { MEMBER_PARTS } else { COMPOUND_PARTS };
            self.check_parts(symbol.node, parts, &symbol.place);
        }
        let id = match PageId::new(self.page_name(compound)) {
            Ok(id) => id,
            Err(error) => {
                self.error(place, error.to_string());
                return None;
            }
        };
        if let Some(first) = self.ids.get(&id) {
            let message =
                format!("page \"{id}\" is already made from {}:{}", first.file, first.line);
            self.error(place, message);
            return None;
        }
        self.ids.insert(id.clone(), place.clone());
        Some(Page { id, title: compound.title(), place, node: compound.node, sections })
    }

    fn page_name(&self, compound: &Compound) -> String {
        let name = match compound.file() {
            Some(file) if compound.kind == "file" => {
                let directory = format!("{}/", self.settings.directory);
                file.strip_prefix(&directory).unwrap_or(file)
            }
            _ => &compound.name,
        };
        let name: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || "/._-".contains(c) { c } else { '-' })
            .collect();
        match self.settings.page_prefix {
            Some(prefix) => format!("{prefix}/{name}"),
            None => name,
        }
    }

    fn page_place(&self, compound: &Compound) -> SourcePos {
        self.commands
            .find(compound)
            .or_else(|| place(compound.node))
            .unwrap_or_else(|| self.settings.doxyfile.clone())
    }

    fn sections(&mut self, compound: Node<'a>) -> Vec<Section<'a>> {
        let mut structs = Vec::new();
        self.structs(compound, &mut structs);
        let mut sections = Vec::new();
        if !structs.is_empty() {
            let title = Some("Data structures".to_owned());
            sections.push(Section { title, header: None, description: None, symbols: structs });
        }
        for section in elements(compound, "sectiondef") {
            let title = match section.attribute("kind").unwrap_or_default() {
                "define" => Some("Macros".to_owned()),
                "enum" => Some("Enumerations".to_owned()),
                "func" => Some("Functions".to_owned()),
                "typedef" => Some("Typedefs".to_owned()),
                "var" => Some("Variables".to_owned()),
                _ => element(section, "header").map(plain).filter(|title| !title.is_empty()),
            };
            let mut symbols = Vec::new();
            for member in elements(section, "memberdef") {
                symbols.extend(self.member(member));
            }
            let description = element(section, "description");
            if !symbols.is_empty() || description.is_some() {
                let header = element(section, "header");
                sections.push(Section { title, header, description, symbols });
            }
        }
        sections
    }

    fn structs(&mut self, parent: Node<'a>, found: &mut Vec<Symbol<'a>>) {
        for inner in elements(parent, "innerclass") {
            let compound = inner.attribute("refid").and_then(|id| self.compounds.get(id));
            let Some(compound) = compound else { continue };
            let kind = match compound.kind {
                "struct" => SymbolKind::Struct,
                "union" => SymbolKind::Union,
                _ => continue,
            };
            if !self.shown.insert(compound.id) {
                continue;
            }
            let place = self.place(compound.node);
            found.push(Symbol {
                node: compound.node,
                kind,
                name: compound.name.clone(),
                place,
                typedefs: Vec::new(),
            });
            for section in elements(compound.node, "sectiondef") {
                for member in elements(section, "memberdef") {
                    match member.attribute("kind") {
                        Some("variable") => {}
                        Some("enum") => found.extend(self.member(member)),
                        kind => {
                            let name = element(member, "name").map(plain_code).unwrap_or_default();
                            let message = format!(
                                "{} \"{name}\" inside \"{}\" is not supported",
                                kind.unwrap_or_default(),
                                compound.name
                            );
                            let place = self.place(member);
                            self.error(place, message);
                        }
                    }
                }
            }
            self.structs(compound.node, found);
        }
    }

    fn member(&mut self, node: Node<'a>) -> Option<Symbol<'a>> {
        let place = self.place(node);
        let name = element(node, "name").map(plain_code).unwrap_or_default();
        let kind = match node.attribute("kind").unwrap_or_default() {
            "define" => SymbolKind::Macro,
            "enum" => SymbolKind::Enum,
            "function" => SymbolKind::Function,
            "typedef" => SymbolKind::Typedef,
            "variable" => SymbolKind::Variable,
            kind => {
                self.error(place, format!("{kind} \"{name}\" is not supported"));
                return None;
            }
        };
        let name = if is_generated_name(&name) {
            let first_value = element(node, "enumvalue").and_then(|value| element(value, "name"));
            first_value.map(plain_code).unwrap_or(name)
        } else {
            name
        };
        Some(Symbol { node, kind, name, place, typedefs: Vec::new() })
    }

    fn check_parts(&mut self, node: Node, known: &[&str], place: &SourcePos) {
        for part in node.children().filter(|part| part.is_element()) {
            let name = part.tag_name().name();
            if !known.contains(&name) {
                self.error(place.clone(), format!("<{name}> in the Doxygen XML is not supported"));
            }
        }
    }

    fn place(&self, node: Node) -> SourcePos {
        place(node).unwrap_or_else(|| self.settings.doxyfile.clone())
    }

    fn error(&mut self, place: SourcePos, message: String) {
        self.is_complete = false;
        self.diagnostics.push(Diagnostic::error(place, message));
    }
}

fn merge_repeated_typedefs(pages: &mut [Page]) {
    let full_name = |symbol: &Symbol| Some(format!("{} {}", keyword(symbol.kind)?, symbol.name));
    let types: BTreeSet<String> = all_symbols(pages).filter_map(full_name).collect();
    let mut typedefs: HashMap<String, Vec<Typedef>> = HashMap::new();
    for page in &mut *pages {
        for section in &mut page.sections {
            section.symbols.retain(|symbol| {
                let of = element(symbol.node, "type").map(plain_code).unwrap_or_default();
                let names_itself = of.split_once(' ').is_some_and(|(_, name)| name == symbol.name);
                let is_repeated =
                    symbol.kind == SymbolKind::Typedef && names_itself && types.contains(&of);
                if is_repeated {
                    let typedef = Typedef { node: symbol.node, place: symbol.place.clone() };
                    typedefs.entry(of).or_default().push(typedef);
                }
                !is_repeated
            });
        }
        page.sections
            .retain(|section| !section.symbols.is_empty() || section.description.is_some());
    }
    let sections = pages.iter_mut().flat_map(|page| &mut page.sections);
    for symbol in sections.flat_map(|section| &mut section.symbols) {
        if let Some(found) = full_name(symbol).and_then(|name| typedefs.remove(&name)) {
            symbol.typedefs = found;
        }
    }
}

fn all_symbols<'p, 'a>(pages: &'p [Page<'a>]) -> impl Iterator<Item = &'p Symbol<'a>> {
    pages.iter().flat_map(Page::symbols)
}

pub(super) fn keyword(kind: SymbolKind) -> Option<&'static str> {
    match kind {
        SymbolKind::Struct => Some("struct"),
        SymbolKind::Union => Some("union"),
        SymbolKind::Enum => Some("enum"),
        SymbolKind::Function | SymbolKind::Macro | SymbolKind::Typedef | SymbolKind::Variable => {
            None
        }
    }
}

pub(super) fn menu(compounds: &Compounds, pages: &[Page]) -> Vec<NavPage> {
    let ids: BTreeMap<&str, &Page> =
        pages.iter().filter_map(|page| Some((page.node.attribute("id")?, page))).collect();
    let mut menu = Menu { compounds, pages: ids, shown: BTreeSet::new() };
    let inner: BTreeSet<&str> = pages.iter().flat_map(|page| inner_pages(page.node)).collect();
    let is_top = |page: &&Page| !page.node.attribute("id").is_some_and(|id| inner.contains(id));
    let top = pages.iter().filter(is_top);
    top.chain(pages.iter()).filter_map(|page| menu.entry(page.node.attribute("id")?)).collect()
}

fn inner_pages<'a>(node: Node<'a>) -> impl Iterator<Item = &'a str> {
    elements(node, "innerpage")
        .chain(elements(node, "innergroup"))
        .filter_map(|inner| inner.attribute("refid"))
}

struct Menu<'a> {
    compounds: &'a Compounds<'a>,
    pages: BTreeMap<&'a str, &'a Page<'a>>,
    shown: BTreeSet<&'a str>,
}

impl<'a> Menu<'a> {
    fn entry(&mut self, id: &'a str) -> Option<NavPage> {
        let page = *self.pages.get(id)?;
        if !self.shown.insert(id) {
            return None;
        }
        let node = self.compounds.get(id)?.node;
        let children = inner_pages(node).filter_map(|id| self.entry(id)).collect();
        Some(NavPage { page: page.id.clone(), title: page.title.clone(), children })
    }
}

struct Commands(HashMap<(&'static str, String), SourcePos>);

impl Commands {
    fn read<'f>(root: &Path, files: impl Iterator<Item = &'f str>) -> Self {
        let mut found = HashMap::new();
        for file in files {
            let Ok(bytes) = fs::read(root.join(file)) else { continue };
            for (line, text) in (1..).zip(String::from_utf8_lossy(&bytes).lines()) {
                for (start, _) in text.match_indices(['@', '\\']) {
                    let mut words = text[start + 1..].split_ascii_whitespace();
                    let (command, name) = match words.next() {
                        Some("defgroup") => ("defgroup", words.next()),
                        Some("addtogroup" | "weakgroup") => ("addtogroup", words.next()),
                        Some("page") => ("page", words.next()),
                        Some("mainpage") => ("page", Some("index")),
                        _ => continue,
                    };
                    let Some(name) = name else { continue };
                    found
                        .entry((command, name.to_owned()))
                        .or_insert_with(|| SourcePos { file: file.to_owned(), line });
                }
            }
        }
        Self(found)
    }

    fn find(&self, compound: &Compound) -> Option<SourcePos> {
        let commands: &[_] = match compound.kind {
            "group" => &["defgroup", "addtogroup"],
            "page" => &["page"],
            _ => &[],
        };
        let mut found =
            commands.iter().filter_map(|command| self.0.get(&(*command, compound.name.clone())));
        found.next().cloned()
    }
}

pub(super) struct Anchors<'a> {
    titles: BTreeMap<PageId, String>,
    sections: BTreeMap<(PageId, usize), String>,
    nodes: HashMap<Node<'a>, String>,
    targets: HashMap<&'a str, Target>,
}

#[derive(Clone)]
pub(super) struct Target {
    pub(super) page: PageId,
    pub(super) anchor: Option<String>,
}

impl<'a> Anchors<'a> {
    pub(super) fn new(pages: &[Page<'a>]) -> Self {
        let mut anchors = Self {
            titles: BTreeMap::new(),
            sections: BTreeMap::new(),
            nodes: HashMap::new(),
            targets: HashMap::new(),
        };
        for page in pages {
            anchors.add_page(page);
        }
        anchors
    }

    fn add_page(&mut self, page: &Page<'a>) {
        let mut used = Used::default();
        for symbol in page.symbols() {
            self.nodes.insert(symbol.node, used.unique(&symbol.name));
        }
        self.titles.insert(page.id.clone(), used.heading(&page.title));
        self.add_target(page.node, page, None);
        self.add_descriptions(page.node, page, None, &mut used);
        for (index, section) in page.sections.iter().enumerate() {
            let title = section.title.as_ref().map(|title| used.heading(title));
            if let Some(title) = &title {
                self.sections.insert((page.id.clone(), index), title.clone());
            }
            if let Some(description) = section.description {
                self.add_headings(description, page, title.as_ref(), &mut used);
            }
            for symbol in &section.symbols {
                let anchor = self.nodes.get(&symbol.node).cloned();
                self.add_target(symbol.node, page, anchor.as_ref());
                for value in elements(symbol.node, "enumvalue") {
                    self.add_target(value, page, anchor.as_ref());
                    self.add_descriptions(value, page, anchor.as_ref(), &mut used);
                }
                for section in elements(symbol.node, "sectiondef") {
                    if let Some(description) = element(section, "description") {
                        self.add_headings(description, page, anchor.as_ref(), &mut used);
                    }
                    for field in elements(section, "memberdef") {
                        self.add_target(field, page, anchor.as_ref());
                        self.add_descriptions(field, page, anchor.as_ref(), &mut used);
                    }
                }
                self.add_descriptions(symbol.node, page, anchor.as_ref(), &mut used);
                for typedef in &symbol.typedefs {
                    self.add_target(typedef.node, page, anchor.as_ref());
                    self.add_descriptions(typedef.node, page, anchor.as_ref(), &mut used);
                }
            }
        }
    }

    fn add_descriptions(
        &mut self,
        node: Node<'a>,
        page: &Page,
        anchor: Option<&String>,
        used: &mut Used,
    ) {
        for description in descriptions(node) {
            self.add_headings(description, page, anchor, used);
        }
    }

    fn add_headings(
        &mut self,
        node: Node<'a>,
        page: &Page,
        inside: Option<&String>,
        used: &mut Used,
    ) {
        let mut nearest = inside.cloned();
        for node in node.descendants() {
            let name = node.tag_name().name();
            if name == "anchor" {
                self.add_target(node, page, nearest.as_ref());
                continue;
            }
            let title = match name {
                "heading" => Some(node),
                _ if name.starts_with("sect") => element(node, "title"),
                _ => None,
            };
            if let Some(title) = title {
                let anchor = match written_id(node) {
                    Some(id) => used.unique(id),
                    None => used.heading(&plain(title)),
                };
                self.add_target(node, page, Some(&anchor));
                self.nodes.insert(node, anchor.clone());
                nearest = Some(anchor);
            }
        }
    }

    fn add_target(&mut self, node: Node<'a>, page: &Page, anchor: Option<&String>) {
        if let Some(id) = node.attribute("id") {
            let target = Target { page: page.id.clone(), anchor: anchor.cloned() };
            self.targets.entry(name_in_links(id)).or_insert(target);
        }
    }

    pub(super) fn title(&self, page: &PageId) -> String {
        self.titles.get(page).cloned().unwrap_or_default()
    }

    pub(super) fn section(&self, page: &PageId, index: usize) -> String {
        self.sections.get(&(page.clone(), index)).cloned().unwrap_or_default()
    }

    pub(super) fn node(&self, node: Node<'a>) -> String {
        self.nodes.get(&node).cloned().unwrap_or_default()
    }

    pub(super) fn target(&self, refid: &str) -> Option<&Target> {
        self.targets.get(refid)
    }
}

fn name_in_links(id: &str) -> &str {
    if id == MAIN_PAGE { "index" } else { id }
}

pub(super) fn written_id<'a>(section: Node<'a>) -> Option<&'a str> {
    let compound = section.ancestors().find(|node| node.has_tag_name("compounddef"))?;
    let page = name_in_links(compound.attribute("id")?);
    let id = section.attribute("id")?.strip_prefix(page)?.strip_prefix("_1")?;
    (!id.starts_with("autotoc_md")).then_some(id)
}

pub(super) fn descriptions<'a>(node: Node<'a>) -> impl Iterator<Item = Node<'a>> + use<'a> {
    ["briefdescription", "detaileddescription", "inbodydescription"]
        .into_iter()
        .filter_map(move |name| element(node, name))
}

#[derive(Default)]
struct Used(BTreeSet<String>);

impl Used {
    fn heading(&mut self, title: &str) -> String {
        let slug = Anchorizer::new().anchorize(title);
        self.unique(if slug.contains(char::is_alphanumeric) { &slug } else { "section" })
    }

    fn unique(&mut self, name: &str) -> String {
        let numbered = (1..).map(|number| format!("{name}-{number}"));
        let mut names = std::iter::once(name.to_owned()).chain(numbered);
        let free = names.find(|name| !self.0.contains(name)).unwrap_or_default();
        self.0.insert(free.clone());
        free
    }
}
