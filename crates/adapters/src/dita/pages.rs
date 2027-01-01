use std::collections::HashMap;

use docbinder_model::PageId;

use super::xml::{Node, element, elements, is_topic, plain, topics};
use crate::anchors::Used;

const SECTIONS: &[&str] = &[
    "context",
    "example",
    "postreq",
    "prereq",
    "refsyn",
    "result",
    "section",
    "steps-informal",
    "tasktroubleshooting",
];

pub(super) struct Page<'a> {
    pub(super) uri: &'a str,
    pub(super) id: PageId,
    pub(super) root: Node<'a>,
}

impl Page<'_> {
    pub(super) fn title(&self) -> String {
        let title = topics(self.root).first().and_then(|topic| element(*topic, "title"));
        title.map(plain).filter(|title| !title.is_empty()).unwrap_or_else(|| self.id.to_string())
    }
}

pub(super) fn is_section(node: Node) -> bool {
    SECTIONS.contains(&node.tag_name().name())
}

#[derive(Debug, Clone)]
pub(super) struct Target {
    pub(super) page: PageId,
    pub(super) anchor: Option<String>,
    pub(super) shows: Shows,
}

#[derive(Debug, Clone)]
pub(super) enum Shows {
    ItsHeading,
    Title(String),
    PartOfText,
}

type TopicId<'a> = (&'a str, &'a str);

#[derive(Default)]
pub(super) struct Targets<'a> {
    pages: HashMap<&'a str, PageId>,
    topics: HashMap<TopicId<'a>, Target>,
    elements: HashMap<(TopicId<'a>, &'a str), Target>,
    headings: HashMap<Node<'a>, String>,
    sources: HashMap<&'a str, TopicId<'a>>,
}

impl<'a> Targets<'a> {
    pub(super) fn new(pages: &[Page<'a>]) -> Self {
        let mut targets = Self::default();
        for page in pages {
            targets.pages.insert(page.uri, page.id.clone());
            targets.add_headings(page);
            for topic in topics(page.root) {
                targets.add(topic, page, (page.uri, ""), "");
            }
        }
        targets
    }

    fn add_headings(&mut self, page: &Page<'a>) {
        let has_heading = |node: &Node| {
            is_topic(*node) || (is_section(*node) && element(*node, "title").is_some())
        };
        let (with_id, without_id): (Vec<_>, Vec<_>) = page
            .root
            .descendants()
            .filter(has_heading)
            .partition(|node| node.attribute("id").is_some());
        let mut used = Used::default();
        for node in with_id {
            let anchor = used.unique(node.attribute("id").unwrap_or_default());
            self.headings.insert(node, anchor);
        }
        for node in without_id {
            let title = element(node, "title").map(plain).unwrap_or_default();
            self.headings.insert(node, used.heading(&title));
        }
    }

    fn add(&mut self, node: Node<'a>, page: &Page<'a>, topic: TopicId<'a>, nearest: &str) {
        let own = self.headings.get(&node).cloned();
        let shows = match element(node, "title") {
            _ if own.is_some() => Shows::ItsHeading,
            Some(title) => Shows::Title(plain(title)),
            None => Shows::PartOfText,
        };
        let anchor = own.unwrap_or_else(|| nearest.to_owned());
        let target = Target { page: page.id.clone(), anchor: Some(anchor.clone()), shows };
        let id = node.attribute("id");
        let topic = match id {
            Some(id) if is_topic(node) => {
                let topic = (page.uri, id);
                self.topics.entry(topic).or_insert(target);
                if let Some(source) = node.attribute("xtrf") {
                    self.sources.entry(source).or_insert(topic);
                }
                topic
            }
            Some(id) => {
                self.elements.entry((topic, id)).or_insert(target);
                topic
            }
            None => topic,
        };
        for child in elements(node) {
            self.add(child, page, topic, &anchor);
        }
    }

    pub(super) fn heading(&self, node: Node<'a>) -> String {
        self.headings.get(&node).cloned().unwrap_or_default()
    }

    pub(super) fn merged(&self, source: &str) -> Option<TopicId<'a>> {
        self.sources.get(source).copied()
    }

    pub(super) fn has_page(&self, uri: &str) -> bool {
        self.pages.contains_key(uri)
    }

    pub(super) fn find(&self, uri: &str, topic: &str, element: Option<&str>) -> Option<Target> {
        match (topic, element) {
            ("", None) => Some(Target {
                page: self.pages.get(uri)?.clone(),
                anchor: None,
                shows: Shows::ItsHeading,
            }),
            (topic, None) => self.topics.get(&(uri, topic)).cloned(),
            (topic, Some(element)) => self.elements.get(&((uri, topic), element)).cloned(),
        }
    }
}
