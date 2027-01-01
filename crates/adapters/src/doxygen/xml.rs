use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use docbinder_model::SourcePos;
use regex_lite::Regex;
use roxmltree::Document;

use super::run::Failure;

pub(super) type Node<'a> = roxmltree::Node<'a, 'a>;

pub(super) fn load(directory: &Path) -> Result<Vec<String>, Failure> {
    let read = |name: &str| {
        fs::read_to_string(directory.join(name)).map_err(|error| {
            Failure::new(format!("cannot read {name}, which Doxygen should write: {error}"))
        })
    };
    let index = read("index.xml")?;
    elements(parse(&index)?.root_element(), "compound")
        .filter_map(|compound| compound.attribute("refid"))
        .map(|id| read(&format!("{id}.xml")))
        .collect()
}

pub(super) fn parse_all(texts: &[String]) -> Result<Vec<Document<'_>>, Failure> {
    texts.iter().map(|text| parse(text)).collect()
}

fn parse(text: &str) -> Result<Document<'_>, Failure> {
    Document::parse(text)
        .map_err(|error| Failure::new(format!("cannot read the XML that Doxygen writes: {error}")))
}

pub(super) struct Compound<'a> {
    pub(super) id: &'a str,
    pub(super) kind: &'a str,
    pub(super) name: String,
    pub(super) node: Node<'a>,
}

impl Compound<'_> {
    pub(super) fn title(&self) -> String {
        element(self.node, "title")
            .map(plain)
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| self.name.clone())
    }

    pub(super) fn file(&self) -> Option<&str> {
        element(self.node, "location")?.attribute("file")
    }
}

pub(super) struct Compounds<'a> {
    pub(super) all: Vec<Compound<'a>>,
    by_id: BTreeMap<&'a str, usize>,
}

impl<'a> Compounds<'a> {
    pub(super) fn new(documents: &'a [Document<'a>]) -> Self {
        let all: Vec<_> = documents
            .iter()
            .flat_map(|document| elements(document.root_element(), "compounddef"))
            .map(|node| Compound {
                id: node.attribute("id").unwrap_or_default(),
                kind: node.attribute("kind").unwrap_or_default(),
                name: element(node, "compoundname").map(plain_code).unwrap_or_default(),
                node,
            })
            .collect();
        let by_id = all.iter().enumerate().map(|(index, compound)| (compound.id, index)).collect();
        Self { all, by_id }
    }

    pub(super) fn get(&self, id: &str) -> Option<&Compound<'a>> {
        self.by_id.get(id).map(|index| &self.all[*index])
    }

    pub(super) fn of_kind(&self, kind: &'static str) -> impl Iterator<Item = &Compound<'a>> {
        self.all.iter().filter(move |compound| compound.kind == kind)
    }

    pub(super) fn input_files(&self) -> impl Iterator<Item = &str> {
        self.of_kind("file").filter_map(Compound::file)
    }
}

pub(super) fn elements<'a>(
    parent: Node<'a>,
    name: &'static str,
) -> impl Iterator<Item = Node<'a>> + use<'a> {
    parent.children().filter(move |child| child.has_tag_name(name))
}

pub(super) fn element<'a>(parent: Node<'a>, name: &'static str) -> Option<Node<'a>> {
    elements(parent, name).next()
}

pub(super) fn raw_text(node: Node) -> String {
    node.descendants().filter(|node| node.is_text()).filter_map(|node| node.text()).collect()
}

pub(super) fn plain(node: Node) -> String {
    let text = raw_text(node);
    let words: Vec<_> = text.split_ascii_whitespace().collect();
    words.join(" ")
}

pub(super) fn plain_code(node: Node) -> String {
    static GENERATED_NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(\w+::)*@\d+").expect("pattern is valid"));
    GENERATED_NAME.replace_all(&plain(node), "{...}").into_owned()
}

pub(super) fn is_generated_name(name: &str) -> bool {
    name.is_empty() || name.contains("{...}")
}

pub(super) fn is_documented(node: Node) -> bool {
    node.descendants().any(|node| {
        matches!(
            node.tag_name().name(),
            "briefdescription" | "detaileddescription" | "inbodydescription"
        ) && node.children().any(|child| child.is_element())
    })
}

pub(super) fn place(node: Node) -> Option<SourcePos> {
    let location = element(node, "location")?;
    let (file, line) = match location.attribute("declfile") {
        Some(file) => (file, location.attribute("declline")),
        None => (location.attribute("file")?, location.attribute("line")),
    };
    let line = line.and_then(|line| line.parse().ok()).unwrap_or(1);
    Some(SourcePos { file: file.to_owned(), line })
}
