#[path = "support/round_trip.rs"]
mod round_trip;

use std::collections::BTreeSet;

use docbinder_model::Page;
use docbinder_render::{html, markdown};
use round_trip::read_again;
use serde_json::Value;

const PAGE: &str = include_str!("pages/every-kind.json");
const SCHEMA: &str = include_str!("../../../schemas/page.schema.json");

fn page() -> Page {
    serde_json::from_str(PAGE).unwrap()
}

#[test]
fn page_has_every_kind_of_block_and_inline() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let written: Value = serde_json::from_str(PAGE).unwrap();
    let mut blocks = BTreeSet::new();
    let mut inlines = BTreeSet::new();
    find_kinds(&written["content"], true, &mut blocks, &mut inlines);
    for (name, found) in [("Block", blocks), ("Inline", inlines)] {
        let kinds = schema["$defs"][name]["oneOf"].as_array().unwrap().iter();
        let kinds = kinds.map(|kind| kind["properties"]["type"]["const"].as_str().unwrap());
        assert_eq!(found, kinds.collect(), "{name}");
    }
}

fn find_kinds<'a>(
    list: &'a Value,
    are_blocks: bool,
    blocks: &mut BTreeSet<&'a str>,
    inlines: &mut BTreeSet<&'a str>,
) {
    for item in list.as_array().unwrap() {
        let kind = item["type"].as_str().unwrap();
        if are_blocks { &mut *blocks } else { &mut *inlines }.insert(kind);
        let has_blocks = matches!(kind, "note" | "symbol");
        if let Some(children) = item.get("children") {
            find_kinds(children, are_blocks && has_blocks, blocks, inlines);
        }
        let rows = item.get("rows").and_then(Value::as_array).into_iter().flatten();
        let cells = rows.flat_map(|row| row.as_array().unwrap());
        let groups = ["items", "tabs"].into_iter().filter_map(|name| item.get(name)?.as_array());
        for group in groups.flatten().chain(cells) {
            find_kinds(&group["children"], true, blocks, inlines);
        }
    }
}

#[test]
fn html_of_every_kind() {
    assert_eq!(html(&page()), include_str!("pages/every-kind.html"));
}

#[test]
fn markdown_of_every_kind() {
    assert_eq!(markdown(&page()), include_str!("pages/every-kind.md"));
}

#[test]
fn markdown_of_every_kind_is_read_without_errors() {
    let assets = ["docs/icon.svg", "docs/clock.png"];
    let read = read_again(&page(), &assets);
    assert_eq!(read.errors, Vec::<String>::new(), "{}", read.markdown);
    assert_eq!(read.page.title, page().title);
}
