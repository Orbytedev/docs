mod support;

use serde_json::{Value, json};
use suds_adapters::adapt;
use suds_model::{Id, Source, SourceKind};
use support::{body, content, paragraph, problems, read, text};

fn target(markdown: &str) -> Value {
    content(markdown)[0]["children"][0]["ref"].clone()
}

#[test]
fn relative_paths_become_pages_of_the_same_docleaf() {
    let adapted = read(&[(
        "docs/api/p.md",
        b"# T\n\n[a](./02-format.md#header) [b](../x.md) [c](#t) [d](../x.md#c%C3%A0i)",
    )]);
    assert_eq!(problems(&adapted), Vec::<String>::new());
    let content = serde_json::to_value(&adapted.pages[0].content).unwrap();
    let refs: Vec<_> = content[1]["children"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|inline| inline.get("ref").cloned())
        .collect();
    assert_eq!(
        refs,
        [
            json!({ "kind": "leaf", "leaf": "guide", "page": "api/02-format", "anchor": "header" }),
            json!({ "kind": "leaf", "leaf": "guide", "page": "x" }),
            json!({ "kind": "leaf", "leaf": "guide", "page": "api/p", "anchor": "t" }),
            json!({ "kind": "leaf", "leaf": "guide", "page": "x", "anchor": "cài" }),
        ]
    );
}

#[test]
fn chip_goes_before_page_ids_and_relative_links_but_not_full_addresses() {
    let dir = support::docleaf(&[
        ("mg24/p.md", b"# T\n\n[a](sub/q.md#x) [b](#t) [c](leaf://guide/q) ![](i.png)"),
        ("mg24/sub/q.md", b"# Q"),
        ("mg24/i.png", b""),
    ]);
    let source = |chip| {
        let chip = Some(Id::new(chip).unwrap());
        Source { kind: SourceKind::Markdown, path: "mg24".into(), chip }
    };
    let docleaf = support::with_sources("guide", &[source("efr32mg24"), source("efr32mg26")]);
    let source = source("efr32mg24");
    let adapted = adapt(dir.path(), &docleaf, &source);
    assert_eq!(problems(&adapted), Vec::<String>::new());
    let ids: Vec<_> = adapted.pages.iter().map(|page| page.id.as_str()).collect();
    assert_eq!(ids, ["efr32mg24/p", "efr32mg24/sub/q"]);
    let nav: Vec<_> = adapted.nav.items.iter().map(|item| item.page.as_str()).collect();
    assert_eq!(nav, ids);
    let content = serde_json::to_value(&adapted.pages[0].content).unwrap();
    let inlines = content[1]["children"].as_array().unwrap();
    let pages: Vec<_> =
        inlines.iter().filter_map(|inline| inline["ref"]["page"].as_str()).collect();
    assert_eq!(pages, ["efr32mg24/sub/q", "efr32mg24/p", "q"]);
    assert_eq!(adapted.assets[0].path, "mg24/i.png");
}

#[test]
fn addresses_and_external_urls() {
    for (url, expected) in [
        (
            "leaf://boot/02#a",
            json!({ "kind": "leaf", "leaf": "boot", "page": "02", "anchor": "a" }),
        ),
        ("space://zigbee@9.1.0", json!({ "kind": "space", "space": "zigbee", "version": "9.1.0" })),
        (
            "sym://api/f?chip=mg24",
            json!({ "kind": "sym", "leaf": "api", "name": "f", "chip": "mg24" }),
        ),
        (
            "https://example.com/a.md?b#c",
            json!({ "kind": "external", "url": "https://example.com/a.md?b#c" }),
        ),
        ("mailto:a@example.com", json!({ "kind": "external", "url": "mailto:a@example.com" })),
    ] {
        assert_eq!(target(&format!("[x]({url})")), expected);
    }
}

#[test]
fn link_with_empty_text_keeps_empty_children() {
    assert_eq!(
        content("[](leaf://boot/02)"),
        json!([paragraph(json!([{
            "type": "link", "children": [],
            "ref": { "kind": "leaf", "leaf": "boot", "page": "02" },
            "source": { "file": "docs/p.md", "line": 2 },
        }]))])
    );
}

#[test]
fn every_link_keeps_its_line() {
    let markdown = "one\n[2](a.md) *x\n[3](a.md)*\n\n- y\n  [6](a.md)\n\n> [!NOTE]\n> z\n> [10](a.md)\n\n| h |\n| --- |\n| [14](a.md) |\n\n:::tabs\n:::tab A\n[18](a.md)\n:::\n\n### [21][r]\n\n[r]: a.md\n";
    fn collect(value: &Value, found: &mut Vec<(String, u64)>) {
        if value["type"] == "link" {
            let label = value["children"][0]["value"].as_str().unwrap().to_owned();
            assert_eq!(value["source"]["file"], "docs/p.md");
            found.push((label, value["source"]["line"].as_u64().unwrap()));
        }
        match value {
            Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
            Value::Object(map) => map.values().for_each(|item| collect(item, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    collect(&content(markdown), &mut found);
    assert_eq!(found.len(), 7);
    for (label, line) in found {
        assert_eq!(label.parse::<u64>().unwrap() + 1, line, "link {label}");
    }
}

#[test]
fn wrong_links_are_errors_and_keep_their_text() {
    for (url, problem) in [
        ("leaf:boot", "\"leaf:boot\": write leaf:// with two slashes"),
        ("sym://api", "\"sym://api\": write a symbol as sym://<docleaf>/<name>"),
        ("", "the link has no address"),
        ("#", "\"#\": the part after # is empty, has spaces or is not UTF-8"),
        ("a.md#b%20c", "\"a.md#b%20c\": the part after # is empty, has spaces or is not UTF-8"),
        ("../../a.md", "\"../../a.md\" leaves the source directory"),
        ("../other/a.md", "\"../other/a.md\" leaves the source directory"),
        ("/a.md", "\"/a.md\" must be a relative path"),
        ("//example.com/a", "\"//example.com/a\" must be a relative path"),
        ("a.pdf", "\"a.pdf\" is not a Markdown page"),
        ("a", "\"a\" is not a Markdown page"),
        (
            "my%20page.md",
            "\"my page\" is not a valid page: expected a relative path of letters, digits, dots, hyphens and underscores",
        ),
        ("javascript:alert(1)", "\"javascript:\" links are not allowed"),
        ("ftp://example.com", "\"ftp:\" links are not allowed"),
    ] {
        let body = body(&format!("[text]({url})"));
        assert_eq!(body.problems, [format!("error docs/p.md:2 {problem}")], "{url}");
        assert_eq!(body.content, json!([paragraph(json!([text("text")]))]), "{url}");
    }
}

#[test]
fn external_link_without_text_is_an_error() {
    let body = body("[](https://example.com)");
    assert_eq!(body.problems, ["error docs/p.md:2 an external link needs text"]);
}

#[test]
fn link_title_is_a_warning() {
    let body = body("[x](a.md \"hover\")");
    assert_eq!(body.problems, ["warning docs/p.md:2 the title \"hover\" is not shown"]);
}

#[test]
fn hard_coded_site_url_is_a_warning_with_an_address() {
    let body = body("[x](https://docs.silabs.com/zigbee/9.1.0/boot/02-format#header)");
    assert_eq!(
        body.problems,
        [
            "warning docs/p.md:2 the link always opens docs.silabs.com, whatever docspace is being read"
        ]
    );
    assert_eq!(body.suggestions, [Some("use leaf://boot/02-format#header".to_owned())]);
    assert_eq!(body.content[0]["children"][0]["ref"]["kind"], "external");
}

#[test]
fn broken_example_reports_what_can_be_seen_without_other_docleafs() {
    let markdown = include_bytes!("../../../examples/broken/markdown/docs/index.md");
    let adapted = read(&[("docs/index.md", markdown)]);
    let lines: Vec<_> = adapted.diagnostics.iter().map(|d| d.source.line).collect();
    assert_eq!(lines, [9, 10]);
}

#[test]
fn text_that_looks_like_a_broken_link_is_a_warning() {
    let body =
        body("one\n[*x*](my page.md) and [y][missing]\n`a[i][j]` \n\n| [z](a b.md) |\n| --- |\n");
    assert_eq!(
        body.problems,
        [
            "warning docs/p.md:3 this text looks like a link but is not one",
            "warning docs/p.md:3 this text looks like a link but is not one",
            "warning docs/p.md:6 this text looks like a link but is not one",
        ]
    );
}
