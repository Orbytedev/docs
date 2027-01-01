use docbinder_model::{Inline, Ref};

use super::Writer;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Lines {
    One,
    Many,
}

#[derive(Clone, Copy)]
struct Around {
    before: char,
    after: char,
    in_emphasis: bool,
    in_strong: bool,
    lines: Lines,
}

enum Piece {
    Plain(String),
    Code(String),
    Styled { delimiter: &'static str, tag: &'static str, content: String, can_use_delimiter: bool },
}

impl Writer {
    pub(super) fn inlines(&self, inlines: &[Inline], lines: Lines) -> String {
        let around =
            Around { before: '\n', after: '\n', in_emphasis: false, in_strong: false, lines };
        let ends_with_break = matches!(inlines.last(), Some(Inline::Break {}));
        let written = self.within(inlines, around);
        match written.strip_suffix("\\\n") {
            Some(before) if ends_with_break => format!("{before}<br>"),
            _ => written,
        }
    }

    fn within(&self, inlines: &[Inline], around: Around) -> String {
        let pieces = inlines.iter().map(|inline| self.piece(inline, around));
        let pieces: Vec<_> = pieces.filter(|piece| !piece.is_empty()).collect();
        let mut written = String::new();
        for (index, piece) in pieces.iter().enumerate() {
            let before = written.chars().last().unwrap_or(around.before);
            let after = pieces.get(index + 1).map_or(around.after, Piece::first_character);
            let piece = piece.write(before, after);
            if before == '!' && piece.starts_with('[') {
                written.pop();
                written += "\\!";
            }
            written += &piece;
        }
        written
    }

    fn piece(&self, inline: &Inline, around: Around) -> Piece {
        let inside_delimiters = Around { before: '*', after: '*', ..around };
        match inline {
            Inline::Text { value } => Piece::Plain(text(value)),
            Inline::Code { value } => Piece::Code(value.replace('\n', " ")),
            Inline::Emphasis { children } => Piece::Styled {
                delimiter: "*",
                tag: "em",
                content: self.within(children, Around { in_emphasis: true, ..inside_delimiters }),
                can_use_delimiter: !around.in_emphasis,
            },
            Inline::Strong { children } => Piece::Styled {
                delimiter: "**",
                tag: "strong",
                content: self.within(children, Around { in_strong: true, ..inside_delimiters }),
                can_use_delimiter: !around.in_strong,
            },
            Inline::Link { target, children, source: _ } => {
                let around = Around { before: '[', after: ']', ..around };
                let address = address(&target.to_string());
                let content = match target {
                    Ref::External { url } if children.is_empty() => text(url),
                    _ => self.within(children, around),
                };
                Piece::Plain(format!("[{content}]({address})"))
            }
            Inline::Image { src, alt } => Piece::Plain(self.image(src, alt)),
            Inline::Break {} if around.lines == Lines::One => Piece::Plain("<br>".to_owned()),
            Inline::Break {} => Piece::Plain("\\\n".to_owned()),
            Inline::Html { value } => Piece::Plain(value.replace('\n', "&#10;")),
        }
    }
}

impl Piece {
    fn is_empty(&self) -> bool {
        matches!(self, Self::Plain(text) if text.is_empty())
    }

    fn first_character(&self) -> char {
        match self {
            Self::Plain(text) => text.chars().next().unwrap_or('\n'),
            Self::Code(_) => '`',
            Self::Styled { .. } => '<',
        }
    }

    fn write(&self, before: char, after: char) -> String {
        match self {
            Self::Plain(text) => text.clone(),
            Self::Code(value) if value.is_empty() || before == '`' => {
                format!("<code>{}</code>", text(value))
            }
            Self::Code(value) => code_span(value),
            Self::Styled { delimiter, tag, content, can_use_delimiter } => {
                if *can_use_delimiter && is_read_as_delimiters(content, before, after) {
                    format!("{delimiter}{content}{delimiter}")
                } else {
                    format!("<{tag}>{content}</{tag}>")
                }
            }
        }
    }
}

fn is_read_as_delimiters(content: &str, before: char, after: char) -> bool {
    let is_boundary = |c: char| c != '*' && (c.is_whitespace() || c.is_ascii_punctuation());
    let edge_works = |edge: Option<char>, outside: char| {
        edge.is_some_and(|edge| {
            outside != '*'
                && !edge.is_whitespace()
                && (edge.is_alphanumeric() || is_boundary(outside))
        })
    };
    edge_works(content.chars().next(), before) && edge_works(content.chars().last(), after)
}

fn code_span(value: &str) -> String {
    let fence = "`".repeat(1 + (0..).find(|length| !has_run(value, length + 1)).unwrap_or(0));
    let is_blank = value.trim_matches(' ').is_empty();
    let touches_fence = value.starts_with('`') || value.ends_with('`');
    let would_lose_spaces = value.starts_with(' ') && value.ends_with(' ') && !is_blank;
    let space = if touches_fence || would_lose_spaces { " " } else { "" };
    format!("{fence}{space}{value}{space}{fence}")
}

fn has_run(text: &str, length: usize) -> bool {
    text.split(|c| c != '`').any(|run| run.len() == length)
}

pub(super) fn longest_run(text: &str, character: char) -> usize {
    text.split(|c| c != character).map(str::len).max().unwrap_or(0)
}

pub(super) fn text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for (index, c) in text.char_indices() {
        let needs_escape = match c {
            '\\' | '`' | '*' | '[' | ']' | '<' => true,
            '_' => !is_inside_word(text, index),
            '&' => starts_entity(&text[index..]),
            _ => false,
        };
        if needs_escape {
            escaped.push('\\');
        }
        match c {
            '\n' => escaped += "&#10;",
            _ => escaped.push(c),
        }
    }
    escaped
}

fn is_inside_word(text: &str, index: usize) -> bool {
    let before = text[..index].trim_end_matches('_').chars().last();
    let after = text[index..].trim_start_matches('_').chars().next();
    before.is_some_and(char::is_alphanumeric) && after.is_some_and(char::is_alphanumeric)
}

fn starts_entity(text: &str) -> bool {
    let name = text[1..].trim_start_matches(|c: char| c == '#' || c.is_ascii_alphanumeric());
    name.is_empty() || (name.starts_with(';') && !text.starts_with("&;"))
}

pub(super) fn address(address: &str) -> String {
    let mut escaped = String::with_capacity(address.len());
    for (index, c) in address.char_indices() {
        let is_entity = c == '&' && starts_entity(&address[index..]);
        if is_entity || c == '`' || c.is_whitespace() || c.is_control() {
            escaped += &format!("&#{};", u32::from(c));
        } else {
            if matches!(c, '\\' | '(' | ')' | '<' | '>') {
                escaped.push('\\');
            }
            escaped.push(c);
        }
    }
    escaped
}

pub(super) fn tab_title(title: &str) -> String {
    let mut escaped = String::with_capacity(title.len());
    for (index, c) in title.char_indices() {
        match c {
            '\\' => escaped += "\\\\",
            '&' if starts_entity(&title[index..]) => escaped += "&#38;",
            '\n' => escaped.push(' '),
            _ => escaped.push(c),
        }
    }
    escaped
}

pub(super) fn protect_spaces(line: &str) -> String {
    let mut line = line.to_owned();
    if let Some(space) = line.chars().next().filter(|c| matches!(c, ' ' | '\t')) {
        line.replace_range(..1, &format!("&#{};", u32::from(space)));
    }
    if let Some(space) = line.chars().last().filter(|c| matches!(c, ' ' | '\t')) {
        line.pop();
        line += &format!("&#{};", u32::from(space));
    }
    line
}

pub(super) fn on_lines(text: &str) -> String {
    let lines = text.split('\n').map(|line| {
        let (line, line_break) = line
            .strip_suffix('\\')
            .filter(|_| text.contains('\n'))
            .map_or((line, ""), |l| (l, "\\"));
        format!("{}{line_break}", without_block_start(&protect_spaces(line)))
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn without_block_start(line: &str) -> String {
    if line.starts_with(['#', '>', '-', '+', '=', ':', '|', '~']) {
        return format!("\\{line}");
    }
    let after_number = line.trim_start_matches(|c: char| c.is_ascii_digit());
    if after_number.len() < line.len() && after_number.starts_with(['.', ')']) {
        let number = &line[..line.len() - after_number.len()];
        return format!("{number}\\{after_number}");
    }
    line.to_owned()
}
