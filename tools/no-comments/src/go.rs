use tree_sitter::Node;

pub(crate) fn is_directive(comment: &str) -> bool {
    comment
        .strip_prefix("//go:")
        .is_some_and(|name| name.starts_with(|c: char| c.is_ascii_lowercase()))
}

pub(crate) fn is_generated(root: Node, source: &str) -> bool {
    root.children(&mut root.walk())
        .take_while(|node| crate::is_comment(*node))
        .map(|node| source[node.byte_range()].trim_end())
        .any(|text| text.starts_with("// Code generated ") && text.ends_with(" DO NOT EDIT."))
}

pub(crate) fn documents_exported_name(comment: &str, item: Node, source: &str) -> bool {
    if !comment.lines().all(|line| line.starts_with("//")) || is_inside_function(item) {
        return false;
    }
    if item.kind() == "package_clause" {
        return item.named_child(0).is_some_and(|name| {
            let words: Vec<_> = comment.split_whitespace().take(3).collect();
            words == ["//", "Package", &source[name.byte_range()]]
        });
    }
    declares_exported_name(item, source)
}

fn is_inside_function(item: Node) -> bool {
    std::iter::successors(item.parent(), Node::parent).any(|parent| parent.kind() == "block")
}

fn declares_exported_name(item: Node, source: &str) -> bool {
    match item.kind() {
        "const_declaration" | "type_declaration" | "var_declaration" | "var_spec_list" => {
            item.named_children(&mut item.walk()).any(|child| declares_exported_name(child, source))
        }
        "field_declaration" if item.child_by_field_name("name").is_none() => item
            .child_by_field_name("type")
            .is_some_and(|embedded| is_exported(type_name(&source[embedded.byte_range()]))),
        "type_elem" if is_embedded_interface(item) => {
            is_exported(type_name(&source[item.byte_range()]))
        }
        "function_declaration"
        | "method_declaration"
        | "method_elem"
        | "const_spec"
        | "var_spec"
        | "type_spec"
        | "type_alias"
        | "field_declaration" => item
            .children_by_field_name("name", &mut item.walk())
            .any(|name| is_exported(&source[name.byte_range()])),
        _ => false,
    }
}

fn is_embedded_interface(item: Node) -> bool {
    item.named_child_count() == 1
        && item.parent().is_some_and(|parent| parent.kind() == "interface_type")
}

fn type_name(embedded: &str) -> &str {
    let without_arguments = embedded.split('[').next().unwrap_or_default();
    without_arguments.rsplit('.').next().unwrap_or_default()
}

fn is_exported(name: &str) -> bool {
    name.starts_with(char::is_uppercase)
}
