mod support;

use docbinder_link::ResolveError;
use docbinder_model::{Id, Ref};
use docbinder_render::{FillError, LinkTarget, fill_assets, fill_links, html};
use serde_json::json;
use support::{emphasis, external, link, page, paragraph, text};

fn target(href: &str, title: &str) -> LinkTarget {
    LinkTarget { href: href.to_owned(), title: title.to_owned(), broken: None }
}

fn fill(html: &str) -> String {
    fill_links(html, |reference| -> Result<_, ResolveError> {
        Ok(target(&format!("/z/1/{reference}?a&\"b\""), "A <b> & \"c\""))
    })
    .unwrap()
}

#[test]
fn links_open_the_target_in_the_docspace_being_read() {
    let html = html(&page(json!([paragraph(json!([
        text("a "),
        link("leaf://b/c#d", json!([emphasis(json!([text("e")]))])),
        external("https://a.example", json!([text("f")])),
    ]))])));
    assert_eq!(
        fill(&html),
        "<p>a <a href=\"/z/1/leaf://b/c#d?a&amp;&quot;b&quot;\"><em>e</em></a><a href=\"https://a.example\">f</a></p>\n"
    );
}

#[test]
fn link_without_text_shows_the_title_of_its_target() {
    let html = html(&page(json!([paragraph(json!([link("leaf://b", json!([]))]))])));
    assert!(fill(&html).contains(">A &lt;b&gt; &amp; &quot;c&quot;</a>"));
}

#[test]
fn every_address_reaches_the_resolver_unchanged() {
    let addresses = [
        "leaf://a",
        "leaf://a/b/c#à\"'<&>",
        "leaf://a/b#100%2541",
        "space://s@1.0/a/b#c",
        "sym://a/operator<<",
        "sym://a/operator%2F",
        "leaf://a/b#operator%20bool",
        "sym://a/b?chip=ex100",
    ];
    let links: Vec<_> = addresses.iter().map(|address| link(address, json!([]))).collect();
    let mut found = Vec::new();
    fill_links(&html(&page(json!([paragraph(json!(links))]))), |reference| {
        found.push(reference.clone());
        Ok::<_, ResolveError>(target("", ""))
    })
    .unwrap();
    let expected: Vec<Ref> = addresses.iter().map(|a| docbinder_link::parse(a).unwrap()).collect();
    assert_eq!(found, expected);
}

#[test]
fn text_that_looks_like_a_link_is_left_alone() {
    let written = "<a data-ref=\"leaf://a\"></a><img data-asset=\"a.png\">";
    let html = html(&page(json!([
        paragraph(json!([text(written), { "type": "code", "value": written }])),
        { "type": "code", "language": "xml", "value": written },
        { "type": "image", "src": "a.png", "alt": written },
    ])));
    assert_eq!(fill(&html), html);
    assert_eq!(fill_assets(&html, |path| path.to_owned()).matches(" src=").count(), 1);
}

#[test]
fn link_that_cannot_be_resolved_is_an_error() {
    let missing = ResolveError::DocleafNotFound(Id::new("b").unwrap());
    let result = fill_links("<a data-ref=\"leaf://b\">x</a>", |_| Err(missing.clone()));
    assert_eq!(result, Err(FillError::Unresolved(missing)));
}

#[test]
fn address_that_cannot_be_read_is_an_error() {
    let result =
        fill_links("<a data-ref=\"leaf:b\">x</a>", |_| Ok::<_, ResolveError>(target("", "")));
    assert_eq!(
        result.unwrap_err().to_string(),
        "cannot read the link address \"leaf:b\": write leaf:// with two slashes"
    );
}

#[test]
fn images_get_the_address_of_their_package() {
    let html = html(&page(json!([
        { "type": "image", "src": "docs/a&b.png", "alt": "A" },
        paragraph(json!([text("x"), { "type": "image", "src": "c.svg", "alt": "" }])),
    ])));
    assert_eq!(
        fill_assets(&html, |path| format!("/assets/1\"/{path}")),
        "<p><img src=\"/assets/1&quot;/docs/a&amp;b.png\" alt=\"A\"></p>\n<p>x<img src=\"/assets/1&quot;/c.svg\" alt=\"\"></p>\n"
    );
}

#[test]
fn a_link_that_opens_nothing_is_marked_instead_of_pointing_somewhere() {
    let html = html(&page(json!([paragraph(json!([
        link("leaf://a", json!([text("b")])),
        link("leaf://c", json!([])),
    ]))])));
    let filled = fill_links(&html, |reference| -> Result<_, ResolveError> {
        Ok(LinkTarget {
            broken: Some(format!("no \"{reference}\"")),
            ..target("", &reference.to_string())
        })
    })
    .unwrap();
    assert_eq!(
        filled,
        "<p><a class=\"broken-link\" title=\"no &quot;leaf://a&quot;\">b</a><a class=\"broken-link\" title=\"no &quot;leaf://c&quot;\">leaf://c</a></p>\n"
    );
}
