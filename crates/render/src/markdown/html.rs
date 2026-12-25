use super::inline::{on_lines, text};
use crate::escape::unescape;

const BLANK_LINE: &str = "&#32;";

const TAGS_THAT_START_A_BLOCK: &[&str] = &[
    "blockquote",
    "caption",
    "col",
    "colgroup",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "hr",
    "li",
    "ol",
    "p",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "ul",
];

pub(super) fn block(html: &str) -> String {
    if let Some((block, rest)) = after_pre(html) {
        return format!("{}\n\n{}", without_blank_lines(block), self::block(rest));
    }
    if is_read_as_block(html) { without_blank_lines(html) } else { paragraph(html) }
}

fn after_pre(html: &str) -> Option<(&str, &str)> {
    let end = html.strip_prefix("<pre")?.find("</pre>")? + "<pre".len();
    let (last_line, rest) = html[end..].split_once('\n')?;
    let rest = rest.trim_start();
    (!rest.is_empty()).then(|| (&html[..end + last_line.len()], rest))
}

fn is_read_as_block(html: &str) -> bool {
    let Some((tag, after)) = html.strip_prefix('<').and_then(|rest| rest.split_once('>')) else {
        return false;
    };
    let name = tag.trim_start_matches('/').split(char::is_whitespace).next().unwrap_or_default();
    let is_alone_on_its_line = !tag.contains('\n') && after.lines().next().unwrap_or("").is_empty();
    (name == "pre" && !tag.starts_with('/'))
        || TAGS_THAT_START_A_BLOCK.contains(&name)
        || is_alone_on_its_line
}

fn without_blank_lines(html: &str) -> String {
    let lines = html.lines().map(|line| if line.trim().is_empty() { BLANK_LINE } else { line });
    lines.collect::<Vec<_>>().join("\n")
}

fn paragraph(html: &str) -> String {
    let mut markdown = String::new();
    let mut rest = html;
    while let Some((before, tag)) = rest.split_once('<') {
        let (tag, after) = tag.split_once('>').unwrap_or((tag, ""));
        markdown += &format!("{}<{}>", text(&unescape(before)), tag.replace('\n', "&#10;"));
        rest = after;
    }
    on_lines(&(markdown + &text(&unescape(rest))))
}
