use std::sync::LazyLock;

use regex_lite::Regex;
use suds_model::{Block, Cell, Id, Inline, ListItem, NoteKind, Ref, SourcePos};

use super::outline::Anchors;
use super::run;
use super::tag::TagFile;
use super::xml::{Node, element, elements, plain, raw_text};
use crate::address::{self, BadTarget};
use crate::{Diagnostic, MAX_DEPTH, html};

pub(super) struct Reader<'a, 'r> {
    pub(super) anchors: &'r Anchors<'a>,
    pub(super) inline_parameters: Vec<Node<'a>>,
    pub(super) diagnostics: Vec<Diagnostic>,
    pub(super) is_complete: bool,
    docleaf: &'r Id,
    tags: &'r [TagFile],
    place: SourcePos,
    level: u8,
}

pub(super) struct Row<'a> {
    pub(super) cells: Vec<String>,
    pub(super) description: Vec<Node<'a>>,
}

pub(super) fn label(text: &str) -> Block {
    let children = vec![Inline::Text { value: text.to_owned() }];
    Block::Paragraph { children: vec![Inline::Strong { children }] }
}

pub(super) fn table<'a>(names: &[&str], rows: Vec<Row<'a>>, reader: &mut Reader<'a, '_>) -> Block {
    let mut table = vec![header(names)];
    for row in rows {
        let code = row.cells.into_iter().map(|value| {
            let has_text = !value.is_empty();
            cell(has_text.then_some(Inline::Code { value }).into_iter().collect())
        });
        let mut cells: Vec<_> = code.collect();
        cells.push(reader.description_cell(row.description));
        table.push(cells);
    }
    Block::Table { rows: table }
}

fn header(names: &[&str]) -> Vec<Cell> {
    let names = names.iter().chain(&["Description"]);
    names
        .map(|name| {
            let text = Inline::Text { value: (*name).to_owned() };
            Cell { header: true, ..cell(vec![text]) }
        })
        .collect()
}

fn cell(children: Vec<Inline>) -> Cell {
    let children =
        if children.is_empty() { Vec::new() } else { vec![Block::Paragraph { children }] };
    Cell { header: false, colspan: 1, rowspan: 1, children }
}

#[derive(Default)]
struct Flow {
    blocks: Vec<Block>,
    line: Line,
}

impl Flow {
    fn end_paragraph(&mut self) {
        let children = std::mem::take(&mut self.line).finish();
        if !children.is_empty() {
            self.blocks.push(Block::Paragraph { children });
        }
    }

    fn finish(mut self) -> Vec<Block> {
        self.end_paragraph();
        self.blocks
    }
}

#[derive(Default)]
struct Line(Vec<Inline>);

impl Line {
    fn push_text(&mut self, text: &str) {
        let mut ends_with_space = match self.0.last() {
            Some(Inline::Text { value }) => value.ends_with(' '),
            Some(Inline::Break {}) | None => true,
            Some(_) => false,
        };
        let mut value = String::new();
        for c in text.chars() {
            let is_space = c.is_ascii_whitespace();
            if !is_space {
                value.push(c);
            } else if !ends_with_space {
                value.push(' ');
            }
            ends_with_space = is_space;
        }
        if value.is_empty() {
            return;
        }
        match self.0.last_mut() {
            Some(Inline::Text { value: last }) => last.push_str(&value),
            _ => self.0.push(Inline::Text { value }),
        }
    }

    fn push(&mut self, inline: Inline) {
        match inline {
            Inline::Text { value } => self.push_text(&value),
            other => self.0.push(other),
        }
    }

    fn finish(mut self) -> Vec<Inline> {
        if let Some(Inline::Text { value }) = self.0.last_mut() {
            value.truncate(value.trim_end_matches(' ').len());
            if value.is_empty() {
                self.0.pop();
            }
        }
        self.0
    }
}

impl<'a, 'r> Reader<'a, 'r> {
    pub(super) fn new(
        docleaf: &'r Id,
        anchors: &'r Anchors<'a>,
        tags: &'r [TagFile],
        place: SourcePos,
    ) -> Self {
        Self {
            anchors,
            inline_parameters: Vec::new(),
            diagnostics: Vec::new(),
            is_complete: true,
            docleaf,
            tags,
            place,
            level: 1,
        }
    }

    pub(super) fn start(&mut self, place: &SourcePos, level: u8) {
        self.place = place.clone();
        self.level = level;
    }

    pub(super) fn blocks(&mut self, node: Node<'a>) -> Vec<Block> {
        if is_deeper_than(MAX_DEPTH, node) {
            self.error("the content is nested too deeply".to_owned());
            return Vec::new();
        }
        self.children(node)
    }

    fn children(&mut self, node: Node<'a>) -> Vec<Block> {
        self.flow(node.children())
    }

    fn flow(&mut self, nodes: impl Iterator<Item = Node<'a>>) -> Vec<Block> {
        let mut flow = Flow::default();
        for node in nodes {
            self.add(node, &mut flow);
        }
        flow.finish()
    }

    fn add(&mut self, node: Node<'a>, flow: &mut Flow) {
        if self.inline(node, &mut flow.line) {
            return;
        }
        flow.end_paragraph();
        let blocks = &mut flow.blocks;
        match node.tag_name().name() {
            "para" | "parblock" | "copydoc" => blocks.extend(self.children(node)),
            "sect1" | "sect2" | "sect3" | "sect4" | "sect5" | "sect6" => {
                let depth = node.tag_name().name().as_bytes()[4] - b'0';
                if let Some(title) = element(node, "title") {
                    blocks.push(self.heading(node, title, depth));
                }
                blocks.extend(self.after_title(node));
            }
            "heading" => {
                let depth = node.attribute("level").and_then(|level| level.parse().ok());
                blocks.push(self.heading(node, node, depth.unwrap_or(1)));
            }
            "itemizedlist" => blocks.push(self.list(node, false)),
            "orderedlist" => blocks.push(self.list(node, true)),
            "table" => self.table(node, blocks),
            "programlisting" => blocks.push(code_block(node)),
            "verbatim" => blocks.push(plain_code(node)),
            "preformatted" if node.children().all(|child| child.is_text()) => {
                blocks.push(plain_code(node));
            }
            "hruler" => blocks.push(Block::Html { value: "<hr>".to_owned() }),
            "simplesect" => self.simple_section(node, blocks),
            "xrefsect" => blocks.push(self.reminder(node)),
            "parameterlist" => self.parameter_list(node, blocks),
            _ => self.unsupported(node),
        }
    }

    fn after_title(&mut self, node: Node<'a>) -> Vec<Block> {
        self.flow(node.children().filter(|child| !child.has_tag_name("title")))
    }

    fn heading(&mut self, node: Node<'a>, title: Node<'a>, depth: u8) -> Block {
        Block::Heading {
            level: self.level.saturating_add(depth).min(6),
            anchor: self.anchors.node(node),
            children: self.inlines(title),
        }
    }

    fn list(&mut self, node: Node<'a>, ordered: bool) -> Block {
        if let Some(start) = node.attribute("start").filter(|start| *start != "1") {
            let message = format!("the list starts at {start} but is shown from 1");
            self.warning(message);
        }
        let mut items = Vec::new();
        for item in node.children().filter(|child| child.is_element()) {
            if item.has_tag_name("listitem") && item.attribute("override").is_none() {
                items.push(ListItem { children: self.children(item) });
            } else {
                self.unsupported(item);
            }
        }
        Block::List { ordered, items }
    }

    fn table(&mut self, node: Node<'a>, blocks: &mut Vec<Block>) {
        let mut rows = Vec::new();
        for child in node.children().filter(|child| child.is_element()) {
            match child.tag_name().name() {
                "caption" => {
                    let children = self.inlines(child);
                    blocks.push(Block::Paragraph { children });
                }
                "row" => {
                    let span = |entry: Node, name| {
                        entry.attribute(name).and_then(|span| span.parse().ok()).unwrap_or(1)
                    };
                    let entries = elements(child, "entry").map(|entry| Cell {
                        header: entry.attribute("thead") == Some("yes"),
                        colspan: span(entry, "colspan"),
                        rowspan: span(entry, "rowspan"),
                        children: self.children(entry),
                    });
                    rows.push(entries.collect());
                }
                _ => self.unsupported(child),
            }
        }
        blocks.push(Block::Table { rows });
    }

    fn simple_section(&mut self, node: Node<'a>, blocks: &mut Vec<Block>) {
        let kind = node.attribute("kind").unwrap_or_default();
        let note = match kind {
            "note" | "remark" => Some(NoteKind::Note),
            "attention" | "important" => Some(NoteKind::Important),
            "warning" => Some(NoteKind::Warning),
            _ => None,
        };
        if let Some(kind) = note {
            blocks.push(Block::Note { kind, children: self.children(node) });
            return;
        }
        let title = match kind {
            "author" | "authors" => "Author",
            "copyright" => "Copyright",
            "date" => "Date",
            "invariant" => "Invariant",
            "par" => "",
            "post" => "Postcondition",
            "pre" => "Precondition",
            "return" => "Returns",
            "see" => "See also",
            "since" => "Since",
            "version" => "Version",
            _ => return self.unsupported(node),
        };
        let continues = node.prev_sibling_element().is_some_and(|previous| {
            previous.has_tag_name("simplesect") && previous.attribute("kind") == Some(kind)
        });
        if kind == "par" {
            let children = element(node, "title").map(|title| self.inlines(title));
            if let Some(children) = children.filter(|children| !children.is_empty()) {
                blocks.push(Block::Paragraph { children: vec![Inline::Strong { children }] });
            }
        } else if !continues {
            blocks.push(label(title));
        }
        blocks.extend(self.after_title(node));
    }

    fn reminder(&mut self, node: Node<'a>) -> Block {
        let is_deprecated = node.attribute("id").is_some_and(|id| id.starts_with("deprecated_1"));
        let kind = if is_deprecated { NoteKind::Warning } else { NoteKind::Note };
        let title = element(node, "xreftitle").map(plain).unwrap_or_default();
        let mut children = vec![label(&title)];
        for description in elements(node, "xrefdescription") {
            children.extend(self.children(description));
        }
        Block::Note { kind, children }
    }

    fn parameter_list(&mut self, node: Node<'a>, blocks: &mut Vec<Block>) {
        let (title, name) = match node.attribute("kind") {
            Some("param") => ("Parameters", "Name"),
            Some("retval") => ("Return values", "Value"),
            _ => return self.unsupported(node),
        };
        let mut rows = Vec::new();
        for item in elements(node, "parameteritem") {
            let mut names = Vec::new();
            let mut direction = None;
            for name in elements(item, "parameternamelist")
                .flat_map(|names| names.children().filter(|name| name.is_element()))
            {
                if !name.has_tag_name("parametername") {
                    self.unsupported(name);
                    continue;
                }
                direction = direction.or(name.attribute("direction"));
                if !names.is_empty() {
                    names.push(Inline::Text { value: ", ".to_owned() });
                }
                names.extend(as_code(self.inlines(name)));
                if title == "Parameters" {
                    let written = plain(name);
                    self.inline_parameters.retain(|other| parameter_name(*other) != written);
                }
            }
            let description = elements(item, "parameterdescription").collect();
            rows.push((names, direction, description));
        }
        if title == "Parameters" {
            rows.extend(self.take_inline_parameters());
        }
        blocks.push(label(title));
        blocks.push(self.parameter_table(name, rows));
    }

    pub(super) fn remaining_parameters(&mut self) -> Vec<Block> {
        let rows = self.take_inline_parameters();
        if rows.is_empty() {
            return Vec::new();
        }
        vec![label("Parameters"), self.parameter_table("Name", rows)]
    }

    fn take_inline_parameters(&mut self) -> Vec<ParameterRow<'a>> {
        std::mem::take(&mut self.inline_parameters)
            .into_iter()
            .map(|parameter| {
                let name = vec![Inline::Code { value: parameter_name(parameter) }];
                (name, None, elements(parameter, "briefdescription").collect())
            })
            .collect()
    }

    fn parameter_table(&mut self, name: &str, rows: Vec<ParameterRow<'a>>) -> Block {
        let has_directions = rows.iter().any(|(_, direction, _)| direction.is_some());
        let mut table =
            vec![if has_directions { header(&[name, "Direction"]) } else { header(&[name]) }];
        for (names, direction, description) in rows {
            let mut cells = vec![cell(names)];
            if has_directions {
                let text = match direction {
                    Some("inout") => "in, out",
                    other => other.unwrap_or_default(),
                };
                let text = Inline::Text { value: text.to_owned() };
                cells.push(cell(direction.map(|_| text).into_iter().collect()));
            }
            cells.push(self.description_cell(description));
            table.push(cells);
        }
        Block::Table { rows: table }
    }

    fn description_cell(&mut self, description: Vec<Node<'a>>) -> Cell {
        let children = description.into_iter().flat_map(|part| self.blocks(part)).collect();
        Cell { children, ..cell(Vec::new()) }
    }

    fn inlines(&mut self, node: Node<'a>) -> Vec<Inline> {
        self.line(node).finish()
    }

    fn line(&mut self, node: Node<'a>) -> Line {
        let mut line = Line::default();
        for child in node.children() {
            if !self.inline(child, &mut line) {
                self.unsupported(child);
            }
        }
        line
    }

    fn inline(&mut self, node: Node<'a>, line: &mut Line) -> bool {
        if !node.is_element() {
            self.check_links_left_as_text(node);
            line.push_text(node.text().filter(|_| node.is_text()).unwrap_or_default());
            return true;
        }
        let name = node.tag_name().name();
        let html_tag = match name {
            "cite" | "del" | "ins" | "s" | "small" => Some(name),
            "strike" => Some("s"),
            "subscript" => Some("sub"),
            "superscript" => Some("sup"),
            "underline" => Some("u"),
            _ => None,
        };
        if let Some(tag) = html_tag {
            line.push(Inline::Html { value: format!("<{tag}>") });
            self.line(node).0.into_iter().for_each(|child| line.push(child));
            line.push(Inline::Html { value: format!("</{tag}>") });
            return true;
        }
        match name {
            "bold" => line.push(Inline::Strong { children: self.line(node).0 }),
            "emphasis" => line.push(Inline::Emphasis { children: self.line(node).0 }),
            "computeroutput" => {
                as_code(self.line(node).0).into_iter().for_each(|child| line.push(child));
            }
            "javadoccode" => line.push(Inline::Code { value: raw_text(node) }),
            "javadocliteral" => line.push_text(&raw_text(node)),
            "linebreak" => line.push(Inline::Break {}),
            "ulink" => self.external_link(node, line),
            "ref" => self.reference(node, line),
            "emoji" => {
                let character = node.attribute("unicode").and_then(html::decode_entity);
                match character {
                    Some(character) => line.push_text(&character),
                    None => self.unsupported(node),
                }
            }
            "anchor" | "docbookonly" | "indexentry" | "latexonly" | "manonly" | "rtfonly" => {}
            _ => match special_character(node) {
                Some(character) => line.push_text(&character),
                None => return false,
            },
        }
        true
    }

    fn external_link(&mut self, node: Node<'a>, line: &mut Line) {
        let url = node.attribute("url").unwrap_or_default();
        let children = self.inlines(node);
        let target = address::read(url).and_then(|target| {
            target.ok_or_else(|| {
                BadTarget::new(format!("{url:?} is not a full address"))
                    .suggest("use @ref, leaf://, space://, sym:// or a full URL")
            })
        });
        match target {
            Ok(target) => {
                self.diagnostics.extend(address::site_url_warning(url, &self.place));
                line.push(Inline::Link { target, children, source: self.place.clone() });
            }
            Err(error) => {
                self.diagnostics.push(error.at(self.place.clone()));
                children.into_iter().for_each(|child| line.push(child));
            }
        }
    }

    pub(super) fn check_title(&mut self, title: Node<'a>) {
        title.children().for_each(|part| self.check_links_left_as_text(part));
    }

    fn check_links_left_as_text(&mut self, node: Node<'a>) {
        static LINK: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\]\(<?((?:leaf|space|sym):[^\s)>]*)").expect("pattern is valid")
        });
        let is_code = || node.ancestors().any(|parent| parent.has_tag_name("computeroutput"));
        if !node.is_text() || !LINK.is_match(node.text().unwrap_or_default()) || is_code() {
            return;
        }
        let text: String = node.next_siblings().map(raw_text).collect();
        let starts_here = node.text().unwrap_or_default().len();
        for found in LINK.captures_iter(&text) {
            if found.get(0).is_none_or(|link| link.start() >= starts_here) {
                break;
            }
            let url = &found[1];
            let error = address::read(url).err().unwrap_or_else(|| {
                BadTarget::new(format!("Doxygen does not read {url:?} as a link"))
                    .suggest("write it as [text](address), and do not leave the text empty")
            });
            self.diagnostics.push(error.at(self.place.clone()));
        }
    }

    fn reference(&mut self, node: Node<'a>, line: &mut Line) {
        let children = self.inlines(node);
        let refid = node.attribute("refid");
        if let Some(external) = node.attribute("external") {
            let tag = run::tag_index(external).and_then(|index| self.tags.get(index));
            if let Some(target) = tag.zip(refid).and_then(|(tag, id)| tag.target(id)) {
                let target = target.clone();
                line.push(Inline::Link { target, children, source: self.place.clone() });
                return;
            }
            self.error(format!("the target of {:?} is not in its tag file", plain(node)));
        } else if let Some(target) = refid.and_then(|id| self.anchors.target(id)) {
            let target = Ref::Leaf {
                leaf: self.docleaf.clone(),
                page: Some(target.page.clone()),
                anchor: target.anchor.clone(),
            };
            line.push(Inline::Link { target, children, source: self.place.clone() });
            return;
        } else if refid != Some("") {
            self.warning(format!(
                "{:?} is not a link, because its target has no page",
                plain(node)
            ));
        }
        children.into_iter().for_each(|child| line.push(child));
    }

    fn unsupported(&mut self, node: Node) {
        let name = node.tag_name().name();
        self.error(format!("<{name}> in the Doxygen XML is not supported"));
    }

    fn error(&mut self, message: String) {
        self.is_complete = false;
        self.diagnostics.push(Diagnostic::error(self.place.clone(), message));
    }

    fn warning(&mut self, message: String) {
        self.diagnostics.push(Diagnostic::warning(self.place.clone(), message));
    }
}

type ParameterRow<'a> = (Vec<Inline>, Option<&'a str>, Vec<Node<'a>>);

fn parameter_name(parameter: Node) -> String {
    let name = element(parameter, "declname").or_else(|| element(parameter, "defname"));
    name.map(plain).unwrap_or_default()
}

fn is_deeper_than(limit: usize, node: Node) -> bool {
    node.children().any(|child| limit == 0 || is_deeper_than(limit - 1, child))
}

fn as_code(inlines: Vec<Inline>) -> Vec<Inline> {
    inlines
        .into_iter()
        .map(|inline| match inline {
            Inline::Text { value } => Inline::Code { value },
            Inline::Link { target, children, source } => {
                Inline::Link { target, children: as_code(children), source }
            }
            other => other,
        })
        .collect()
}

fn special_character(node: Node) -> Option<String> {
    if node.has_children() || node.attributes().len() > 0 || is_empty_paragraph(node) {
        return None;
    }
    let name = match node.tag_name().name() {
        "imaginary" => "image",
        "nonbreakablespace" => "nbsp",
        "registered" => "reg",
        "tm" | "trademark" => "trade",
        "umlaut" => "uml",
        name => name,
    };
    let name = name.replace("umlaut", "uml");
    html::decode_entity(&format!("&{name};"))
}

fn is_empty_paragraph(node: Node) -> bool {
    let written = &node.document().input_text()[node.range()];
    node.has_tag_name("para") && !written.ends_with("/>")
}

fn plain_code(node: Node) -> Block {
    let value = raw_text(node).trim_start_matches('\n').trim_end().to_owned();
    Block::Code { language: None, value }
}

fn code_block(node: Node) -> Block {
    let lines: Vec<String> = elements(node, "codeline")
        .map(|line| {
            line.descendants()
                .map(|part| if part.has_tag_name("sp") { " " } else { part_text(part) })
                .collect()
        })
        .collect();
    let language = node
        .attribute("filename")
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, extension)| extension.to_owned())
        .filter(|extension| !extension.is_empty());
    Block::Code { language, value: lines.join("\n") }
}

fn part_text<'a>(node: Node<'a>) -> &'a str {
    node.text().filter(|_| node.is_text()).unwrap_or_default()
}
