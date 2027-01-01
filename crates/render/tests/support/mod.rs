#![allow(dead_code)]

use docbinder_model::Page;
use serde_json::{Value, json};

pub fn page(content: Value) -> Page {
    let page = json!({ "schema": 1, "id": "api/clock", "title": "Clock", "content": content });
    serde_json::from_value(page).unwrap()
}

pub fn text(value: &str) -> Value {
    json!({ "type": "text", "value": value })
}

pub fn paragraph(children: Value) -> Value {
    json!({ "type": "paragraph", "children": children })
}

pub fn code(value: &str) -> Value {
    json!({ "type": "code", "value": value })
}

pub fn emphasis(children: Value) -> Value {
    json!({ "type": "emphasis", "children": children })
}

pub fn strong(children: Value) -> Value {
    json!({ "type": "strong", "children": children })
}

pub fn link(address: &str, children: Value) -> Value {
    let target = docbinder_link::parse(address).unwrap();
    json!({
        "type": "link", "ref": target, "children": children,
        "source": { "file": "docs/a.md", "line": 1 }
    })
}

pub fn external(url: &str, children: Value) -> Value {
    json!({
        "type": "link", "ref": { "kind": "external", "url": url }, "children": children,
        "source": { "file": "docs/a.md", "line": 1 }
    })
}

pub fn cell(header: bool, children: Value) -> Value {
    json!({ "header": header, "children": children })
}
