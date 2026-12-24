use serde_json::{Value, json};
use suds_model::{Block, Id, Inline, Page, PageId, Ref, Version};

fn page(content: Value) -> Value {
    json!({ "schema": 1, "id": "01-overview", "title": "Overview", "content": content })
}

#[test]
fn link_matches_the_design_document() {
    let link = json!({
        "type": "link",
        "ref": { "kind": "leaf", "leaf": "bootloader-guide", "page": "02-format", "anchor": "header" },
        "children": [{ "type": "text", "value": "File format" }],
        "source": { "file": "docs/01-overview.md", "line": 42 }
    });
    let inline: Inline = serde_json::from_value(link.clone()).unwrap();
    assert_eq!(serde_json::to_value(&inline).unwrap(), link);
    let Inline::Link { target, .. } = inline else { panic!("not a link") };
    assert_eq!(target.to_string(), "leaf://bootloader-guide/02-format#header");
}

#[test]
fn unknown_block_is_an_error() {
    let error = serde_json::from_value::<Page>(page(json!([{ "type": "video", "src": "a.mp4" }])));
    assert!(error.unwrap_err().to_string().contains("video"));
}

#[test]
fn unknown_field_in_a_block_is_an_error() {
    let block = json!({ "type": "code", "value": "x", "lang": "c" });
    assert!(serde_json::from_value::<Block>(block).is_err());
}

#[test]
fn addresses_are_written_in_full() {
    let id = |s| Id::new(s).unwrap();
    let cases = [
        (Ref::Leaf { leaf: id("a"), page: None, anchor: Some("x".into()) }, "leaf://a#x"),
        (
            Ref::Space { space: id("s"), version: None, leaf: None, page: None, anchor: None },
            "space://s",
        ),
        (
            Ref::Space {
                space: id("s"),
                version: Some(Version::new("1.0").unwrap()),
                leaf: Some(id("a")),
                page: Some(PageId::new("p").unwrap()),
                anchor: Some("x".into()),
            },
            "space://s@1.0/a/p#x",
        ),
        (
            Ref::Sym { leaf: id("a"), name: "f".into(), chip: Some(id("efr32mg24")) },
            "sym://a/f?chip=efr32mg24",
        ),
        (Ref::External { url: "https://example.com/".into() }, "https://example.com/"),
    ];
    for (reference, address) in cases {
        assert_eq!(reference.to_string(), address);
    }
}
