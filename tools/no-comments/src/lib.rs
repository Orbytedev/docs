mod go;
mod rust;
mod script;

use std::path::Path;

use tree_sitter::{Node, Parser};

/// A language whose comments can be checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    Go,
    TypeScript,
    Tsx,
    JavaScript,
    Css,
}

impl Language {
    /// Picks the language from the file extension.
    pub fn of(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "rs" => Some(Self::Rust),
            "go" => Some(Self::Go),
            "ts" | "mts" | "cts" => Some(Self::TypeScript),
            "tsx" => Some(Self::Tsx),
            "js" | "mjs" | "cjs" | "jsx" => Some(Self::JavaScript),
            "css" => Some(Self::Css),
            _ => None,
        }
    }

    fn grammar(self) -> tree_sitter::Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::Go => tree_sitter_go::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::Css => tree_sitter_css::LANGUAGE.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub line: usize,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Ordinary,
    OuterDoc,
    InnerDoc,
    Directive,
}

struct Comment<'tree> {
    node: Node<'tree>,
    kind: Kind,
    starts_line: bool,
    first_line: usize,
    last_line: usize,
    text: String,
}

struct File<'a> {
    language: Language,
    path: &'a Path,
    source: &'a str,
}

/// Finds the comments that no exception allows. Lines start at 1, and `path` is relative to the
/// repository.
pub fn check(language: Language, path: &Path, source: &str) -> Vec<Violation> {
    let mut parser = Parser::new();
    parser.set_language(&language.grammar()).expect("grammar matches tree-sitter");
    let tree = parser.parse(source, None).expect("parser has a language");
    let file = File { language, path, source };
    if language == Language::Go && go::is_generated(tree.root_node(), source) {
        return Vec::new();
    }

    let mut comments = Vec::new();
    file.collect(tree.root_node(), &mut comments);
    comments
        .into_iter()
        .filter(|comment| !file.allows(comment))
        .map(|comment| Violation {
            line: comment.first_line + 1,
            text: comment.text.lines().next().unwrap_or_default().to_owned(),
        })
        .collect()
}

impl File<'_> {
    fn allows(&self, comment: &Comment) -> bool {
        let documents_public_api = || !self.is_test() && self.documents_public_api(comment);
        match (self.language, comment.kind) {
            (_, Kind::Directive) => true,
            (Language::Rust, Kind::OuterDoc | Kind::InnerDoc) => documents_public_api(),
            _ => self.has_allowed_text(comment) || documents_public_api(),
        }
    }

    fn documents_public_api(&self, comment: &Comment) -> bool {
        match (self.language, comment.kind) {
            (Language::Rust, Kind::OuterDoc) => {
                rust::documents_public_api(comment.node, self.source)
            }
            (Language::Rust, Kind::InnerDoc) => {
                comment.node.parent().is_some_and(|parent| parent.parent().is_none())
            }
            (Language::Go, Kind::Ordinary) => self
                .item_below(comment)
                .is_some_and(|item| go::documents_exported_name(&comment.text, item, self.source)),
            (Language::TypeScript | Language::Tsx | Language::JavaScript, Kind::OuterDoc) => {
                self.item_below(comment).is_some_and(|item| item.kind() == "export_statement")
            }
            _ => false,
        }
    }

    fn has_allowed_text(&self, comment: &Comment) -> bool {
        let text = comment.text.trim_matches(|c: char| matches!(c, '/' | '*') || c.is_whitespace());
        let is_license = is_at_top_of_file(comment.node, self.source)
            && (text.starts_with("Copyright") || text.starts_with("SPDX-License-Identifier"));
        let names_external_tool = text
            .strip_prefix("EXTERNAL(")
            .and_then(|rest| rest.split_once("): "))
            .is_some_and(|(tool, reason)| !tool.is_empty() && !reason.is_empty());
        is_license || names_external_tool || text.contains("https://")
    }

    fn is_test(&self) -> bool {
        let name = self.path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        self.path
            .components()
            .any(|part| part.as_os_str() == "tests" || part.as_os_str() == "__tests__")
            || match self.language {
                Language::Rust | Language::Css => false,
                Language::Go => name.ends_with("_test.go"),
                Language::TypeScript | Language::Tsx | Language::JavaScript => {
                    name.contains(".test.") || name.contains(".spec.")
                }
            }
    }

    fn kind(&self, node: Node, text: &str, starts_line: bool) -> Kind {
        match self.language {
            Language::Rust if text.starts_with("//!") || text.starts_with("/*!") => Kind::InnerDoc,
            Language::Rust if node.child_by_field_name("outer").is_some() => Kind::OuterDoc,
            Language::Go if starts_line && go::is_directive(text) => Kind::Directive,
            Language::TypeScript | Language::Tsx | Language::JavaScript => {
                if starts_line && script::is_directive(text, self.path) {
                    Kind::Directive
                } else if script::is_doc(text) {
                    Kind::OuterDoc
                } else {
                    Kind::Ordinary
                }
            }
            _ => Kind::Ordinary,
        }
    }

    fn collect<'tree>(&self, node: Node<'tree>, found: &mut Vec<Comment<'tree>>) {
        if !is_comment(node) {
            for child in node.children(&mut node.walk()) {
                self.collect(child, found);
            }
            return;
        }
        let text = self.source[node.byte_range()].trim_end();
        let first_line = node.start_position().row;
        let last_line = last_line(node, self.source);
        let starts_line = is_first_on_line(node, self.source);
        let kind = self.kind(node, text, starts_line);
        match found.last_mut() {
            Some(previous)
                if starts_line
                    && previous.starts_line
                    && previous.kind == kind
                    && previous.last_line + 1 == first_line =>
            {
                previous.last_line = last_line;
                previous.text = format!("{}\n{text}", previous.text);
            }
            _ => found.push(Comment {
                node,
                kind,
                starts_line,
                first_line,
                last_line,
                text: text.to_owned(),
            }),
        }
    }

    fn item_below<'tree>(&self, comment: &Comment<'tree>) -> Option<Node<'tree>> {
        if !comment.starts_line {
            return None;
        }
        let mut line = comment.last_line;
        let mut next = comment.node.next_named_sibling();
        while let Some(node) = next {
            let first_line = node.start_position().row;
            if first_line > line + 1 {
                return None;
            }
            if !is_comment(node) {
                return Some(node);
            }
            if first_line > comment.last_line {
                let text = self.source[node.byte_range()].trim_end();
                if self.kind(node, text, true) != Kind::Directive {
                    return None;
                }
                line = last_line(node, self.source);
            }
            next = node.next_named_sibling();
        }
        None
    }
}

fn is_comment(node: Node) -> bool {
    matches!(
        node.kind(),
        "comment" | "line_comment" | "block_comment" | "js_comment" | "html_comment"
    )
}

fn last_line(comment: Node, source: &str) -> usize {
    let lines = source[comment.byte_range()].trim_end().lines().count();
    comment.start_position().row + lines.saturating_sub(1)
}

fn is_first_on_line(node: Node, source: &str) -> bool {
    let before = &source[..node.start_byte()];
    before.rsplit('\n').next().unwrap_or_default().trim().is_empty()
}

fn is_at_top_of_file(comment: Node, source: &str) -> bool {
    let before = source[..comment.start_byte()].trim_start_matches('\u{feff}').trim();
    let is_shebang = before.starts_with("#!") && !before.starts_with("#![");
    before.is_empty()
        || before.lines().count() == 1 && (is_shebang || before.starts_with("@charset "))
}
