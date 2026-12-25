use tree_sitter::Node;

const CLAP_DERIVES: [&str; 4] = ["Parser", "Subcommand", "Args", "ValueEnum"];

pub(crate) fn documents_public_api(comment: Node, source: &str) -> bool {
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
