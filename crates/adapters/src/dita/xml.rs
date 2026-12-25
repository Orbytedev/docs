use std::fs;
use std::path::Path;

use roxmltree::Document;

use super::Failure;

pub(super) type Node<'a> = roxmltree::Node<'a, 'a>;

const TOPICS: &[&str] = &["concept", "reference", "task", "topic"];

pub(super) fn load(directory: &Path, name: &str) -> Result<String, Failure> {
    fs::read_to_string(directory.join(name)).map_err(|error| {
        Failure::new(format!("cannot read {name}, which DITA-OT should write: {error}"))
    })
}

pub(super) fn parse(text: &str) -> Result<Document<'_>, Failure> {
    Document::parse(text)
        .map_err(|error| Failure::new(format!("cannot read the XML that DITA-OT writes: {error}")))
}

pub(super) fn elements<'a>(parent: Node<'a>) -> impl Iterator<Item = Node<'a>> + use<'a> {
    parent.children().filter(|child| child.is_element())
}

pub(super) fn element<'a>(parent: Node<'a>, name: &str) -> Option<Node<'a>> {
    elements(parent).find(|child| child.has_tag_name(name))
}

pub(super) fn plain(node: Node) -> String {
    let text: String = node
        .descendants()
        .filter(|node| node.is_text())
        .filter(|text| !text.ancestors().any(|parent| parent.has_tag_name("indexterm")))
        .filter_map(|node| node.text())
        .collect();
    text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn is_topic(node: Node) -> bool {
    TOPICS.contains(&node.tag_name().name())
}

pub(super) fn topics(root: Node) -> Vec<Node> {
    if root.has_tag_name("dita") { elements(root).collect() } else { vec![root] }
}

pub(super) fn has_generated_text(node: Node) -> bool {
    is_generated(node, "gentext")
        || element(node, "linktext").is_some_and(|text| is_generated(text, "gentext"))
}

pub(super) fn is_generated(node: Node, kind: &str) -> bool {
    node.children().filter_map(|child| child.pi()).any(|instruction| {
        instruction.target == "ditaot" && instruction.value.map(str::trim) == Some(kind)
    })
}
