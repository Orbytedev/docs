mod inline;
mod table;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use suds_model::{Block, ListItem, NoteKind, Page, Tab};

use inline::{Lines, on_lines, one_line};

const UNCHANGED_IN_PATHS: &AsciiSet =
    &NON_ALPHANUMERIC.remove(b'/').remove(b'-').remove(b'_').remove(b'.');

const BLANK_LINE_IN_HTML: &str = "&#32;";

/// Renders the content of `page` as Markdown that the Markdown adapter can read
/// again, with internal links as `leaf://`, `space://` and `sym://` addresses.
///
/// Images point to `assets/` from the place of the page in the package,
/// `md/<id>.md`.
pub fn markdown(page: &Page) -> String {
    let directories_to_root = page.id.as_str().split('/').count();
    let writer = Writer { assets: "../".repeat(directories_to_root) + "assets/" };
    writer.blocks(&page.content) + "\n"
}

struct Writer {
    assets: String,
}

impl Writer {
    fn blocks(&self, blocks: &[Block]) -> String {
        let mut written = Vec::new();
        let mut previous_list = None;
        for block in blocks {
            let block = if let Block::List { ordered, items } = block {
                let is_alternate = previous_list == Some((*ordered, false));
                previous_list = Some((*ordered, is_alternate));
                self.list(*ordered, is_alternate, items)
            } else {
                previous_list = None;
                self.block(block)
            };
            if !block.is_empty() {
                written.push(block);
            }
        }
        written.join("\n\n")
    }

    fn block(&self, block: &Block) -> String {
        match block {
            Block::Heading { level, anchor: _, children } => {
                heading(*level, &self.inlines(children, Lines::One))
            }
            Block::Paragraph { children } => on_lines(&self.inlines(children, Lines::Many)),
            Block::List { ordered, items } => self.list(*ordered, false, items),
            Block::Table { rows } => self.table(rows),
            Block::Code { language, value } => code(value, language.as_deref().unwrap_or("")),
            Block::Image { src, alt } => self.image(src, alt),
            Block::Note { kind, children } => {
                let text = format!("[!{}]\n{}", note(*kind), self.blocks(children));
                prefix_lines(text.trim_end(), "> ", "> ")
            }
            Block::Tabs { tabs } => self.tabs(tabs),
            Block::Symbol { name, kind: _, anchor: _, signature, chip, children } => {
                let mut parts = vec![heading(SYMBOL_LEVEL, &inline::text(name))];
                parts.extend(chip.as_ref().map(|chip| format!("Chip: {chip}")));
                parts.push(code(signature, "c"));
                parts.push(self.blocks(children));
                parts.retain(|part| !part.is_empty());
                parts.join("\n\n")
            }
            Block::Html { value } => without_blank_lines(value),
        }
    }

    fn list(&self, ordered: bool, is_alternate: bool, items: &[ListItem]) -> String {
        let items = items.iter().enumerate().map(|(index, item)| {
            let marker = match (ordered, is_alternate) {
                (false, false) => "- ".to_owned(),
                (false, true) => "* ".to_owned(),
                (true, false) => format!("{}. ", index + 1),
                (true, true) => format!("{}) ", index + 1),
            };
            prefix_lines(&self.blocks(&item.children), &marker, &" ".repeat(marker.len()))
        });
        items.collect::<Vec<_>>().join("\n")
    }

    fn tabs(&self, tabs: &[Tab]) -> String {
        let contents: Vec<_> = tabs.iter().map(|tab| self.blocks(&tab.children)).collect();
        let longest = contents.iter().map(|content| longest_colon_fence(content)).max();
        let fence = ":".repeat(longest.unwrap_or(0).max(2) + 1);
        let tabs: String = tabs
            .iter()
            .zip(contents)
            .map(|(tab, content)| {
                let content = if content.is_empty() { content } else { content + "\n" };
                format!("{fence}tab {}\n{content}{fence}\n", one_line(&tab.title))
            })
            .collect();
        format!("{fence}:tabs\n{tabs}{fence}:")
    }

    fn image(&self, src: &str, alt: &str) -> String {
        let src = utf8_percent_encode(src, UNCHANGED_IN_PATHS);
        format!("![{}]({}{src})", inline::text(alt), self.assets)
    }
}

const SYMBOL_LEVEL: u8 = 3;

fn heading(level: u8, text: &str) -> String {
    let marks = "#".repeat(level.clamp(1, 6).into());
    match text.strip_suffix('#') {
        Some(text) => format!("{marks} {text}\\#"),
        None => format!("{marks} {text}"),
    }
}

fn code(value: &str, language: &str) -> String {
    let fence = "`".repeat(inline::longest_run(value, '`').max(2) + 1);
    format!("{fence}{}\n{value}\n{fence}", inline::address(language))
}

fn without_blank_lines(html: &str) -> String {
    let lines =
        html.lines().map(|line| if line.trim().is_empty() { BLANK_LINE_IN_HTML } else { line });
    lines.collect::<Vec<_>>().join("\n")
}

fn longest_colon_fence(markdown: &str) -> usize {
    markdown
        .lines()
        .map(|line| line.trim_start())
        .map(|line| line.len() - line.trim_start_matches(':').len())
        .max()
        .unwrap_or(0)
}

fn prefix_lines(text: &str, first: &str, rest: &str) -> String {
    let lines = text.split('\n').enumerate().map(|(index, line)| {
        let prefix = if index == 0 { first } else { rest };
        if line.is_empty() { prefix.trim_end().to_owned() } else { format!("{prefix}{line}") }
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn note(kind: NoteKind) -> &'static str {
    match kind {
        NoteKind::Note => "NOTE",
        NoteKind::Tip => "TIP",
        NoteKind::Important => "IMPORTANT",
        NoteKind::Warning => "WARNING",
        NoteKind::Danger => "CAUTION",
    }
}
