use std::sync::LazyLock;

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

use crate::escape::escape;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);

static CLASSES: LazyLock<Vec<(Scope, Option<&str>)>> = LazyLock::new(|| {
    [
        ("comment", Some("comment")),
        ("string", Some("string")),
        ("constant.character.escape", Some("string")),
        ("constant", Some("number")),
        ("keyword.operator", None),
        ("keyword", Some("keyword")),
        ("storage", Some("type")),
        ("support.type", Some("type")),
        ("support.function", Some("function")),
        ("variable.function", Some("function")),
        ("entity.name.function", Some("function")),
        ("entity.name.tag", Some("keyword")),
        ("entity.name", Some("type")),
        ("entity.other.attribute-name", Some("type")),
    ]
    .into_iter()
    .map(|(scope, class)| (Scope::new(scope).expect("the scope is valid"), class))
    .collect()
});

pub(crate) fn highlight(code: &str, language: Option<&str>) -> String {
    language
        .and_then(find_syntax)
        .and_then(|syntax| with_colors(code, syntax))
        .unwrap_or_else(|| escape(code))
}

fn find_syntax(language: &str) -> Option<&'static SyntaxReference> {
    let language = language.to_ascii_lowercase();
    let extension = match language.as_str() {
        "h" => "c",
        "shell" => "sh",
        other => other,
    };
    SYNTAXES.find_syntax_by_token(extension)
}

fn with_colors(code: &str, syntax: &SyntaxReference) -> Option<String> {
    let mut parser = ParseState::new(syntax);
    let mut scopes = ScopeStack::new();
    let mut colored = Colored::default();
    for line in code.split_inclusive('\n') {
        let complete = format!("{}\n", line.trim_end_matches('\n'));
        let mut start = 0;
        for (end, change) in parser.parse_line(&complete, &SYNTAXES).ok()? {
            let end = end.min(line.len());
            colored.push(&line[start..end], class(&scopes));
            start = end;
            scopes.apply(&change).ok()?;
        }
        colored.push(&line[start..], class(&scopes));
    }
    Some(colored.finish())
}

fn class(scopes: &ScopeStack) -> Option<&'static str> {
    scopes.as_slice().iter().rev().find_map(|scope| {
        CLASSES.iter().find(|(prefix, _)| prefix.is_prefix_of(*scope)).map(|(_, class)| *class)
    })?
}

#[derive(Default)]
struct Colored {
    html: String,
    open: Option<&'static str>,
}

impl Colored {
    fn push(&mut self, text: &str, class: Option<&'static str>) {
        if text.is_empty() {
            return;
        }
        if class != self.open {
            self.close();
            if let Some(class) = class {
                self.html += &format!("<span class=\"hl-{class}\">");
            }
            self.open = class;
        }
        self.html += &escape(text);
    }

    fn close(&mut self) {
        if self.open.take().is_some() {
            self.html += "</span>";
        }
    }

    fn finish(mut self) -> String {
        self.close();
        self.html
    }
}
