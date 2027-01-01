use std::collections::BTreeSet;

use docbinder_model::{Block, Id, Inline, ListItem, NoteKind, SourcePos};

use super::Source;
use super::pages::{Page, Targets, is_section};
use super::problems::Problems;
use super::xml::{Node, element, elements, is_generated, is_topic, plain, topics};
use crate::Diagnostic;
use crate::address::{self, BadTarget};
use crate::assets::Assets;
use crate::files;
use crate::flow::{Flow, Line, as_code, label};

const HIDDEN: &[&str] =
    &["data", "data-about", "draft-comment", "indexterm", "prolog", "sort-as", "titlealts"];

const BOXES: &[&str] = &[
    "abstract",
    "bodydiv",
    "conbodydiv",
    "div",
    "figgroup",
    "info",
    "itemgroup",
    "p",
    "refbodydiv",
    "sectiondiv",
    "shortdesc",
    "stepresult",
    "steptroubleshooting",
    "stepxmp",
    "tutorialinfo",
];

const BODIES: &[&str] = &["body", "conbody", "refbody", "taskbody"];

pub(super) struct Reader<'a, 'r> {
    pub(super) source: &'r Source<'r>,
    pub(super) targets: &'r Targets<'a>,
    pub(super) missing_keys: &'r BTreeSet<String>,
    pub(super) docleaf: &'r Id,
    pub(super) page: &'r Page<'a>,
    pub(super) problems: &'r mut Problems,
    pub(super) assets: &'r mut Assets,
    pub(super) topic: &'a str,
    pub(super) level: u8,
}

impl<'a> Reader<'a, '_> {
    pub(super) fn page(&mut self) -> Vec<Block> {
        let mut blocks = Vec::new();
        for (index, topic) in topics(self.page.root).into_iter().enumerate() {
            self.topic(topic, if index == 0 { 1 } else { 2 }, &mut blocks);
        }
        blocks
    }

    fn topic(&mut self, node: Node<'a>, level: u8, blocks: &mut Vec<Block>) {
        if !is_topic(node) {
            return self.unsupported(node);
        }
        self.level = level;
        self.topic = node.attribute("id").unwrap_or_default();
        let anchor = self.targets.heading(node);
        let children = element(node, "title").map(|title| self.inlines(title)).unwrap_or_default();
        blocks.push(Block::Heading { level: level.min(6), anchor, children });
        for child in elements(node) {
            let name = child.tag_name().name();
            if BODIES.contains(&name) {
                blocks.extend(self.children(child));
            } else if name == "related-links" {
                blocks.extend(self.related_links(child));
            } else if is_topic(child) {
                self.topic(child, level.saturating_add(1), blocks);
            } else if matches!(name, "abstract" | "shortdesc") {
                blocks.extend(self.flow(std::iter::once(child)));
            } else if name != "title" && !HIDDEN.contains(&name) {
                self.unsupported(child);
            }
        }
    }

    pub(super) fn children(&mut self, node: Node<'a>) -> Vec<Block> {
        self.flow(node.children())
    }

    fn flow(&mut self, nodes: impl Iterator<Item = Node<'a>>) -> Vec<Block> {
        let mut flow = Flow::default();
        for node in nodes {
            self.add(node, &mut flow);
        }
        flow.finish().into_iter().map(image_alone).collect()
    }

    fn add(&mut self, node: Node<'a>, flow: &mut Flow) {
        if self.inline(node, &mut flow.line) {
            return;
        }
        flow.end_paragraph();
        let blocks = &mut flow.blocks;
        let name = node.tag_name().name();
        match name {
            _ if BOXES.contains(&name) => blocks.extend(self.children(node)),
            _ if is_section(node) => self.section(node, blocks),
            "ul" | "sl" | "choices" | "steps-unordered" => self.list(node, false, blocks),
            "ol" | "steps" | "substeps" => self.list(node, true, blocks),
            "dl" | "parml" => blocks.push(self.definitions(node)),
            "cmd" => blocks.push(self.command(node)),
            "note" => blocks.push(self.note(node)),
            "codeblock" | "pre" | "screen" | "msgblock" => blocks.push(self.code_block(node)),
            "lines" => {
                let children = self.lines(node);
                blocks.push(Block::Paragraph { children });
            }
            "fig" => {
                self.caption(node, blocks);
                blocks.extend(self.after_caption(node));
            }
            "table" => {
                self.caption(node, blocks);
                let has_row_headers = node.attribute("rowheader") == Some("firstcol");
                for child in elements(node) {
                    match child.tag_name().name() {
                        "title" | "desc" => {}
                        "tgroup" => blocks.push(self.group(child, has_row_headers)),
                        _ => self.unsupported(child),
                    }
                }
            }
            "simpletable" | "choicetable" => {
                self.caption(node, blocks);
                blocks.push(self.simple_table(node));
            }
            "properties" => {
                self.caption(node, blocks);
                blocks.push(self.properties(node));
            }
            "image" => {
                if let Some((src, alt)) = self.image(node) {
                    blocks.push(Block::Image { src, alt });
                }
            }
            _ => self.unsupported(node),
        }
    }

    fn section(&mut self, node: Node<'a>, blocks: &mut Vec<Block>) {
        if let Some(title) = element(node, "title") {
            blocks.push(Block::Heading {
                level: self.level.saturating_add(1).min(6),
                anchor: self.targets.heading(node),
                children: self.inlines(title),
            });
        }
        blocks.extend(self.flow(node.children().filter(|child| !child.has_tag_name("title"))));
    }

    fn caption(&mut self, node: Node<'a>, blocks: &mut Vec<Block>) {
        if let Some(title) = element(node, "title") {
            let children = self.inlines(title);
            blocks.push(Block::Paragraph { children: vec![Inline::Strong { children }] });
        }
        if let Some(description) = element(node, "desc") {
            blocks.extend(self.children(description));
        }
    }

    fn after_caption(&mut self, node: Node<'a>) -> Vec<Block> {
        self.flow(
            node.children().filter(|child| !matches!(child.tag_name().name(), "title" | "desc")),
        )
    }

    fn list(&mut self, node: Node<'a>, ordered: bool, blocks: &mut Vec<Block>) {
        let mut items = Vec::new();
        for item in elements(node) {
            match item.tag_name().name() {
                "li" | "sli" | "choice" | "step" | "substep" => {
                    items.push(ListItem { children: self.children(item) });
                }
                "stepsection" => {
                    if !items.is_empty() {
                        if ordered && item.next_sibling_element().is_some() {
                            let message =
                                "the step numbers start again at 1 after this <stepsection>";
                            self.warning(item, message);
                        }
                        blocks.push(Block::List { ordered, items: std::mem::take(&mut items) });
                    }
                    blocks.extend(self.children(item));
                }
                name if HIDDEN.contains(&name) => {}
                _ => self.unsupported(item),
            }
        }
        if !items.is_empty() {
            blocks.push(Block::List { ordered, items });
        }
    }

    fn definitions(&mut self, node: Node<'a>) -> Block {
        let mut items = Vec::new();
        for entry in elements(node) {
            if !matches!(entry.tag_name().name(), "dlentry" | "plentry") {
                self.unsupported(entry);
                continue;
            }
            let mut children = Vec::new();
            for part in elements(entry) {
                match part.tag_name().name() {
                    "dt" | "pt" => {
                        let term = Inline::Strong { children: self.inlines(part) };
                        children.push(Block::Paragraph { children: vec![term] });
                    }
                    "dd" | "pd" => children.extend(self.children(part)),
                    _ => self.unsupported(part),
                }
            }
            items.push(ListItem { children });
        }
        Block::List { ordered: false, items }
    }

    fn command(&mut self, node: Node<'a>) -> Block {
        let importance = node.parent().and_then(|step| step.attribute("importance"));
        let mut line = Line::default();
        if let Some(text) = importance.and_then(|importance| match importance {
            "optional" => Some("Optional:"),
            "required" => Some("Required:"),
            _ => None,
        }) {
            let children = vec![Inline::Text { value: text.to_owned() }];
            line.push(Inline::Strong { children });
            line.push_text(" ");
        }
        self.inlines(node).into_iter().for_each(|child| line.push(child));
        Block::Paragraph { children: line.finish() }
    }

    fn note(&mut self, node: Node<'a>) -> Block {
        let mut children = Vec::new();
        let kind = match node.attribute("type").unwrap_or("note") {
            "tip" | "fastpath" => NoteKind::Tip,
            "attention" | "important" | "notice" | "remember" | "restriction" => {
                NoteKind::Important
            }
            "caution" | "warning" => NoteKind::Warning,
            "danger" => NoteKind::Danger,
            "other" => {
                children.extend(node.attribute("othertype").map(label));
                NoteKind::Note
            }
            _ => NoteKind::Note,
        };
        children.extend(self.children(node));
        Block::Note { kind, children }
    }

    fn code_block(&mut self, node: Node<'a>) -> Block {
        let mut value = String::new();
        self.code_text(node, &mut value);
        let language = node.has_tag_name("codeblock").then(|| node.attribute("outputclass"));
        let language = language.flatten().and_then(|classes| {
            classes.split_ascii_whitespace().find_map(|class| class.strip_prefix("language-"))
        });
        Block::Code {
            language: language.map(str::to_owned),
            value: value.trim_start_matches('\n').trim_end().to_owned(),
        }
    }

    fn code_text(&mut self, node: Node<'a>, value: &mut String) {
        for child in node.children() {
            let name = child.tag_name().name();
            if child.is_text() {
                value.push_str(child.text().unwrap_or_default());
            } else if !child.is_element() || HIDDEN.contains(&name) {
                continue;
            } else if name == "xref" {
                self.warning(child, "a link in a code block is shown as text");
                self.code_text(child, value);
            } else if name == "ph" || style(child).is_some() {
                self.code_text(child, value);
            } else {
                self.unsupported(child);
            }
        }
    }

    fn lines(&mut self, node: Node<'a>) -> Vec<Inline> {
        let mut line = Line::default();
        for child in node.children() {
            let Some(text) = child.text().filter(|_| child.is_text()) else {
                self.only_inline(child, &mut line);
                continue;
            };
            for (index, text) in text.split('\n').enumerate() {
                if index > 0 {
                    line.push(Inline::Break {});
                }
                line.push_text(text);
            }
        }
        let mut children = line.finish();
        while matches!(children.last(), Some(Inline::Break {})) {
            children.pop();
        }
        let start = children.iter().take_while(|child| matches!(child, Inline::Break {})).count();
        children.split_off(start)
    }

    fn related_links(&mut self, node: Node<'a>) -> Vec<Block> {
        let mut links = Vec::new();
        self.collect_links(node, &mut links);
        links.sort_by_key(|link| link.has_attribute("mapclass"));
        let mut items = Vec::new();
        for link in links {
            let text = element(link, "linktext").map(|text| self.inlines(text));
            let mut line = Line::default();
            self.link(link, text.unwrap_or_default(), &mut line);
            let mut children = vec![Block::Paragraph { children: line.finish() }];
            if let Some(text) = element(link, "desc")
                && !is_generated(link, "genshortdesc")
            {
                children.extend(self.children(text));
            }
            items.push(ListItem { children });
        }
        if items.is_empty() {
            return Vec::new();
        }
        vec![label("Related information"), Block::List { ordered: false, items }]
    }

    fn collect_links(&mut self, node: Node<'a>, links: &mut Vec<Node<'a>>) {
        for child in elements(node) {
            match child.tag_name().name() {
                "linkpool" | "linklist" => self.collect_links(child, links),
                "link" => {
                    let is_from_menu = child.has_attribute("mapclass")
                        && child.attribute("role") != Some("friend");
                    if !is_from_menu {
                        links.push(child);
                    }
                }
                name if HIDDEN.contains(&name) => {}
                _ => self.unsupported(child),
            }
        }
    }

    pub(super) fn inlines(&mut self, node: Node<'a>) -> Vec<Inline> {
        self.line(node).finish()
    }

    fn line(&mut self, node: Node<'a>) -> Line {
        let mut line = Line::default();
        for child in node.children() {
            self.only_inline(child, &mut line);
        }
        line
    }

    fn only_inline(&mut self, node: Node<'a>, line: &mut Line) {
        if self.inline(node, line) {
            return;
        }
        if node.has_tag_name("image") {
            self.inline_image(node, line);
        } else {
            self.unsupported(node);
        }
    }

    fn inline_image(&mut self, node: Node<'a>, line: &mut Line) {
        if let Some((src, alt)) = self.image(node) {
            line.push(Inline::Image { src, alt });
        }
    }

    fn inline(&mut self, node: Node<'a>, line: &mut Line) -> bool {
        if !node.is_element() {
            line.push_text(node.text().filter(|_| node.is_text()).unwrap_or_default());
            return true;
        }
        self.check_reused(node);
        let name = node.tag_name().name();
        if HIDDEN.contains(&name) {
            return true;
        }
        match name {
            "xref" => {
                let mut children = Line::default();
                for child in node.children() {
                    if child.has_tag_name("desc") {
                        if !is_generated(node, "genshortdesc") {
                            self.warning(child, "the <desc> of a link is not shown");
                        }
                    } else {
                        self.only_inline(child, &mut children);
                    }
                }
                self.link(node, children.finish(), line);
            }
            "image" if node.attribute("placement") != Some("break") => {
                self.inline_image(node, line);
            }
            _ => {
                let Some(style) = style(node) else { return false };
                let children = self.styled(node, style);
                if node.has_attribute("href") {
                    self.link(node, children, line);
                } else {
                    children.into_iter().for_each(|child| line.push(child));
                }
            }
        }
        true
    }

    fn styled(&mut self, node: Node<'a>, style: Style) -> Vec<Inline> {
        let children =
            if node.has_tag_name("menucascade") { self.menu_path(node) } else { self.line(node).0 };
        let text = |value: &str| Inline::Text { value: value.to_owned() };
        match style {
            Style::Plain => children,
            _ if children.is_empty() => children,
            Style::Strong => vec![Inline::Strong { children }],
            Style::Emphasis => vec![Inline::Emphasis { children }],
            Style::Code(before, after) => code(before, children, after),
            Style::Text(before, after) => {
                [vec![text(before)], children, vec![text(after)]].concat()
            }
            Style::Html(tag) => {
                let tag = |start: &str| vec![Inline::Html { value: format!("{start}{tag}>") }];
                [tag("<"), children, tag("</")].concat()
            }
        }
    }

    fn menu_path(&mut self, node: Node<'a>) -> Vec<Inline> {
        let mut line = Line::default();
        for child in elements(node) {
            if !line.0.is_empty() {
                line.push_text(" > ");
            }
            self.only_inline(child, &mut line);
        }
        line.0
    }

    fn image(&mut self, node: Node<'a>) -> Option<(String, String)> {
        let Some(href) = node.attribute("href") else {
            let is_reported =
                node.attribute("keyref").is_some_and(|key| self.missing_keys.contains(key));
            if !is_reported {
                self.error(node, "the image has no address");
            }
            return None;
        };
        let alt = element(node, "alt").map(plain);
        let alt = alt.or_else(|| node.attribute("alt").map(str::to_owned)).unwrap_or_default();
        match self.copy_image(href) {
            Ok(src) => Some((src, alt)),
            Err(error) => {
                let place = self.place(node);
                let uri = files::join(files::parent(self.page.uri), href);
                let file = self.source.file(uri.as_deref().unwrap_or(href));
                self.problems.missing_file(&file, error.at(place));
                None
            }
        }
    }

    fn copy_image(&mut self, href: &str) -> Result<String, BadTarget> {
        if address::scheme(href).is_some() {
            return Err(BadTarget::new(format!("image {href:?} is not in the docleaf"))
                .suggest("save the image next to the topic and use a relative path"));
        }
        let uri = files::join(files::parent(self.page.uri), href);
        let path = uri
            .and_then(|uri| self.source.path(&uri))
            .ok_or_else(|| BadTarget::new(format!("image {href:?} does not exist")))?;
        self.assets.add_image(self.source.root, &path, href)?;
        Ok(path)
    }

    fn check_reused(&mut self, node: Node<'a>) {
        for name in ["conref", "conkeyref"] {
            if let Some(value) = node.attribute(name) {
                let message = format!("cannot find the content that {name}={value:?} reuses");
                let error = Diagnostic::error(self.place(node), message);
                self.problems.add_if_not_logged(error);
            }
        }
    }

    pub(super) fn place(&self, node: Node) -> SourcePos {
        self.source.place(node)
    }

    pub(super) fn unsupported(&mut self, node: Node<'a>) {
        self.error(node, format!("<{}> is not supported", node.tag_name().name()));
    }

    fn error(&mut self, node: Node, message: impl Into<String>) {
        self.problems.lost_content(Diagnostic::error(self.source.place(node), message));
    }

    pub(super) fn warning(&mut self, node: Node, message: &str) {
        self.problems.add(Diagnostic::warning(self.source.place(node), message));
    }
}

#[derive(Clone, Copy)]
enum Style {
    Plain,
    Strong,
    Emphasis,
    Code(&'static str, &'static str),
    Text(&'static str, &'static str),
    Html(&'static str),
}

fn style(node: Node) -> Option<Style> {
    Some(match node.tag_name().name() {
        "keyword" | "linktext" | "menucascade" | "ph" | "shortcut" | "text" | "wintitle" => {
            Style::Plain
        }
        "b" | "uicontrol" => Style::Strong,
        "cite" | "i" | "term" | "varname" => Style::Emphasis,
        "apiname" | "cmdname" | "codeph" | "delim" | "filepath" | "kwd" | "markupname"
        | "msgnum" | "msgph" | "oper" | "option" | "parmname" | "sep" | "synph"
        | "systemoutput" | "tt" | "userinput" | "var" | "xmlnsname" => Style::Code("", ""),
        "numcharref" => Style::Code("&#", ";"),
        "parameterentity" => Style::Code("%", ";"),
        "textentity" => Style::Code("&", ";"),
        "xmlatt" => Style::Code("@", ""),
        "xmlelement" => Style::Code("<", ">"),
        "xmlpi" => Style::Code("<?", "?>"),
        "q" => Style::Text("“", "”"),
        "tm" => Style::Text(
            "",
            match node.attribute("tmtype") {
                Some("reg") => "®",
                Some("service") => "℠",
                _ => "™",
            },
        ),
        "line-through" => Style::Html("s"),
        "sub" => Style::Html("sub"),
        "sup" => Style::Html("sup"),
        "u" => Style::Html("u"),
        _ => return None,
    })
}

fn code(before: &str, children: Vec<Inline>, after: &str) -> Vec<Inline> {
    let mark = |value: &str| (!value.is_empty()).then(|| Inline::Code { value: value.to_owned() });
    let parts = mark(before).into_iter().chain(as_code(children)).chain(mark(after));
    let mut merged: Vec<Inline> = Vec::new();
    for part in parts {
        match (merged.last_mut(), part) {
            (Some(Inline::Code { value: last }), Inline::Code { value }) => last.push_str(&value),
            (_, part) => merged.push(part),
        }
    }
    merged
}

fn image_alone(block: Block) -> Block {
    match block {
        Block::Paragraph { children } => match <[Inline; 1]>::try_from(children) {
            Ok([Inline::Image { src, alt }]) => Block::Image { src, alt },
            Ok(children) => Block::Paragraph { children: children.into() },
            Err(children) => Block::Paragraph { children },
        },
        block => block,
    }
}

pub(super) fn description(topic: Node) -> Option<String> {
    let description = element(topic, "shortdesc")
        .or_else(|| element(element(topic, "abstract")?, "shortdesc"))
        .map(plain)?;
    (!description.is_empty()).then_some(description)
}
