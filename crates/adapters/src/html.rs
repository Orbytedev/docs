use std::cell::RefCell;

use html5ever::Attribute;
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{
    BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer,
};

const ALLOWED_TAGS: &[&str] = &[
    "a",
    "abbr",
    "b",
    "blockquote",
    "br",
    "caption",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "details",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "hr",
    "i",
    "ins",
    "kbd",
    "li",
    "mark",
    "ol",
    "p",
    "pre",
    "q",
    "s",
    "samp",
    "small",
    "span",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "u",
    "ul",
    "var",
    "wbr",
];

const VOID_TAGS: &[&str] = &["br", "col", "hr", "wbr"];

const TAGS_REMOVED_WITH_CONTENT: &[&str] = &[
    "canvas", "iframe", "math", "noscript", "object", "script", "select", "style", "svg",
    "template", "textarea", "title",
];

const URL_SCHEMES_THAT_RUN_CODE: &[&str] = &["javascript:", "vbscript:", "data:"];

pub(crate) enum Problem {
    RemovedTag(String),
    RemovedAttribute { tag: String, name: String },
    Image,
    UnknownMarkup(&'static str),
    Incomplete,
    NotClosed(String),
    NotOpened(String),
    WrongOrder { closed: String, open: String },
}

pub(crate) trait Report {
    fn problem(&mut self, line: u32, problem: Problem);
    fn allows_link(&mut self, line: u32, url: &str) -> bool;
}

#[derive(Default)]
pub(crate) struct Sanitizer {
    open: Vec<(String, u32)>,
    removing: Option<Removing>,
}

struct Removing {
    tag: String,
    depth: usize,
    line: u32,
}

impl Sanitizer {
    pub(crate) fn is_removing(&self) -> bool {
        self.removing.is_some()
    }

    pub(crate) fn fragment(
        &mut self,
        html: &str,
        first_line: u32,
        report: &mut impl Report,
    ) -> String {
        let mut clean = String::new();
        for (token, line) in tokenize(html) {
            let line = first_line + line;
            match token {
                Token::TagToken(tag) => self.tag(&tag, line, &mut clean, report),
                Token::CharacterTokens(text) if self.removing.is_none() => {
                    escape(&text, &mut clean);
                }
                Token::DoctypeToken(_) => {
                    report.problem(line, Problem::RemovedTag("!doctype".to_owned()));
                }
                Token::CommentToken(text)
                    if self.removing.is_none() && !html.contains(&format!("<!--{text}")) =>
                {
                    let lines = u32::try_from(text.matches('\n').count()).unwrap_or(u32::MAX);
                    let first = line.saturating_sub(lines).max(first_line);
                    report.problem(first, Problem::UnknownMarkup(describe_markup(&text)));
                }
                Token::ParseError(message) if message.contains("EOF") => {
                    report.problem(first_line, Problem::Incomplete);
                }
                _ => {}
            }
        }
        clean
    }

    pub(crate) fn finish(self, report: &mut impl Report) {
        let removing = self.removing.map(|removing| (removing.tag, removing.line));
        for (tag, line) in self.open.into_iter().chain(removing) {
            report.problem(line, Problem::NotClosed(tag));
        }
    }

    fn tag(&mut self, tag: &Tag, line: u32, clean: &mut String, report: &mut impl Report) {
        let name = tag.name.to_string();
        let opens = tag.kind == TagKind::StartTag;
        if let Some(removing) = &mut self.removing {
            if removing.tag == name {
                removing.depth = match (opens, tag.self_closing) {
                    (true, true) => removing.depth,
                    (true, false) => removing.depth + 1,
                    (false, _) => removing.depth - 1,
                };
                if removing.depth == 0 {
                    self.removing = None;
                }
            }
        } else if !ALLOWED_TAGS.contains(&name.as_str()) {
            if opens {
                self.remove(name, tag.self_closing, line, report);
            }
        } else if opens {
            self.open_tag(name, &tag.attrs, line, clean, report);
        } else {
            self.close_tag(name, line, clean, report);
        }
    }

    fn remove(&mut self, tag: String, self_closing: bool, line: u32, report: &mut impl Report) {
        let problem = if tag == "img" { Problem::Image } else { Problem::RemovedTag(tag.clone()) };
        report.problem(line, problem);
        if !self_closing && TAGS_REMOVED_WITH_CONTENT.contains(&tag.as_str()) {
            self.removing = Some(Removing { tag, depth: 1, line });
        }
    }

    fn open_tag(
        &mut self,
        tag: String,
        attributes: &[Attribute],
        line: u32,
        clean: &mut String,
        report: &mut impl Report,
    ) {
        clean.push('<');
        clean.push_str(&tag);
        for attribute in attributes {
            let name = attribute.name.local.to_string();
            let value: &str = &attribute.value;
            let value =
                if name == "href" { value.trim_matches(is_space_around_url) } else { value };
            if !is_allowed_attribute(&tag, &name, value) {
                report.problem(line, Problem::RemovedAttribute { tag: tag.clone(), name });
            } else if name != "href" || report.allows_link(line, value) {
                clean.push(' ');
                clean.push_str(&name);
                clean.push_str("=\"");
                escape(value, clean);
                clean.push('"');
            }
        }
        clean.push('>');
        if !VOID_TAGS.contains(&tag.as_str()) {
            self.open.push((tag, line));
        }
    }

    fn close_tag(&mut self, tag: String, line: u32, clean: &mut String, report: &mut impl Report) {
        match self.open.last() {
            Some((open, _)) if *open == tag => {
                self.open.pop();
                clean.push_str(&format!("</{tag}>"));
            }
            Some((open, _)) if self.open.iter().any(|(other, _)| *other == tag) => {
                report
                    .problem(line, Problem::WrongOrder { closed: tag.clone(), open: open.clone() });
                while self.open.pop().is_some_and(|(open, _)| open != tag) {}
            }
            _ => report.problem(line, Problem::NotOpened(tag)),
        }
    }
}

fn is_allowed_attribute(tag: &str, name: &str, value: &str) -> bool {
    match (tag, name) {
        (_, "title" | "lang" | "dir")
        | ("details", "open")
        | ("ol", "start" | "reversed" | "type")
        | ("li", "value")
        | ("td" | "th", "colspan" | "rowspan" | "scope")
        | ("col" | "colgroup", "span") => true,
        ("a", "href") => !runs_code(value),
        _ => false,
    }
}

fn is_space_around_url(c: char) -> bool {
    c == ' ' || c.is_ascii_control()
}

fn describe_markup(content: &str) -> &'static str {
    if content.starts_with('?') {
        "<?...?>"
    } else if content.starts_with("[CDATA[") {
        "<![CDATA[...]]>"
    } else {
        "markup that is not a tag or a comment"
    }
}

fn runs_code(url: &str) -> bool {
    let url: String =
        url.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect::<String>();
    let url = url.to_lowercase();
    URL_SCHEMES_THAT_RUN_CODE.iter().any(|scheme| url.starts_with(scheme))
}

fn escape(text: &str, escaped: &mut String) {
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            _ => escaped.push(c),
        }
    }
}

pub(crate) fn decode_entity(entity: &str) -> Option<String> {
    let decoded: String = tokenize(entity)
        .into_iter()
        .filter_map(|(token, _)| match token {
            Token::CharacterTokens(text) => Some(text.to_string()),
            _ => None,
        })
        .collect();
    (!decoded.contains(['&', ';'])).then_some(decoded)
}

#[derive(Default)]
struct Tokens(RefCell<Vec<(Token, u32)>>);

impl TokenSink for Tokens {
    type Handle = ();

    fn process_token(&self, token: Token, line: u64) -> TokenSinkResult<()> {
        let next = match &token {
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && !tag.self_closing => {
                after_start_tag(&tag.name)
            }
            _ => TokenSinkResult::Continue,
        };
        let line = u32::try_from(line.saturating_sub(1)).unwrap_or(u32::MAX);
        self.0.borrow_mut().push((token, line));
        next
    }
}

fn after_start_tag(name: &str) -> TokenSinkResult<()> {
    match name {
        "script" => TokenSinkResult::RawData(RawKind::ScriptData),
        "style" | "iframe" | "noscript" => TokenSinkResult::RawData(RawKind::Rawtext),
        "textarea" | "title" => TokenSinkResult::RawData(RawKind::Rcdata),
        _ => TokenSinkResult::Continue,
    }
}

fn tokenize(html: &str) -> Vec<(Token, u32)> {
    let input = BufferQueue::default();
    input.push_back(StrTendril::from(html));
    let tokenizer = Tokenizer::new(Tokens::default(), Default::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.into_inner()
}
