#[path = "support/round_trip.rs"]
mod round_trip;
mod support;

use std::path::Path;

use docbinder_adapters::adapt;
use docbinder_model::{Block, Inline, Page, Ref};
use docbinder_render::{html, markdown};
use round_trip::{Read, read_again};
use serde_json::{Value, json};
use support::{cell, code, emphasis, external, link, page, paragraph, strong, text};

fn title() -> Value {
    json!({ "type": "heading", "level": 1, "anchor": "clock", "children": [text("Clock")] })
}

fn write(block: Value) -> String {
    markdown(&page(json!([block])))
}

fn assert_reads_the_same(mut blocks: Vec<Value>) {
    blocks.insert(0, title());
    let page = page(json!(blocks));
    let Read { markdown, page: read, errors } = read_again(&page, &["docs/a (1)%.png"]);
    assert_eq!(errors, Vec::<String>::new(), "{markdown}");
    let empty_page = support::page(json!([]));
    for (index, written) in page.content.iter().enumerate() {
        let show = |block: Option<&Block>| {
            html(&Page { content: block.into_iter().cloned().collect(), ..empty_page.clone() })
        };
        assert_eq!(
            show(read.content.get(index)),
            show(Some(written)),
            "{}",
            write(serde_json::to_value(written).unwrap())
        );
    }
    assert_eq!(read.content.len(), page.content.len(), "{markdown}");
}

fn word(header: bool, value: &str) -> Value {
    cell(header, json!([paragraph(json!([text(value)]))]))
}

fn item(children: Value) -> Value {
    json!({ "children": children })
}

fn list(ordered: bool, items: Value) -> Value {
    json!({ "type": "list", "ordered": ordered, "items": items })
}

#[test]
fn common_text_stays_easy_to_read() {
    for (children, expected) in [
        (
            json!([text("Call sensor_init(), then a < b & c.")]),
            "Call sensor_init(), then a \\< b & c.",
        ),
        (json!([strong(json!([text("Note:")])), text(" x")]), "**Note:** x"),
        (json!([emphasis(json!([code("a")])), text(".")]), "*`a`*."),
        (json!([text("a"), { "type": "break" }, text("b")]), "a\\\nb"),
        (json!([link("leaf://a/b#c", json!([text("d")]))]), "[d](leaf://a/b#c)"),
        (json!([link("space://s@1.0/a", json!([]))]), "[](space://s@1.0/a)"),
        (
            json!([external("https://a.example/?b=c&d=e", json!([text("d")]))]),
            "[d](https://a.example/?b=c&d=e)",
        ),
    ] {
        assert_eq!(write(paragraph(children)), format!("{expected}\n"));
    }
}

#[test]
fn blocks_have_their_usual_form() {
    for (block, expected) in [
        (
            list(
                false,
                json!([
                    item(json!([
                        paragraph(json!([text("a")])),
                        list(true, json!([item(json!([paragraph(json!([text("b")]))]))]))
                    ])),
                    item(json!([paragraph(json!([text("c")]))]))
                ]),
            ),
            "- a\n\n  1. b\n- c\n",
        ),
        (
            json!({ "type": "table", "rows": [[word(true, "a"), word(true, "b")], [word(false, "c"), word(false, "d|e")]] }),
            "| a | b |\n| --- | --- |\n| c | d\\|e |\n",
        ),
        (
            json!({ "type": "code", "language": "c", "value": "int a;\n\nint b;" }),
            "```c\nint a;\n\nint b;\n```\n",
        ),
        (json!({ "type": "code", "value": "```\na\n```" }), "````\n```\na\n```\n````\n"),
        (
            json!({ "type": "note", "kind": "danger", "children": [paragraph(json!([text("a")])), paragraph(json!([text("b")]))] }),
            "> [!CAUTION]\n> a\n>\n> b\n",
        ),
        (
            json!({ "type": "tabs", "tabs": [{ "title": "A", "children": [paragraph(json!([text("a")]))] }, { "title": "B", "children": [] }] }),
            "::::tabs\n:::tab A\na\n:::\n:::tab B\n:::\n::::\n",
        ),
        (
            json!({ "type": "image", "src": "docs/a (1)%.png", "alt": "A" }),
            "![A](../../assets/docs/a%20%281%29%25.png)\n",
        ),
        (json!({ "type": "html", "value": "<hr>" }), "<hr>\n"),
        (
            json!({ "type": "symbol", "name": "app_init", "kind": "function", "anchor": "app_init", "signature": "void app_init(void)", "chip": "ex100", "children": [paragraph(json!([text("a")]))] }),
            "### app_init\n\nChip: ex100\n\n```c\nvoid app_init(void)\n```\n\na\n",
        ),
    ] {
        assert_eq!(write(block), expected);
    }
}

#[test]
fn every_short_sequence_of_inlines_reads_the_same() {
    let nested = |children: Value| [emphasis(children.clone()), strong(children)];
    let mut parts: Vec<Value> = [
        "a", " b ", "*", "_", "`", "[", "]", "(", ")", "!", "<b>", "&amp;", "&", "lt;", "\\", "#",
        "-", "1.", "+", ">", "|", ":::", "~~~", "=", "é", "“", "😀",
    ]
    .map(text)
    .to_vec();
    parts.extend(["a", "`", "``b", " a ", "|", "\\", "*"].map(code));
    parts.extend(nested(json!([text("a")])));
    parts.extend(nested(json!([text("(a)")])));
    parts.extend(nested(json!([text(" a ")])));
    parts.extend(nested(json!([emphasis(json!([text("a")]))])));
    parts.extend(nested(json!([strong(json!([text("a")])), text("b")])));
    parts.push(link("leaf://a/b#c()<&amp;>*_`\\|", json!([strong(json!([text("a")]))])));
    parts.push(link("leaf://a", json!([])));
    parts.push(external("https://a.example/a b\\", json!([text("a]")])));
    parts.push(json!({ "type": "image", "src": "docs/a (1)%.png", "alt": "a *b* ]" }));
    parts.push(json!({ "type": "break" }));
    parts.push(json!({ "type": "html", "value": "<wbr>" }));

    let mut blocks = Vec::new();
    for first in &parts {
        for last in &parts {
            blocks.push(json!([first, last]));
            blocks.extend(
                parts.iter().map(|middle| json!([text("x"), first, middle, last, text("x")])),
            );
        }
    }
    let mut blocks: Vec<_> = blocks.into_iter().map(|line| paragraph(normal(line))).collect();
    let texts = parts.iter().filter(|part| part["type"] == "text");
    for first in texts.clone() {
        for last in texts.clone() {
            let value =
                format!("{}{}", first["value"].as_str().unwrap(), last["value"].as_str().unwrap());
            blocks.push(paragraph(normal(json!([text(&value)]))));
        }
    }
    std::thread::scope(|scope| {
        for blocks in blocks.chunks(blocks.len().div_ceil(8)) {
            scope.spawn(|| assert_reads_the_same(blocks.to_vec()));
        }
    });
}

fn normal(children: Value) -> Value {
    let mut joined: Vec<Value> = Vec::new();
    for part in children.as_array().unwrap() {
        match (joined.last_mut(), part["type"].as_str()) {
            (Some(last), Some("text")) if last["type"] == "text" => {
                let value =
                    last["value"].as_str().unwrap().to_owned() + part["value"].as_str().unwrap();
                *last = text(&value);
            }
            _ => joined.push(part.clone()),
        }
    }
    json!(joined)
}

#[test]
fn nested_formatting_reads_the_same() {
    let inner = [
        json!([emphasis(json!([text("a")]))]),
        json!([strong(json!([text("a")]))]),
        json!([text("a"), emphasis(json!([text("b")])), text("c")]),
        json!([
            text("a"),
            strong(json!([text("b"), emphasis(json!([text("c")])), text("d")])),
            text("e")
        ]),
        json!([text("a "), strong(json!([text("b")]))]),
        json!([]),
    ];
    let mut blocks = Vec::new();
    for children in &inner {
        for outer in [emphasis(children.clone()), strong(children.clone())] {
            blocks.push(paragraph(json!([outer])));
            blocks.push(paragraph(json!([text("x"), outer, text("x")])));
            blocks.push(paragraph(json!([link("leaf://a", json!([outer]))])));
        }
    }
    assert_reads_the_same(blocks);
}

#[test]
fn blocks_that_look_alike_stay_apart() {
    let words = |ordered| {
        list(
            ordered,
            json!([
                item(json!([paragraph(json!([text("a")]))])),
                item(json!([])),
                item(json!([paragraph(json!([text("b")]))]))
            ]),
        )
    };
    let note = json!({ "type": "note", "kind": "note", "children": [words(true), words(true), { "type": "code", "value": "a\n\n  b" }] });
    let deep = list(
        true,
        json!([
            item(json!([note, words(false), words(false)])),
            item(json!([{ "type": "code", "language": "c", "value": "\n  a\n" }]))
        ]),
    );
    let html = json!({ "type": "html", "value": "<pre>a\n\n\n*b*</pre>" });
    assert_eq!(write(html), "<pre>a\n&#32;\n&#32;\n*b*</pre>\n");
    assert_reads_the_same(vec![
        words(false),
        words(false),
        words(false),
        words(true),
        words(true),
        note.clone(),
        note,
        deep,
        json!({ "type": "html", "value": "<hr>" }),
        paragraph(json!([text("a")])),
    ]);
}

#[test]
fn headings_read_the_same() {
    let heading = |level: u8, anchor: &str, children: Value| json!({ "type": "heading", "level": level, "anchor": anchor, "children": children });
    assert_reads_the_same(vec![
        heading(2, "c-", json!([text("C #")])),
        heading(3, "ab-", json!([text("a"), { "type": "break" }, text("b ##")])),
        heading(6, "1-x", json!([text("1. x")])),
        heading(2, "a_b", json!([code("a_b")])),
    ]);
}

#[test]
fn tabs_inside_tabs_and_code_with_colons_read_the_same() {
    let tabs = |children: Value| json!({ "type": "tabs", "tabs": [{ "title": "A *b* & c", "children": children }, { "title": "B", "children": [] }] });
    let colons = json!({ "type": "code", "value": "::::::\na" });
    assert_reads_the_same(vec![tabs(json!([
        tabs(json!([tabs(json!([paragraph(json!([text(":::")]))]))])),
        colons,
        list(false, json!([item(json!([tabs(json!([]))]))])),
    ]))]);
}

#[test]
fn title_of_a_tab_reads_the_same() {
    for title in ["A &amp; B", "\\*", "a\\", "&", "&lt", "\\&lt;", "`a` [b](c) <d>", "::: a"] {
        let tabs = json!({ "type": "tabs", "tabs": [{ "title": title, "children": [] }] });
        assert_reads_the_same(vec![tabs]);
    }
}

#[test]
fn html_that_does_not_start_an_html_block_shows_the_same_text() {
    for value in ["**x**", "# x", "[a](b) &amp;amp; &lt;b&gt; <b>_c_</b>", "<b>*x*</b>\n- y\n\nz"] {
        let block = json!({ "type": "html", "value": value });
        let read = read_again(&page(json!([title(), block])), &[]);
        assert_eq!(read.errors, Vec::<String>::new(), "{}", read.markdown);
        let content = Page { content: read.page.content[1..].to_vec(), ..read.page };
        assert_eq!(html(&content), format!("<p>{value}</p>\n"), "{}", read.markdown);
    }
}

#[test]
fn html_after_preformatted_text_shows_the_same_text() {
    assert_eq!(
        write(json!({ "type": "html", "value": "<pre>\n*a*\n\n</pre> b\n**x**\n<hr>" })),
        "<pre>\n*a*\n&#32;\n</pre> b\n\n\\*\\*x\\*\\*&#10;<hr>\n"
    );
}

#[test]
fn html_blocks_read_the_same() {
    let values = [
        "<div>**x**</div>",
        "<details><summary>a</summary>\n*b*\n</details>",
        "<span title=\"a\">\n**x**\n</span>",
        "<pre>\n**x**\n</pre>",
        "<hr>",
    ];
    for value in values {
        assert_reads_the_same(vec![json!({ "type": "html", "value": value })]);
    }
    assert_eq!(write(json!({ "type": "html", "value": "</div>" })), "</div>\n");
}

#[test]
fn simple_tables_read_the_same() {
    let line = |children: Value| cell(false, json!([paragraph(children)]));
    assert_reads_the_same(vec![json!({ "type": "table", "rows": [
        [word(true, "a"), word(true, "")],
        [line(json!([code("a|b"), text("|"), link("leaf://a/b#c|d", json!([text("|")]))])), cell(false, json!([]))],
        [line(json!([text("a"), { "type": "break" }, text("b")])), cell(false, json!([{ "type": "image", "src": "docs/a (1)%.png", "alt": "|" }]))],
    ] })]);
}

#[test]
fn table_that_markdown_cannot_show_keeps_its_cells_and_links() {
    let table = json!({ "type": "table", "rows": [
        [{ "header": true, "colspan": 2, "children": [paragraph(json!([text("a")]))] }],
        [
            cell(false, json!([paragraph(json!([link("leaf://a/b", json!([]))])), { "type": "code", "value": "|" }])),
            word(false, "\\|"),
        ],
    ] });
    assert_eq!(
        write(table.clone()),
        "<table>\n<tr>\n<th colspan=\"2\">\n\na\n\n</th>\n</tr>\n<tr>\n<td>\n\n[](leaf://a/b)\n\n```\n|\n```\n\n</td>\n<td>\n\n\\\\|\n\n</td>\n</tr>\n</table>\n"
    );
    let read = read_again(&page(json!([title(), table])), &[]);
    assert_eq!(read.errors, Vec::<String>::new());
    let mut links = Vec::new();
    find_links(&read.page.content, &mut links);
    assert_eq!(links, [docbinder_link::parse("leaf://a/b").unwrap()]);
}

#[test]
fn tables_with_odd_rows_are_not_cut() {
    for rows in [
        json!([[word(true, "a")], [word(false, "b"), word(false, "c")]]),
        json!([[word(false, "a")], [word(false, "c")]]),
        json!([[word(true, "a")], [word(true, "c")]]),
        json!([
            [word(true, "a")],
            [word(false, "`b\\|")],
            [cell(false, json!([paragraph(json!([code("c\\|")]))]))]
        ]),
    ] {
        let markdown = write(json!({ "type": "table", "rows": rows }));
        assert!(markdown.starts_with("<table>\n") && markdown.contains("c"), "{markdown}");
    }
    assert_eq!(write(json!({ "type": "table", "rows": [] })), "\n");
}

#[test]
fn examples_read_the_same() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/docleafs");
    for (docleaf, kind, path) in [
        ("bootloader-guide", "markdown", "docs"),
        ("sensor-api", "doxygen", "Doxyfile"),
        ("network-guide", "dita", "network-guide.ditamap"),
    ] {
        let root = examples.join(docleaf);
        let docleaf = round_trip::docleaf(docleaf, kind, path);
        let pages = adapt(&root, &docleaf, &docleaf.sources[0]).pages;
        assert!(!pages.is_empty());
        for page in pages {
            let Read { markdown, page: read, errors } = read_again(&page, &[]);
            assert_eq!(errors, Vec::<String>::new(), "{markdown}");
            assert_eq!(read.title, page.title);
            if kind == "markdown" {
                assert_eq!(html(&read), html(&page), "{markdown}");
            }
        }
    }
}

fn find_links(blocks: &[Block], links: &mut Vec<Ref>) {
    for block in blocks {
        if let Block::Paragraph { children } = block {
            links.extend(children.iter().filter_map(|child| match child {
                Inline::Link { target, .. } => Some(target.clone()),
                _ => None,
            }));
        }
    }
}
