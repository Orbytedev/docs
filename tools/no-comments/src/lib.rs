use std::path::Path;

use tree_sitter::{Node, Parser};

const CLAP_DERIVES: [&str; 4] = ["Parser", "Subcommand", "Args", "ValueEnum"];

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
}

struct Comment<'tree> {
    node: Node<'tree>,
    kind: Kind,
    first_line: usize,
    last_line: usize,
    text: String,
}

/// Finds the comments in a Rust file that no exception allows. Lines start at 1.
pub fn check_rust(path: &Path, source: &str) -> Vec<Violation> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into()).expect("grammar matches tree-sitter");
    let tree = parser.parse(source, None).expect("parser has a language");
    let has_public_api = !path.components().any(|part| part.as_os_str() == "tests");

    let mut comments = Vec::new();
    collect(tree.root_node(), source, &mut comments);
    comments
        .into_iter()
        .filter(|comment| match comment.kind {
            Kind::Ordinary => !is_allowed_text(comment),
            Kind::OuterDoc => !(has_public_api && documents_public_api(comment.node, source)),
            Kind::InnerDoc => !(has_public_api && comment.node.parent() == Some(tree.root_node())),
        })
        .map(|comment| Violation {
            line: comment.first_line + 1,
            text: comment.text.lines().next().unwrap_or_default().to_owned(),
        })
        .collect()
}

fn collect<'tree>(node: Node<'tree>, source: &str, found: &mut Vec<Comment<'tree>>) {
    if !matches!(node.kind(), "line_comment" | "block_comment") {
        for child in node.children(&mut node.walk()) {
            collect(child, source, found);
        }
        return;
    }
    let text = source[node.byte_range()].trim_end();
    let first_line = node.start_position().row;
    let last_line = first_line + text.lines().count().saturating_sub(1);
    let kind = if text.starts_with("//!") || text.starts_with("/*!") {
        Kind::InnerDoc
    } else if node.child_by_field_name("outer").is_some() {
        Kind::OuterDoc
    } else {
        Kind::Ordinary
    };
    let starts_line = is_first_on_line(node, source);
    match found.last_mut() {
        Some(previous)
            if starts_line && previous.kind == kind && previous.last_line + 1 == first_line =>
        {
            previous.last_line = last_line;
            previous.text = format!("{}\n{text}", previous.text);
        }
        _ => found.push(Comment { node, kind, first_line, last_line, text: text.to_owned() }),
    }
}

fn is_first_on_line(node: Node, source: &str) -> bool {
    let before = &source[..node.start_byte()];
    before.rsplit('\n').next().unwrap_or_default().trim().is_empty()
}

fn is_allowed_text(comment: &Comment) -> bool {
    let text = comment.text.trim_start_matches(['/', '*', ' ']);
    let is_license = comment.first_line == 0
        && (text.starts_with("Copyright") || text.starts_with("SPDX-License-Identifier"));
    let names_external_tool = text
        .strip_prefix("EXTERNAL(")
        .and_then(|rest| rest.split_once("): "))
        .is_some_and(|(tool, reason)| !tool.is_empty() && !reason.is_empty());
    is_license || names_external_tool || text.contains("https://")
}

fn documents_public_api(comment: Node, source: &str) -> bool {
    if comment.parent().is_some_and(|parent| parent.kind() == "token_tree") {
        return true;
    }
    let mut next = comment.next_named_sibling();
    while let Some(node) = next {
        if !matches!(node.kind(), "line_comment" | "block_comment" | "attribute_item") {
            return is_public(node, source) || is_clap_help(node, source);
        }
        next = node.next_named_sibling();
    }
    false
}

fn is_public(item: Node, source: &str) -> bool {
    let visibility = item
        .children(&mut item.walk())
        .find(|child| child.kind() == "visibility_modifier")
        .map(|node| &source[node.byte_range()]);
    if let Some(visibility) = visibility {
        return visibility == "pub";
    }
    match container(item) {
        Some(parent) if matches!(parent.kind(), "enum_item" | "trait_item" | "enum_variant") => {
            is_public(parent, source)
        }
        _ => false,
    }
}

fn is_clap_help(item: Node, source: &str) -> bool {
    let mut previous = item.prev_named_sibling();
    while let Some(node) = previous {
        match node.kind() {
            "attribute_item" => {
                let text = &source[node.byte_range()];
                let mut words = text.split(|c: char| !c.is_alphanumeric() && c != '_');
                if text.starts_with("#[derive(") && words.any(|word| CLAP_DERIVES.contains(&word)) {
                    return true;
                }
            }
            "line_comment" | "block_comment" => {}
            _ => break,
        }
        previous = node.prev_named_sibling();
    }
    container(item).is_some_and(|parent| is_clap_help(parent, source))
}

fn container(item: Node) -> Option<Node> {
    let list = item.parent()?;
    match list.kind() {
        "field_declaration_list" | "enum_variant_list" | "declaration_list" => list.parent(),
        _ => None,
    }
}
