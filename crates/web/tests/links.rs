mod support;

use serde_json::json;
use support::{Leaf, MemoryStore, config, heading, link, page};

#[tokio::test]
async fn links_take_the_title_of_what_they_open() {
    let mut store = MemoryStore::default();
    let to = |anchor: Option<&str>| json!({ "kind": "leaf", "leaf": "guide", "page": "next", "anchor": anchor });
    store.add_package(Leaf::new(
        &config("guide", "1", "The guide", ""),
        json!([
            page(
                "start",
                "Start",
                vec![
                    link(to(None), ""),
                    link(to(Some("part")), ""),
                    link(json!({ "kind": "leaf", "leaf": "guide" }), ""),
                ]
            ),
            page("next", "Next steps", vec![heading(2, "part", "One part")])
        ]),
    ));
    let body = store.page("/d/guide/1/start").await.body;
    for link in [
        "<a href=\"/d/guide/1/next\">Next steps</a>",
        "<a href=\"/d/guide/1/next#part\">One part</a>",
        "<a href=\"/d/guide/1/start\">The guide</a>",
    ] {
        assert!(body.contains(link), "{link}: {body}");
    }
}

#[tokio::test]
async fn a_broken_link_is_marked_and_reported() {
    let mut store = MemoryStore::default();
    let missing = json!({ "kind": "leaf", "leaf": "nothing" });
    let no_page = json!({ "kind": "leaf", "leaf": "guide", "page": "gone" });
    store.add_package(Leaf::new(
        &config("guide", "1", "Guide", ""),
        json!([page("start", "Start", vec![link(missing, "Away"), link(no_page, "")])]),
    ));
    let body = store.page("/d/guide/1/start").await.body;
    assert!(
        body.contains("<a class=\"broken-link\" title=\"docleaf &quot;nothing&quot;"),
        "{body}"
    );
    assert!(body.contains(">Away</a>"));
    assert!(body.contains(">leaf://guide/gone</a>"), "{body}");
    let broken = store.broken.lock().unwrap().clone();
    assert_eq!(broken.len(), 2, "{broken:?}");
    assert!(broken[0].starts_with("/d/guide/1/start: "), "{broken:?}");
}

#[tokio::test]
async fn a_version_written_in_a_link_is_kept_on_latest() {
    let mut store = MemoryStore::default();
    let pinned = json!({ "kind": "space", "space": "product", "version": "1" });
    let current = json!({ "kind": "space", "space": "product" });
    store.add_package(Leaf::new(
        &config("guide", "1", "Guide", ""),
        json!([page("start", "Start", vec![link(pinned, "Pinned"), link(current, "Current")])]),
    ));
    let docspace = |version: &str| {
        format!(
            "schema: 1\nid: product\nversion: \"{version}\"\nowner: team\nnav:\n  - {{ leaf: guide, version: \"1\" }}\n"
        )
    };
    store.release(&docspace("1"));
    store.release(&docspace("2"));
    let body = store.page("/product/latest/guide/start").await.body;
    assert!(body.contains("<a href=\"/product/1/\">Pinned</a>"), "{body}");
    assert!(body.contains("<a href=\"/product/latest/\">Current</a>"), "{body}");
}
