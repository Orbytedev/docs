use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use docbinder_model::{Docleaf, Id, PageId, Ref, Source, SymbolKind};
use roxmltree::Document;

use super::config::Settings;
use super::outline::{Anchors, MAIN_PAGE, Page, Symbol, Target, written_id};
use super::run::Failure;
use super::symbol::macro_parameters;
use super::xml::{
    Compounds, Node, element, elements, is_generated_name, plain, plain_code, raw_text,
};
use crate::files::{self, FileError};

const DOCLEAF: &str = "docleaf";
const CHIP: &str = "chip";
const SYMBOLS: &str = "symbols";
const SHARED: &str = "shared";
const ENUM_VALUE: &str = "enumvalue";
const TYPES: &[&str] = &["struct", "union"];

pub(super) struct TagFile {
    pub(super) path: String,
    pub(super) contents: String,
    targets: HashMap<String, Ref>,
}

impl TagFile {
    pub(super) fn target(&self, refid: &str) -> Option<&Ref> {
        self.targets.get(refid)
    }
}

pub(super) struct Given {
    path: String,
    tag: Tag,
}

impl Given {
    pub(super) fn without(self, names: &BTreeSet<String>) -> TagFile {
        let targets = self.tag.targets();
        let contents = self.tag.without(names).to_xml();
        TagFile { path: self.path, contents, targets }
    }
}

pub(super) fn read_all(
    root: &Path,
    directory: &str,
    settings: &Settings,
) -> Result<Vec<Given>, Failure> {
    let cannot_read = |written: &str, reason: String| {
        Failure::new(format!("cannot read the tag file {written:?}: {reason}"))
    };
    let read = |written: &str| {
        let path = files::join(directory, written)
            .filter(|_| !Path::new(written).is_absolute())
            .ok_or(FileError::Outside)
            .map_err(|error| cannot_read(written, error.to_string()))?;
        let contents = files::read_exact_name(root, &path)
            .map_err(|error| cannot_read(written, error.to_string()))?;
        let tag = str::from_utf8(&contents).ok().and_then(Tag::parse).ok_or_else(|| Failure {
            suggestion: Some(
                "use the .tag file in the assets of the package of the docleaf to link to",
            ),
            ..cannot_read(written, "it was not made by docs build".to_owned())
        })?;
        Ok(Given { path, tag })
    };
    settings.tag_files().map(read).collect()
}

pub(super) fn names_in(compounds: &Compounds) -> BTreeSet<String> {
    let names = |node, tag| elements(node, tag).filter_map(|child| element(child, "name"));
    let mut found = BTreeSet::new();
    for compound in &compounds.all {
        found.insert(compound.name.clone());
        if TYPES.contains(&compound.kind) {
            continue;
        }
        for section in elements(compound.node, "sectiondef") {
            found.extend(names(section, "memberdef").map(plain_code));
            let members = elements(section, "memberdef");
            found.extend(members.flat_map(|member| names(member, ENUM_VALUE)).map(plain_code));
        }
    }
    found
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Address {
    page: PageId,
    anchor: Option<String>,
}

impl Address {
    fn parse(text: &str) -> Option<Self> {
        let (page, anchor) = match text.split_once('#') {
            Some((page, anchor)) => (page, Some(anchor.to_owned())),
            None => (text, None),
        };
        Some(Self { page: PageId::new(page).ok()?, anchor })
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.page)?;
        self.anchor.iter().try_for_each(|anchor| write!(f, "#{anchor}"))
    }
}

struct Tag {
    docleaf: Id,
    chip: Option<Id>,
    shares_symbols: bool,
    compounds: Vec<Compound>,
}

struct Compound {
    kind: String,
    name: String,
    title: Option<String>,
    path: Option<String>,
    address: Address,
    labels: Vec<Label>,
    members: Vec<Member>,
}

struct Label {
    name: String,
    title: Option<String>,
    address: Address,
}

struct Member {
    kind: String,
    name: String,
    page: PageId,
    anchor: String,
    arguments: String,
}

fn refid(file: &str, anchor: &str) -> String {
    format!("{file}_1{anchor}")
}

impl Tag {
    fn parse(text: &str) -> Option<Self> {
        let document = Document::parse(text).ok()?;
        let root = document.root_element();
        Some(Self {
            docleaf: Id::new(root.attribute(DOCLEAF)?).ok()?,
            chip: root.attribute(CHIP).map(Id::new).transpose().ok()?,
            shares_symbols: root.attribute(SYMBOLS) == Some(SHARED),
            compounds: elements(root, "compound").map(Compound::parse).collect::<Option<_>>()?,
        })
    }

    fn without(mut self, names: &BTreeSet<String>) -> Self {
        self.compounds.retain(|compound| !names.contains(&compound.name));
        for compound in self.compounds.iter_mut().filter(|compound| !compound.is_type()) {
            compound.members.retain(|member| !names.contains(&member.name));
        }
        self
    }

    fn targets(&self) -> HashMap<String, Ref> {
        let mut symbols: BTreeMap<&str, BTreeSet<Address>> = BTreeMap::new();
        for compound in &self.compounds {
            if compound.is_type() {
                symbols.entry(&compound.name).or_default().insert(compound.address.clone());
                continue;
            }
            for member in compound.members.iter().filter(|member| member.is_symbol()) {
                symbols.entry(&member.name).or_default().insert(member.address());
            }
        }
        let target = |address: Address| {
            let only = |name: &String| {
                !self.shares_symbols
                    && symbols.get(name.as_str()).is_some_and(|all| all.iter().eq([&address]))
            };
            let leaf = self.docleaf.clone();
            match address.anchor.clone().filter(only) {
                Some(name) => Ref::Sym { leaf, name, chip: self.chip.clone() },
                None => Ref::Leaf { leaf, page: Some(address.page), anchor: address.anchor },
            }
        };
        let mut targets = HashMap::new();
        for compound in &self.compounds {
            targets.insert(compound.address.to_string(), target(compound.address.clone()));
            for label in &compound.labels {
                let refid = refid(&label.address.to_string(), &label.name);
                targets.insert(refid, target(label.address.clone()));
            }
            for member in &compound.members {
                let refid = refid(member.page.as_str(), &member.anchor);
                targets.insert(refid, target(member.address()));
            }
        }
        targets
    }

    fn to_xml(&self) -> String {
        let mut xml = Xml::default();
        let mut attributes = vec![(DOCLEAF, self.docleaf.as_str())];
        attributes.extend(self.chip.iter().map(|chip| (CHIP, chip.as_str())));
        attributes.extend(self.shares_symbols.then_some((SYMBOLS, SHARED)));
        xml.open("tagfile", &attributes);
        self.compounds.iter().for_each(|compound| compound.write(&mut xml));
        xml.close("tagfile");
        xml.0
    }
}

impl Compound {
    fn new(kind: &str, name: String, address: Address) -> Self {
        Self {
            kind: kind.to_owned(),
            name,
            title: None,
            path: None,
            address,
            labels: Vec::new(),
            members: Vec::new(),
        }
    }

    fn parse(node: Node) -> Option<Self> {
        let part = |name| element(node, name).map(raw_text);
        Some(Self {
            title: part("title"),
            path: part("path"),
            labels: elements(node, "docanchor").map(Label::parse).collect::<Option<_>>()?,
            members: elements(node, "member").map(Member::parse).collect::<Option<_>>()?,
            ..Self::new(node.attribute("kind")?, part("name")?, Address::parse(&part("filename")?)?)
        })
    }

    fn is_type(&self) -> bool {
        TYPES.contains(&self.kind.as_str())
    }

    fn write(&self, xml: &mut Xml) {
        xml.open("compound", &[("kind", &self.kind)]);
        xml.text("name", &self.name);
        self.title.iter().for_each(|title| xml.text("title", title));
        self.path.iter().for_each(|path| xml.text("path", path));
        xml.text("filename", &self.address.to_string());
        self.members.iter().for_each(|member| member.write(xml));
        self.labels.iter().for_each(|label| label.write(xml));
        xml.close("compound");
    }
}

impl Label {
    fn parse(node: Node) -> Option<Self> {
        let title = node.attribute("title").map(str::to_owned);
        let address = Address::parse(node.attribute("file")?)?;
        Some(Self { name: raw_text(node), title, address })
    }

    fn write(&self, xml: &mut Xml) {
        let file = self.address.to_string();
        let mut attributes = vec![("file", file.as_str())];
        attributes.extend(self.title.iter().map(|title| ("title", title.as_str())));
        xml.element("docanchor", &attributes, &self.name);
    }
}

impl Member {
    fn parse(node: Node) -> Option<Self> {
        let part = |name| element(node, name).map(raw_text);
        Some(Self {
            kind: node.attribute("kind")?.to_owned(),
            name: part("name")?,
            page: PageId::new(part("anchorfile")?).ok()?,
            anchor: part("anchor")?,
            arguments: part("arglist").unwrap_or_default(),
        })
    }

    fn is_symbol(&self) -> bool {
        self.kind != ENUM_VALUE || self.name == self.anchor
    }

    fn address(&self) -> Address {
        Address { page: self.page.clone(), anchor: Some(self.anchor.clone()) }
    }

    fn write(&self, xml: &mut Xml) {
        xml.open("member", &[("kind", &self.kind)]);
        xml.text("name", &self.name);
        xml.text("anchorfile", self.page.as_str());
        xml.text("anchor", &self.anchor);
        xml.text("arglist", &self.arguments);
        xml.close("member");
    }
}

pub(super) fn write(
    docleaf: &Docleaf,
    source: &Source,
    pages: &[Page],
    anchors: &Anchors,
    directory: &str,
) -> Vec<u8> {
    let written = pages.iter().filter(|page| page.node.attribute("id") != Some(MAIN_PAGE));
    let mut compounds: Vec<_> = written.map(|page| page_compound(page, directory)).collect();
    for page in pages {
        compounds.extend(page.symbols().filter_map(|symbol| type_compound(symbol, page, anchors)));
    }
    compounds.extend(names_compound(&docleaf.id, pages, anchors));
    let tag = Tag {
        docleaf: docleaf.id.clone(),
        chip: source.chip.clone(),
        shares_symbols: docleaf.shares_symbols(source),
        compounds,
    };
    tag.to_xml().into_bytes()
}

fn page_compound(page: &Page, directory: &str) -> Compound {
    let kind = page.node.attribute("kind").unwrap_or_default();
    let name = element(page.node, "compoundname").map(plain_code).unwrap_or_default();
    let address = Address { page: page.id.clone(), anchor: None };
    let compound = Compound::new(kind, name, address);
    if kind != "file" {
        return Compound { title: Some(page.title.clone()), ..compound };
    }
    let file = element(page.node, "location").and_then(|place| place.attribute("file"));
    let parent = files::parent(file.unwrap_or_default());
    let parent = format!("{parent}/");
    let path = parent.strip_prefix(&format!("{directory}/")).unwrap_or(&parent);
    let path = (!path.is_empty()).then(|| path.to_owned());
    Compound { path, ..compound }
}

fn is_type(symbol: &Symbol) -> bool {
    matches!(symbol.kind, SymbolKind::Struct | SymbolKind::Union)
}

fn type_compound(symbol: &Symbol, page: &Page, anchors: &Anchors) -> Option<Compound> {
    if !is_type(symbol) || is_generated_name(&symbol.name) {
        return None;
    }
    let anchor = anchors.node(symbol.node);
    let fields = elements(symbol.node, "sectiondef")
        .flat_map(|section| elements(section, "memberdef"))
        .filter(|field| field.attribute("kind") == Some("variable"))
        .filter_map(|field| element(field, "name"))
        .map(plain_code)
        .filter(|name| !is_generated_name(name));
    let member = |name| member("variable", name, page, &anchor, String::new());
    let members = fields.map(member).collect();
    let kind = if symbol.kind == SymbolKind::Union { "union" } else { "struct" };
    let address = Address { page: page.id.clone(), anchor: Some(anchor.clone()) };
    Some(Compound { members, ..Compound::new(kind, symbol.name.clone(), address) })
}

fn names_compound(docleaf: &Id, pages: &[Page], anchors: &Anchors) -> Option<Compound> {
    let address = Address { page: pages.first()?.id.clone(), anchor: None };
    let mut compound = Compound::new("file", format!("{docleaf}.tag"), address);
    let mut written = BTreeSet::new();
    for page in pages {
        for symbol in page.symbols().filter(|symbol| !is_type(symbol)) {
            compound.members.extend(members(symbol, page, anchors));
        }
        let types = page.symbols().filter(|symbol| is_type(symbol)).map(|symbol| symbol.node);
        let nodes = std::iter::once(page.node).chain(types).flat_map(|node| node.descendants());
        let labels = nodes.filter_map(|node| label(node, anchors));
        compound.labels.extend(labels.filter(|label| written.insert(label.name.clone())));
    }
    Some(compound)
}

fn member(kind: &str, name: String, page: &Page, anchor: &str, arguments: String) -> Member {
    let (kind, anchor) = (kind.to_owned(), anchor.to_owned());
    Member { kind, name, page: page.id.clone(), anchor, arguments }
}

fn members(symbol: &Symbol, page: &Page, anchors: &Anchors) -> Vec<Member> {
    let anchor = anchors.node(symbol.node);
    let part = |name| element(symbol.node, name).map(plain_code).unwrap_or_default();
    let (kind, arguments) = match symbol.kind {
        SymbolKind::Macro => ("define", macro_parameters(symbol)),
        SymbolKind::Function => ("function", part("argsstring")),
        SymbolKind::Enum => ("enumeration", String::new()),
        SymbolKind::Typedef => ("typedef", String::new()),
        SymbolKind::Variable => ("variable", String::new()),
        SymbolKind::Struct | SymbolKind::Union => return Vec::new(),
    };
    let mut found = Vec::new();
    if !is_generated_name(&part("name")) {
        found.push(member(kind, symbol.name.clone(), page, &anchor, arguments));
    }
    let values = elements(symbol.node, ENUM_VALUE).filter_map(|value| element(value, "name"));
    found.extend(values.map(|name| member(ENUM_VALUE, plain(name), page, &anchor, String::new())));
    found
}

fn label(node: Node, anchors: &Anchors) -> Option<Label> {
    let tag = node.tag_name().name();
    let is_heading = tag == "heading";
    let is_section = tag.starts_with("sect") && tag != "sectiondef";
    if !is_heading && !is_section && tag != "anchor" {
        return None;
    }
    let name = written_id(node)?.to_owned();
    let Target { page, anchor } = anchors.target(node.attribute("id")?)?.clone();
    let title = element(node, "title").or(is_heading.then_some(node)).map(plain);
    Some(Label { name, title, address: Address { page, anchor } })
}

struct Xml(String);

impl Default for Xml {
    fn default() -> Self {
        Self("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n".to_owned())
    }
}

impl Xml {
    fn start(&mut self, name: &str, attributes: &[(&str, &str)]) {
        self.0 += &format!("<{name}");
        for (key, value) in attributes {
            self.0 += &format!(" {key}=\"{}\"", escape(value));
        }
        self.0.push('>');
    }

    fn open(&mut self, name: &str, attributes: &[(&str, &str)]) {
        self.start(name, attributes);
        self.0.push('\n');
    }

    fn close(&mut self, name: &str) {
        self.0 += &format!("</{name}>\n");
    }

    fn element(&mut self, name: &str, attributes: &[(&str, &str)], text: &str) {
        self.start(name, attributes);
        self.0 += &escape(text);
        self.close(name);
    }

    fn text(&mut self, name: &str, text: &str) {
        self.element(name, &[], text);
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
