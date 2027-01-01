use docbinder_model::{Block, Cell, Inline, NoteKind, Page, Ref, SymbolKind};

use crate::escape::escape;
use crate::fill::{IMAGE_START, LINK_START};
use crate::highlight::highlight;

/// Renders the content of `page`, without the frame around it.
///
/// The result does not depend on a docspace: [`fill_links`](crate::fill_links)
/// and [`fill_assets`](crate::fill_assets) complete it. Colors in code are
/// classes: `hl-comment`, `hl-string`, `hl-number`, `hl-keyword`, `hl-type` and
/// `hl-function`.
pub fn html(page: &Page) -> String {
    blocks(&page.content)
}

fn blocks(blocks: &[Block]) -> String {
    blocks.iter().map(|content| block(content) + "\n").collect()
}

fn block(block: &Block) -> String {
    match block {
        Block::Heading { level, anchor, children } => {
            heading(*level, Some(anchor), &inlines(children), anchor)
        }
        Block::Paragraph { children } => format!("<p>{}</p>", inlines(children)),
        Block::List { ordered, items } => {
            let tag = if *ordered { "ol" } else { "ul" };
            let items: String =
                items.iter().map(|item| format!("<li>{}</li>\n", flow(&item.children))).collect();
            format!("<{tag}>\n{items}</{tag}>")
        }
        Block::Table { rows } => table(rows),
        Block::Code { language, value } => code(value, language.as_deref()),
        Block::Image { src, alt } => format!("<p>{}</p>", image(src, alt)),
        Block::Note { kind, children } => {
            let (class, title) = note(*kind);
            format!(
                "<aside class=\"note note-{class}\">\n<p class=\"note-title\">{title}</p>\n{}</aside>",
                blocks(children)
            )
        }
        Block::Tabs { tabs } => {
            let tabs: String = tabs
                .iter()
                .map(|tab| {
                    format!(
                        "<section class=\"tab\">\n<p class=\"tab-title\">{}</p>\n{}</section>\n",
                        escape(&tab.title),
                        blocks(&tab.children)
                    )
                })
                .collect();
            format!("<div class=\"tabs\">\n{tabs}</div>")
        }
        Block::Symbol { name, kind, anchor, signature, chip, children } => {
            let chip = chip.as_ref().map_or_else(String::new, |chip| {
                format!("<p class=\"symbol-chip\">{}</p>\n", escape(chip.as_str()))
            });
            format!(
                "<section class=\"symbol symbol-{}\" id=\"{}\">\n{}\n{chip}{}\n{}</section>",
                symbol_class(*kind),
                escape(anchor),
                heading(SYMBOL_LEVEL, None, &escape(name), anchor),
                code(signature, Some("c")),
                blocks(children)
            )
        }
        Block::Html { value } => value.clone(),
    }
}

const SYMBOL_LEVEL: u8 = 3;

fn heading(level: u8, id: Option<&str>, content: &str, anchor: &str) -> String {
    let level = level.clamp(1, 6);
    let id = id.map_or_else(String::new, |id| format!(" id=\"{}\"", escape(id)));
    format!(
        "<h{level}{id}>{content}<a class=\"anchor\" href=\"#{}\" aria-label=\"Link to this section\">#</a></h{level}>",
        escape(anchor)
    )
}

fn flow(children: &[Block]) -> String {
    match children {
        [Block::Paragraph { children }] => inlines(children),
        [Block::Image { src, alt }] => image(src, alt),
        _ => blocks(children),
    }
}

fn code(value: &str, language: Option<&str>) -> String {
    let class = language
        .map_or_else(String::new, |language| format!(" class=\"language-{}\"", escape(language)));
    format!("<pre><code{class}>{}</code></pre>", highlight(value, language))
}

fn image(src: &str, alt: &str) -> String {
    format!("{IMAGE_START}{}\" alt=\"{}\">", escape(src), escape(alt))
}

fn table(rows: &[Vec<Cell>]) -> String {
    let (head, body) = rows.split_at(head_rows(rows));
    let mut table = "<table>\n".to_owned();
    for (tag, rows) in [("thead", head), ("tbody", body)] {
        if !rows.is_empty() {
            let rows: String = rows.iter().map(|cells| row(cells)).collect();
            table += &format!("<{tag}>\n{rows}</{tag}>\n");
        }
    }
    table + "</table>"
}

fn is_header(row: &[Cell]) -> bool {
    !row.is_empty() && row.iter().all(|cell| cell.header)
}

fn head_rows(rows: &[Vec<Cell>]) -> usize {
    let count = rows.iter().take_while(|row| is_header(row)).count();
    let leaves_head = rows[..count]
        .iter()
        .enumerate()
        .any(|(index, row)| row.iter().any(|cell| cell.rowspan as usize > count - index));
    if leaves_head { 0 } else { count }
}

fn row(cells: &[Cell]) -> String {
    let scope = if is_header(cells) { "col" } else { "row" };
    let cells: String = cells
        .iter()
        .map(|cell| {
            let (tag, scope) = if cell.header {
                ("th", format!(" scope=\"{scope}\""))
            } else {
                ("td", String::new())
            };
            let spans = spans(cell);
            format!("<{tag}{scope}{spans}>{}</{tag}>", flow(&cell.children))
        })
        .collect();
    format!("<tr>{cells}</tr>\n")
}

pub(crate) fn spans(cell: &Cell) -> String {
    [("colspan", cell.colspan), ("rowspan", cell.rowspan)]
        .into_iter()
        .filter(|(_, size)| *size != 1)
        .map(|(name, size)| format!(" {name}=\"{size}\""))
        .collect()
}

fn inlines(inlines: &[Inline]) -> String {
    inlines.iter().map(inline).collect()
}

fn inline(inline: &Inline) -> String {
    match inline {
        Inline::Text { value } => escape(value),
        Inline::Emphasis { children } => format!("<em>{}</em>", inlines(children)),
        Inline::Strong { children } => format!("<strong>{}</strong>", inlines(children)),
        Inline::Code { value } => format!("<code>{}</code>", escape(value)),
        Inline::Link { target: Ref::External { url }, children, source: _ } => {
            let text = if children.is_empty() { escape(url) } else { inlines(children) };
            format!("<a href=\"{}\">{text}</a>", escape(url))
        }
        Inline::Link {
            target: target @ (Ref::Leaf { .. } | Ref::Space { .. } | Ref::Sym { .. }),
            children,
            source: _,
        } => format!("{LINK_START}{}\">{}</a>", escape(&target.to_string()), inlines(children)),
        Inline::Image { src, alt } => image(src, alt),
        Inline::Break {} => "<br>".to_owned(),
        Inline::Html { value } => value.clone(),
    }
}

fn note(kind: NoteKind) -> (&'static str, &'static str) {
    match kind {
        NoteKind::Note => ("note", "Note"),
        NoteKind::Tip => ("tip", "Tip"),
        NoteKind::Important => ("important", "Important"),
        NoteKind::Warning => ("warning", "Warning"),
        NoteKind::Danger => ("danger", "Danger"),
    }
}

fn symbol_class(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Function => "function",
        SymbolKind::Struct => "struct",
        SymbolKind::Union => "union",
        SymbolKind::Enum => "enum",
        SymbolKind::Macro => "macro",
        SymbolKind::Typedef => "typedef",
        SymbolKind::Variable => "variable",
    }
}
