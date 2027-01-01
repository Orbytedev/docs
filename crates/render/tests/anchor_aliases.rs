mod support;

use docbinder_model::XrefAnchor;
use docbinder_render::{add_anchor_aliases, html};
use serde_json::json;
use support::{page, paragraph, text};

fn anchor(id: &str, aliases: &[&str]) -> XrefAnchor {
    XrefAnchor {
        id: id.to_owned(),
        title: String::new(),
        aliases: aliases.iter().map(|alias| (*alias).to_owned()).collect(),
    }
}

#[test]
fn an_old_name_is_put_before_the_element_that_has_the_new_one() {
    let html = html(&page(json!([
        paragraph(json!([text("id=\"a&b\"")])),
        { "type": "heading", "level": 2, "anchor": "a&b", "children": [text("A")] },
        { "type": "symbol", "name": "f", "kind": "function", "anchor": "f",
          "signature": "void f(void)", "children": [] }
    ])));
    let added = add_anchor_aliases(
        &html,
        &[anchor("a&b", &["old", "o\"ld"]), anchor("f", &["g"]), anchor("gone", &["x"])],
    );
    let expected = html
        .replace(
            "<h2 id=",
            "<span class=\"anchor-alias\" id=\"old\"></span><span class=\"anchor-alias\" id=\"o&quot;ld\"></span><h2 id=",
        )
        .replace(
            "<section class=\"symbol",
            "<span class=\"anchor-alias\" id=\"g\"></span><section class=\"symbol",
        );
    assert_eq!(added, expected);
}
