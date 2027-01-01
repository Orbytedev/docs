use docbinder_model::{Block, Id, SymbolKind};

use super::outline::{Symbol, descriptions, keyword};
use super::text::{Reader, Row, table};
use super::xml::{
    Node, element, elements, is_documented, is_generated_name, plain, plain_code, raw_text,
};
use crate::flow::label;

pub(super) fn block<'a>(
    symbol: &Symbol<'a>,
    chip: Option<&Id>,
    reader: &mut Reader<'a, '_>,
) -> Block {
    let node = symbol.node;
    reader.start(&symbol.place, 3);
    reader.inline_parameters = elements(node, "param").filter(|p| is_documented(*p)).collect();
    let mut children: Vec<_> =
        descriptions(node).flat_map(|description| reader.blocks(description)).collect();
    children.extend(reader.remaining_parameters());
    for typedef in symbol.typedefs_with_own_description() {
        reader.start(&typedef.place, 3);
        children.extend(descriptions(typedef.node).flat_map(|text| reader.blocks(text)));
    }
    reader.start(&symbol.place, 3);
    match symbol.kind {
        SymbolKind::Struct | SymbolKind::Union => fields(node, reader, &mut children),
        SymbolKind::Enum => values(node, reader, &mut children),
        _ => {}
    }
    Block::Symbol {
        name: symbol.name.clone(),
        kind: symbol.kind,
        anchor: reader.anchors.node(node),
        signature: signature(symbol),
        chip: chip.cloned(),
        children,
    }
}

fn signature(symbol: &Symbol) -> String {
    let part = |name| element(symbol.node, name).map(plain_code).unwrap_or_default();
    match symbol.kind {
        SymbolKind::Struct | SymbolKind::Union | SymbolKind::Enum => {
            let keyword = keyword(symbol.kind).unwrap_or_default();
            let name = element(symbol.node, "name").map(plain_code);
            match name.filter(|name| is_generated_name(name)) {
                Some(_) => format!("{keyword} {{...}}"),
                None => format!("{keyword} {}", symbol.name),
            }
        }
        SymbolKind::Macro => macro_signature(symbol),
        SymbolKind::Function => part("definition") + &part("argsstring"),
        SymbolKind::Typedef | SymbolKind::Variable => part("definition"),
    }
}

pub(super) fn macro_parameters(symbol: &Symbol) -> String {
    let parameters: Vec<_> = elements(symbol.node, "param").map(plain).collect();
    if parameters.is_empty() { String::new() } else { format!("({})", parameters.join(", ")) }
}

fn macro_signature(symbol: &Symbol) -> String {
    let mut signature = format!("#define {}", symbol.name);
    signature += &macro_parameters(symbol);
    let value = element(symbol.node, "initializer").map(raw_text).unwrap_or_default();
    let value = value.trim();
    if !value.is_empty() && !value.contains('\n') {
        signature += &format!(" {value}");
    }
    signature
}

fn fields<'a>(node: Node<'a>, reader: &mut Reader<'a, '_>, blocks: &mut Vec<Block>) {
    for section in elements(node, "sectiondef") {
        let mut rows = Vec::new();
        for field in elements(section, "memberdef") {
            let name = element(field, "name").map(plain_code).unwrap_or_default();
            if field.attribute("kind") == Some("variable") && !is_generated_name(&name) {
                let description = descriptions(field).collect();
                rows.push(Row { cells: vec![name, field_type(field)], description });
            }
        }
        let description = element(section, "description");
        if !rows.is_empty() || description.is_some() {
            let header = element(section, "header");
            header.into_iter().for_each(|title| reader.check_title(title));
            let title = header.map(plain);
            blocks.push(label(title.as_deref().unwrap_or("Fields")));
            blocks.extend(description.into_iter().flat_map(|text| reader.blocks(text)));
            if !rows.is_empty() {
                blocks.push(table(&["Name", "Type"], rows, reader));
            }
        }
    }
}

fn field_type(field: Node) -> String {
    let part = |name| element(field, name).map(plain_code).unwrap_or_default();
    let mut text = part("type") + &part("argsstring");
    let bits = part("bitfield");
    if !bits.is_empty() {
        text += &format!(" : {bits}");
    }
    text
}

fn values<'a>(node: Node<'a>, reader: &mut Reader<'a, '_>, blocks: &mut Vec<Block>) {
    let part = |value, name| element(value, name).map(plain).unwrap_or_default();
    let has_numbers =
        elements(node, "enumvalue").any(|value| element(value, "initializer").is_some());
    let rows: Vec<_> = elements(node, "enumvalue")
        .map(|value| {
            let mut cells = vec![part(value, "name")];
            if has_numbers {
                let number = part(value, "initializer");
                cells.push(number.trim_start_matches('=').trim_start().to_owned());
            }
            Row { cells, description: descriptions(value).collect() }
        })
        .collect();
    if !rows.is_empty() {
        blocks.push(label("Values"));
        let names: &[_] = if has_numbers { &["Name", "Value"] } else { &["Name"] };
        blocks.push(table(names, rows, reader));
    }
}
