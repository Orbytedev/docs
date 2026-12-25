use suds_model::{Inline, Ref, plain_text};

use super::pages::{Shows, Target};
use super::problems::missing_key;
use super::text::Reader;
use super::xml::{Node, has_generated_text};
use crate::Diagnostic;
use crate::address::{self, BadTarget};
use crate::files;
use crate::flow::Line;

enum Found {
    Address(Ref),
    Topic(Target),
}

impl<'a> Reader<'a, '_> {
    pub(super) fn link(&mut self, node: Node<'a>, children: Vec<Inline>, line: &mut Line) {
        let source = self.place(node);
        let Some(href) = node.attribute("href") else {
            let problem = match node.attribute("keyref").map(key_name) {
                Some(key) if self.missing_keys.contains(key) => missing_key(source, key),
                Some(key) => Diagnostic::error(source, format!("key {key:?} has no href")),
                None => Diagnostic::error(source, "the link has no address"),
            };
            self.problems.add(problem);
            children.into_iter().for_each(|child| line.push(child));
            return;
        };
        let text = plain_text(&children);
        let has_image = node.descendants().any(|child| child.has_tag_name("image"));
        let has_own_content = has_image || (!text.trim().is_empty() && !has_generated_text(node));
        match self.find(node, href) {
            Ok(Found::Topic(target)) => {
                let children = match target.shows {
                    _ if has_own_content => children,
                    Shows::ItsHeading => Vec::new(),
                    Shows::Title(value) => vec![Inline::Text { value }],
                    Shows::PartOfText => children,
                };
                let target = Ref::Leaf {
                    leaf: self.docleaf.clone(),
                    page: Some(target.page),
                    anchor: target.anchor,
                };
                line.push(Inline::Link { target, children, source });
            }
            Ok(Found::Address(target)) => {
                self.problems_with_address(href, &source);
                let is_external = matches!(target, Ref::External { .. });
                let children = match text.trim() {
                    _ if has_image => children,
                    "" if is_external => vec![Inline::Text { value: href.to_owned() }],
                    text if text == href && !is_external => Vec::new(),
                    _ => children,
                };
                line.push(Inline::Link { target, children, source });
            }
            Err(error) => {
                if let Some(error) = error {
                    self.problems.add(error.at(source));
                }
                children.into_iter().for_each(|child| line.push(child));
            }
        }
    }

    fn problems_with_address(&mut self, href: &str, source: &suds_model::SourcePos) {
        if let Some(warning) = address::site_url_warning(href, source) {
            self.problems.add(warning);
        }
    }

    fn find(&mut self, node: Node<'a>, href: &str) -> Result<Found, Option<BadTarget>> {
        if let Some(target) = address::read(href).map_err(Some)? {
            return Ok(Found::Address(target));
        }
        let is_topic = matches!(node.attribute("format"), None | Some("dita"))
            && matches!(node.attribute("scope"), None | Some("local"));
        if !is_topic {
            return Err(Some(
                BadTarget::new(format!("{href:?} is not a DITA topic"))
                    .suggest("link to a topic in the map, leaf://, space://, sym:// or a full URL"),
            ));
        }
        let (path, fragment) = href.split_once('#').unwrap_or((href, ""));
        let uri = if path.is_empty() {
            self.page.uri.to_owned()
        } else {
            files::join(files::parent(self.page.uri), path).unwrap_or_else(|| path.to_owned())
        };
        let merged = path.rsplit('/').next().and_then(|name| self.source.names.get(name));
        let merged = merged.and_then(|source| self.targets.merged(source));
        let (uri, first_topic) = match merged {
            Some((uri, topic)) => (uri.to_owned(), topic),
            None => (uri, ""),
        };
        if !self.targets.has_page(&uri) {
            return self.no_page(node, &uri);
        }
        let fragment = suds_link::decode_anchor(fragment).unwrap_or_else(|_| fragment.to_owned());
        let (topic, element) = match fragment.split_once('/') {
            Some((topic, element)) => (topic, Some(element)),
            None => (fragment.as_str(), None),
        };
        let topic = match topic {
            "." => self.topic,
            "" => first_topic,
            topic => topic,
        };
        self.targets
            .find(&uri, topic, element)
            .map(Found::Topic)
            .ok_or_else(|| Some(BadTarget::new(format!("{href:?} does not exist"))))
    }

    fn no_page(&mut self, node: Node<'a>, uri: &str) -> Result<Found, Option<BadTarget>> {
        let file = self.source.file(uri);
        if self.source.exists(uri) {
            return Err(Some(
                BadTarget::new(format!("topic {file} is not in the map"))
                    .suggest("add it to the map with <topicref>"),
            ));
        }
        let error = BadTarget::new(format!("topic {file} does not exist"));
        let source = self.place(node);
        self.problems.missing_file(&file, error.at(source));
        Err(None)
    }
}

fn key_name(keyref: &str) -> &str {
    keyref.split_once('/').map_or(keyref, |(key, _)| key)
}
