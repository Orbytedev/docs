use std::collections::BTreeSet;

use docbinder_model::{NavPage, SourcePos};

use super::Failure;
use super::problems::Problems;
use super::xml::{Node, element, elements, plain};
use crate::Diagnostic;
use crate::files;

pub(super) struct Entry<'a> {
    node: Node<'a>,
    kind: Kind,
    is_in_menu: bool,
    children: Vec<Entry<'a>>,
}

enum Kind {
    Group,
    Topic { uri: String, has_fragment: bool },
    Other { href: String },
}

pub(super) fn read<'a>(map: Node<'a>, map_uri: &str) -> Vec<Entry<'a>> {
    entries(map, files::parent(map_uri), true)
}

pub(super) fn topics<'e>(entries: &'e [Entry]) -> Vec<(&'e str, Node<'e>)> {
    let mut found = Vec::new();
    for entry in entries {
        if let Kind::Topic { uri, .. } = &entry.kind {
            found.push((uri.as_str(), entry.node));
        }
        found.extend(topics(&entry.children));
    }
    let mut seen = BTreeSet::new();
    found.retain(|(uri, _)| seen.insert(*uri));
    found
}

fn entries<'a>(parent: Node<'a>, directory: &str, is_in_menu: bool) -> Vec<Entry<'a>> {
    elements(parent).filter_map(|node| entry(node, directory, is_in_menu)).collect()
}

fn entry<'a>(node: Node<'a>, directory: &str, is_in_menu: bool) -> Option<Entry<'a>> {
    let is_reference =
        node.attribute("class").is_some_and(|class| class.contains(" map/topicref "));
    if !is_reference
        || node.has_tag_name("ditavalref")
        || node.attribute("processing-role") == Some("resource-only")
    {
        return None;
    }
    let is_in_menu = match node.attribute("toc") {
        Some(toc) => toc != "no",
        None => is_in_menu,
    };
    let is_topic = matches!(node.attribute("format"), None | Some("dita"))
        && matches!(node.attribute("scope"), None | Some("local"));
    let kind = match node.attribute("href").filter(|href| !href.is_empty()) {
        None => Kind::Group,
        Some(href) if is_topic => {
            let (path, fragment) = href.split_once('#').unwrap_or((href, ""));
            let uri = files::join(directory, path).unwrap_or_else(|| path.to_owned());
            Kind::Topic { uri, has_fragment: !fragment.is_empty() }
        }
        Some(href) => Kind::Other { href: href.to_owned() },
    };
    Some(Entry { node, kind, is_in_menu, children: entries(node, directory, is_in_menu) })
}

pub(super) struct Menu<'m> {
    pub(super) page: &'m dyn Fn(&str) -> Option<NavPage>,
    pub(super) file: &'m dyn Fn(&str) -> String,
    pub(super) place: &'m dyn Fn(Node) -> SourcePos,
    pub(super) problems: &'m mut Problems,
    pub(super) shown: BTreeSet<String>,
}

impl Menu<'_> {
    pub(super) fn items(&mut self, entries: &[Entry]) -> Vec<NavPage> {
        entries.iter().flat_map(|entry| self.item(entry)).collect()
    }

    fn item(&mut self, entry: &Entry) -> Vec<NavPage> {
        let place = (self.place)(entry.node);
        let page = match &entry.kind {
            Kind::Group => {
                if let Some(title) = title(entry.node).filter(|_| entry.is_in_menu) {
                    let message = format!(
                        "the menu cannot show {title:?}, because it has no topic; its topics move up one level"
                    );
                    self.problems.add(Diagnostic::warning(place, message));
                }
                None
            }
            Kind::Topic { .. } | Kind::Other { .. } if !entry.is_in_menu => None,
            Kind::Other { href } => {
                let message = format!("{href:?} is not a DITA topic, so it cannot be in the menu");
                self.problems.add(
                    Diagnostic::error(place, message)
                        .suggest("link to it from a topic, or define a key for it with <keydef>"),
                );
                None
            }
            Kind::Topic { uri, has_fragment } => {
                let page = (self.page)(uri);
                let is_new = page.is_none() || self.shown.insert(uri.clone());
                if !is_new && !has_fragment {
                    let message = format!(
                        "{} is already in the menu, it is shown only once",
                        (self.file)(uri)
                    );
                    self.problems.add(Diagnostic::warning(place, message));
                }
                page.filter(|_| is_new)
            }
        };
        let children = self.items(&entry.children);
        match page {
            Some(page) => {
                let title = title(entry.node).unwrap_or(page.title);
                vec![NavPage { page: page.page, title, children }]
            }
            None => children,
        }
    }
}

fn title(node: Node) -> Option<String> {
    let written = node.attribute("navtitle").map(str::to_owned);
    let element = || element(element(node, "topicmeta")?, "navtitle").map(plain);
    let title = if node.attribute("locktitle") == Some("yes") {
        written.or_else(element)
    } else {
        element().filter(|title| !title.is_empty()).or(written)
    };
    title.filter(|title| !title.is_empty())
}

pub(super) fn check_not_empty(entries: &[Entry]) -> Result<(), Failure> {
    if topics(entries).is_empty() { Err(Failure::new("the map has no topics")) } else { Ok(()) }
}
