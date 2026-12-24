use comrak::arena_tree::NodeEdge;
use comrak::nodes::{AlertType, ListType, Node, NodeLink, NodeList, NodeValue};
use comrak::{Anchorizer, Arena, Options, parse_document};
use suds_model::{
    Block, Cell, Inline, ListItem, NoteKind, Page, PageId, Ref, SchemaVersion, SourcePos, Tab,
    plain_text,
};

use super::target::BadTarget;
use super::{Source, position};
use crate::Diagnostic;
use crate::html::{Problem, Report, Sanitizer};

const MAX_DEPTH: usize = 52;

const ANCHOR_OF_HEADING_WITHOUT_LETTERS: &str = "section";

pub(super) fn read(source: &mut Source, file: &str, id: PageId, text: &str) -> Page {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text).replace("\r\n", "\n");
    let arena = Arena::new();
    let document = parse_document(&arena, &text, &options());
    let mut reader =
        Reader { source, file, lines: text.lines().collect(), anchors: Anchorizer::new() };
    if let Some(node) = first_node_too_deep(document) {
        let error = Diagnostic::error(reader.position(node), "the content is nested too deeply");
        reader.report(error);
        reader.source.complete = false;
        return Page {
            schema: SchemaVersion,
            title: id.to_string(),
            id,
            description: None,
            content: Vec::new(),
        };
    }
    let content = reader.blocks(document.children());
    let title = content.iter().find_map(level_1_heading).unwrap_or_else(|| {
        reader.report(
            Diagnostic::error(position(file, 1), "the page has no title")
                .suggest("start the page with a level 1 heading: # Title"),
        );
        id.to_string()
    });
    Page { schema: SchemaVersion, id, title, description: None, content }
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.alerts = true;
    options.extension.block_directive = true;
    options.extension.front_matter_delimiter = Some("---".to_owned());
    options
}

fn first_node_too_deep(document: Node) -> Option<Node> {
    let mut depth = 0;
    document.traverse().find_map(|edge| match edge {
        NodeEdge::Start(node) => {
            depth += usize::from(!follows_a_tab(node));
            (depth > MAX_DEPTH).then_some(node)
        }
        NodeEdge::End(node) => {
            depth -= usize::from(!follows_a_tab(node));
            None
        }
    })
}

fn level_1_heading(block: &Block) -> Option<String> {
    match block {
        Block::Heading { level: 1, children, .. } => {
            Some(plain_text(children).trim().to_owned()).filter(|title| !title.is_empty())
        }
        _ => None,
    }
}

enum Directive {
    Tabs,
    Tab { title: String },
    Unknown { info: String },
}

fn directive(node: Node) -> Option<Directive> {
    let NodeValue::BlockDirective(directive) = &node.data().value else {
        return None;
    };
    let (name, rest) =
        directive.info.split_once(char::is_whitespace).unwrap_or((&directive.info, ""));
    Some(match name {
        "tabs" if rest.is_empty() => Directive::Tabs,
        "tab" => Directive::Tab { title: rest.trim().to_owned() },
        _ => Directive::Unknown { info: directive.info.clone() },
    })
}

fn is_tab(node: Node) -> bool {
    matches!(directive(node), Some(Directive::Tab { .. }))
}

fn follows_a_tab(node: Node) -> bool {
    is_tab(node) && node.parent().is_some_and(is_tab)
}

struct Reader<'r, 's> {
    source: &'r mut Source<'s>,
    file: &'r str,
    lines: Vec<&'r str>,
    anchors: Anchorizer,
}

impl Reader<'_, '_> {
    fn blocks<'a>(&mut self, nodes: impl Iterator<Item = Node<'a>>) -> Vec<Block> {
        let mut blocks = Vec::new();
        let mut sanitizer = Sanitizer::default();
        for node in nodes {
            if let NodeValue::HtmlBlock(html) = &node.data().value {
                let value = sanitizer.fragment(&html.literal, line(node), self);
                let value = value.trim();
                if !value.is_empty() {
                    blocks.push(Block::Html { value: value.to_owned() });
                }
            } else if !sanitizer.is_removing() {
                self.block(node, &mut blocks);
            }
        }
        self.source.complete &= !sanitizer.is_removing();
        sanitizer.finish(self);
        blocks
    }

    fn block(&mut self, node: Node, blocks: &mut Vec<Block>) {
        if let Some(directive) = directive(node) {
            self.directive(node, directive, blocks);
            return;
        }
        match &node.data().value {
            NodeValue::Paragraph => self.paragraph(node, blocks),
            NodeValue::Heading(heading) => {
                let children = self.inlines(node);
                let anchor = self.anchor(&children);
                blocks.push(Block::Heading { level: heading.level, anchor, children });
            }
            NodeValue::List(list) => blocks.push(self.list(node, list)),
            NodeValue::Table(_) => blocks.push(self.table(node)),
            NodeValue::CodeBlock(code) => {
                let info = code.info.trim();
                let (language, rest) = info.split_once(char::is_whitespace).unwrap_or((info, ""));
                if !rest.is_empty() {
                    let message =
                        format!("{:?} after the code language is not shown", rest.trim_start());
                    self.report(Diagnostic::warning(self.position(node), message));
                }
                blocks.push(Block::Code {
                    language: Some(language.to_owned()).filter(|language| !language.is_empty()),
                    value: code.literal.strip_suffix('\n').unwrap_or(&code.literal).to_owned(),
                });
            }
            NodeValue::ThematicBreak(_) => {
                blocks.push(Block::Html { value: "<hr>".to_owned() });
            }
            NodeValue::Alert(alert) => {
                let Some(kind) = note_kind(alert.alert_type) else {
                    self.unknown(node, &node.data().value);
                    return;
                };
                if alert.title.is_some() {
                    self.error(
                        node,
                        "a note cannot have its own title",
                        "move the title into the text",
                    );
                }
                blocks.push(Block::Note { kind, children: self.blocks(node.children()) });
            }
            NodeValue::BlockQuote => {
                self.error(
                    node,
                    "block quotes are not supported",
                    "use a note: [!NOTE], [!TIP], [!IMPORTANT], [!WARNING] or [!CAUTION]",
                );
                blocks.extend(self.blocks(node.children()));
            }
            NodeValue::FrontMatter(_) => {
                self.error(
                    node,
                    "front matter is not supported",
                    "write the title as a level 1 heading: # Title",
                );
            }
            other => self.unknown(node, other),
        }
    }

    fn paragraph(&mut self, node: Node, blocks: &mut Vec<Block>) {
        let mut children = self.inlines(node);
        if let [Inline::Image { src, alt }] = children.as_mut_slice() {
            blocks.push(Block::Image { src: std::mem::take(src), alt: std::mem::take(alt) });
        } else if !children.is_empty() {
            blocks.push(Block::Paragraph { children });
        }
    }

    fn anchor(&mut self, heading: &[Inline]) -> String {
        let text = plain_text(heading);
        let text = text.trim();
        let has_letters = text.contains(char::is_alphanumeric);
        self.anchors.anchorize(if has_letters { text } else { ANCHOR_OF_HEADING_WITHOUT_LETTERS })
    }

    fn list(&mut self, node: Node, list: &NodeList) -> Block {
        let ordered = list.list_type == ListType::Ordered;
        if ordered && list.start != 1 {
            let message = format!("the list starts at {} but is shown from 1", list.start);
            self.report(Diagnostic::warning(self.position(node), message));
        }
        let items = node.children().map(|item| ListItem { children: self.blocks(item.children()) });
        Block::List { ordered, items: items.collect() }
    }

    fn table(&mut self, table: Node) -> Block {
        let rows = table.children().map(|row| {
            let header = matches!(&row.data().value, NodeValue::TableRow(row) if row.header);
            row.children().map(|cell| self.cell(cell, header)).collect()
        });
        Block::Table { rows: rows.collect() }
    }

    fn cell(&mut self, node: Node, header: bool) -> Cell {
        let mut children = Vec::new();
        self.paragraph(node, &mut children);
        Cell { header, colspan: 1, rowspan: 1, children }
    }

    fn directive(&mut self, node: Node, directive: Directive, blocks: &mut Vec<Block>) {
        match directive {
            Directive::Tabs => blocks.push(self.tabs(node)),
            Directive::Tab { .. } => {
                self.error(
                    node,
                    ":::tab must be inside :::tabs",
                    "write one ::: after the last tab, or use ::::tabs to close each tab with :::",
                );
                blocks.extend(self.tab_and_following(node).into_iter().flat_map(|t| t.children));
            }
            Directive::Unknown { info } => {
                if info.is_empty() {
                    self.error(node, "::: does not close anything", "remove this line");
                } else {
                    let message = format!("unknown block :::{info}");
                    self.error(node, &message, "only :::tabs is supported");
                }
                blocks.extend(self.blocks(node.children()));
            }
        }
    }

    fn tabs(&mut self, node: Node) -> Block {
        if !self.is_closed(node) {
            self.error(node, ":::tabs is not closed", "end the tabs with the same number of :");
        }
        if node.first_child().is_none() {
            self.error(node, ":::tabs has no :::tab", "start a tab with :::tab <title>");
        }
        let mut tabs = Vec::new();
        for child in node.children() {
            if is_tab(child) {
                tabs.extend(self.tab_and_following(child));
            } else {
                self.source.complete = false;
                self.error(
                    child,
                    "only :::tab can be directly inside :::tabs",
                    "start a tab with :::tab <title>",
                );
            }
        }
        Block::Tabs { tabs }
    }

    fn tab_and_following(&mut self, first: Node) -> Vec<Tab> {
        let mut tabs = Vec::new();
        let mut waiting = vec![first];
        while let Some(node) = waiting.pop() {
            if let Some(Directive::Tab { title }) = directive(node) {
                if title.is_empty() {
                    self.error(node, ":::tab has no title", "write :::tab <title>");
                }
                let children = self.blocks(node.children().filter(|child| !is_tab(child)));
                tabs.push(Tab { title, children });
            }
            waiting.extend(node.reverse_children().filter(|child| is_tab(child)));
        }
        tabs
    }

    fn is_closed(&self, node: Node) -> bool {
        let data = node.data();
        let NodeValue::BlockDirective(directive) = &data.value else {
            return false;
        };
        let last = self.lines.get(data.sourcepos.end.line - 1).map_or("", |line| line.trim_end());
        let before = last.trim_end_matches(':');
        data.sourcepos.end.line > data.sourcepos.start.line
            && last.len() - before.len() >= directive.fence_length
            && before.chars().all(|c| c.is_whitespace() || c == '>')
    }

    fn inlines(&mut self, parent: Node) -> Vec<Inline> {
        let mut inlines = Vec::new();
        let mut sanitizer = Sanitizer::default();
        let mut last_character = None;
        for node in parent.children() {
            if let NodeValue::Text(text) = &node.data().value {
                let text: String = last_character.into_iter().chain(text.chars()).collect();
                last_character = text.chars().last();
                for _ in 0..count_broken_links(&text) {
                    self.report(
                        Diagnostic::warning(
                            self.position(node),
                            "this text looks like a link but is not one",
                        )
                        .suggest("check the address, or write code between backticks"),
                    );
                }
            } else {
                last_character = None;
            }
            if let NodeValue::HtmlInline(html) = &node.data().value {
                let value = sanitizer.fragment(html, line(node), self);
                if !value.is_empty() {
                    inlines.push(Inline::Html { value });
                }
            } else if !sanitizer.is_removing() {
                self.inline(node, &mut inlines);
            }
        }
        sanitizer.finish(self);
        inlines
    }

    fn inline(&mut self, node: Node, inlines: &mut Vec<Inline>) {
        match &node.data().value {
            NodeValue::Text(text) => push_text(inlines, text),
            NodeValue::SoftBreak => push_text(inlines, " "),
            NodeValue::LineBreak => inlines.push(Inline::Break {}),
            NodeValue::Code(code) => inlines.push(Inline::Code { value: code.literal.clone() }),
            NodeValue::Emph(_) => {
                inlines.push(Inline::Emphasis { children: self.inlines(node) });
            }
            NodeValue::Strong(_) => inlines.push(Inline::Strong { children: self.inlines(node) }),
            NodeValue::Link(link) => self.link(node, link, inlines),
            NodeValue::Image(image) => self.image(node, image, inlines),
            other => self.unknown(node, other),
        }
    }

    fn link(&mut self, node: Node, link: &NodeLink, inlines: &mut Vec<Inline>) {
        self.check_title(node, link);
        let children = self.inlines(node);
        let source = self.position(node);
        match self.source.link_target(self.file, &link.url) {
            Ok(target) => {
                if matches!(target, Ref::External { .. }) && children.is_empty() {
                    self.error(node, "an external link needs text", "write [text](url)");
                }
                self.check_site_url(&link.url, &source);
                inlines.push(Inline::Link { target, children, source });
            }
            Err(error) => {
                self.bad_target(source, error);
                for child in children {
                    match child {
                        Inline::Text { value } => push_text(inlines, &value),
                        other => inlines.push(other),
                    }
                }
            }
        }
    }

    fn image(&mut self, node: Node, image: &NodeLink, inlines: &mut Vec<Inline>) {
        self.check_title(node, image);
        let alt = plain_text(&self.inlines(node));
        match self.source.copy_image(self.file, &image.url) {
            Ok(src) => inlines.push(Inline::Image { src, alt }),
            Err(error) => self.bad_target(self.position(node), error),
        }
    }

    fn check_title(&mut self, node: Node, link: &NodeLink) {
        if !link.title.is_empty() {
            let message = format!("the title {:?} is not shown", link.title);
            self.report(Diagnostic::warning(self.position(node), message));
        }
    }

    fn check_site_url(&mut self, url: &str, source: &SourcePos) {
        if suds_link::is_site_url(url) {
            let warning = Diagnostic::warning(
                source.clone(),
                "the link always opens docs.silabs.com, whatever docspace is being read",
            );
            self.report(match suds_link::parse_site_url(url) {
                Some(address) => warning.suggest(format!("use {address}")),
                None => warning,
            });
        }
    }

    fn bad_target(&mut self, source: SourcePos, error: BadTarget) {
        let mut diagnostic = Diagnostic::error(source, error.message);
        diagnostic.suggestion = error.suggestion.map(str::to_owned);
        self.report(diagnostic);
    }

    fn unknown(&mut self, node: Node, value: &NodeValue) {
        self.source.complete = false;
        let message = format!("{} is not supported", value.xml_node_name());
        self.report(Diagnostic::error(self.position(node), message));
    }

    fn error(&mut self, node: Node, message: &str, suggestion: &str) {
        self.report(Diagnostic::error(self.position(node), message).suggest(suggestion));
    }

    fn report(&mut self, diagnostic: Diagnostic) {
        self.source.diagnostics.push(diagnostic);
    }

    fn position(&self, node: Node) -> SourcePos {
        SourcePos { file: self.file.to_owned(), line: line(node) }
    }
}

impl Report for Reader<'_, '_> {
    fn problem(&mut self, line: u32, problem: Problem) {
        let source = SourcePos { file: self.file.to_owned(), line };
        self.report(match problem {
            Problem::RemovedTag(tag) => {
                Diagnostic::warning(source, format!("HTML tag <{tag}> was removed"))
            }
            Problem::RemovedAttribute { tag, name } => {
                Diagnostic::warning(source, format!("HTML attribute {name} of <{tag}> was removed"))
            }
            Problem::Image => Diagnostic::error(source, "HTML images are not supported")
                .suggest("write ![description](path)"),
            Problem::UnknownMarkup(markup) => {
                Diagnostic::error(source, format!("HTML {markup} is not supported"))
            }
            Problem::Incomplete => {
                Diagnostic::error(source, "the HTML ends in the middle of a tag or comment")
            }
            Problem::NotClosed(tag) => Diagnostic::error(source, format!("<{tag}> is not closed")),
            Problem::NotOpened(tag) => {
                Diagnostic::error(source, format!("</{tag}> does not close anything"))
            }
            Problem::WrongOrder { closed, open } => {
                Diagnostic::error(source, format!("</{closed}> comes before </{open}>"))
            }
        });
    }

    fn allows_link(&mut self, line: u32, url: &str) -> bool {
        let source = SourcePos { file: self.file.to_owned(), line };
        match self.source.link_target(self.file, url) {
            Ok(Ref::External { .. }) => {
                self.check_site_url(url, &source);
                true
            }
            Ok(_) => {
                self.report(
                    Diagnostic::error(source, "HTML links can only open external URLs")
                        .suggest("write [text](address)"),
                );
                false
            }
            Err(error) => {
                self.bad_target(source, error);
                false
            }
        }
    }
}

fn line(node: Node) -> u32 {
    u32::try_from(node.data().sourcepos.start.line).unwrap_or(u32::MAX)
}

fn note_kind(alert: AlertType) -> Option<NoteKind> {
    Some(match alert {
        AlertType::Note => NoteKind::Note,
        AlertType::Tip => NoteKind::Tip,
        AlertType::Important => NoteKind::Important,
        AlertType::Warning => NoteKind::Warning,
        AlertType::Caution => NoteKind::Danger,
        _ => return None,
    })
}

fn count_broken_links(text: &str) -> usize {
    text.matches("](").count() + text.matches("][").count()
}

fn push_text(inlines: &mut Vec<Inline>, text: &str) {
    if let Some(Inline::Text { value }) = inlines.last_mut() {
        value.push_str(text);
    } else if !text.is_empty() {
        inlines.push(Inline::Text { value: text.to_owned() });
    }
}
