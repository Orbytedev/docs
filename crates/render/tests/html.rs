mod support;

use docbinder_render::html;
use serde_json::{Value, json};
use support::{cell, code, external, link, page, paragraph, text};

const NASTY: &str = r#"<b> & "a" 'b'"#;
const ESCAPED: &str = "&lt;b&gt; &amp; &quot;a&quot; &#39;b&#39;";

fn render(block: Value) -> String {
    html(&page(json!([block])))
}

#[test]
fn heading_has_an_anchor_and_a_link_to_itself() {
    let heading = json!({
        "type": "heading", "level": 2, "anchor": "set-up", "children": [text("Set up")]
    });
    assert_eq!(
        render(heading),
        "<h2 id=\"set-up\">Set up<a class=\"anchor\" href=\"#set-up\" aria-label=\"Link to this section\">#</a></h2>\n"
    );
}

#[test]
fn text_code_titles_and_attributes_are_escaped() {
    let in_text = format!(">{ESCAPED}<");
    let in_attribute = format!("=\"{ESCAPED}\"");
    for (block, expected) in [
        (paragraph(json!([text(NASTY)])), &in_text),
        (paragraph(json!([code(NASTY)])), &in_text),
        (paragraph(json!([link("leaf://a", json!([text(NASTY)]))])), &in_text),
        (paragraph(json!([external(NASTY, json!([text("x")]))])), &in_attribute),
        (json!({ "type": "code", "value": NASTY }), &in_text),
        (json!({ "type": "code", "language": NASTY, "value": "" }), &format!("language-{ESCAPED}")),
        (
            json!({ "type": "heading", "level": 1, "anchor": "a", "children": [text(NASTY)] }),
            &format!(">{ESCAPED}<"),
        ),
        (
            json!({ "type": "heading", "level": 1, "anchor": NASTY, "children": [] }),
            &format!("id=\"{ESCAPED}\"><a class=\"anchor\" href=\"#{ESCAPED}\""),
        ),
        (json!({ "type": "image", "src": NASTY, "alt": "" }), &in_attribute),
        (json!({ "type": "image", "src": "a.png", "alt": NASTY }), &in_attribute),
        (json!({ "type": "tabs", "tabs": [{ "title": NASTY, "children": [] }] }), &in_text),
        (
            json!({
                "type": "symbol", "name": NASTY, "kind": "macro", "anchor": "a",
                "signature": "", "children": []
            }),
            &in_text,
        ),
        (
            json!({
                "type": "symbol", "name": "a", "kind": "macro", "anchor": NASTY,
                "signature": "", "children": []
            }),
            &in_attribute,
        ),
    ] {
        let html = render(block);
        assert!(html.contains(expected.as_str()), "{html}");
        assert!(!html.contains("<b>"), "{html}");
    }
}

#[test]
fn highlighted_code_is_escaped_and_keeps_its_text() {
    let source =
        "#include <a.h>\nconst char *s = \"<b> & 'c'\"; /* </code>\n\n*/ if (a < 1) f(&a);";
    let html = render(json!({ "type": "code", "language": "c", "value": source }));
    let mut shown = String::new();
    let mut rest = html.as_str();
    while let Some((before, after)) = rest.split_once('<') {
        shown += before;
        rest = after.split_once('>').unwrap().1;
    }
    let shown = shown
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    assert_eq!(shown, source);
}

#[test]
fn code_is_highlighted_without_javascript() {
    for (language, value, expected) in [
        ("c", "return 1; // done", "<span class=\"hl-comment\">// done</span>"),
        ("c", "return 1;", "<span class=\"hl-keyword\">return</span>"),
        ("c", "return 1;", "<span class=\"hl-number\">1</span>"),
        ("h", "int a;", "<span class=\"hl-type\">int</span>"),
        ("C", "return 1;", "<span class=\"hl-keyword\">return</span>"),
        ("cpp", "class A {};", "<span class=\"hl-type\">class</span>"),
        ("python", "x = 'a'", "<span class=\"hl-string\">&#39;a&#39;</span>"),
        ("shell", "echo \"a\"", "<span class=\"hl-string\">&quot;a&quot;</span>"),
        ("c", "void start(void) {}", "<span class=\"hl-function\">start</span>"),
        ("json", "[1]", "<span class=\"hl-number\">1</span>"),
        ("yaml", "# a", "<span class=\"hl-comment\"># a</span>"),
        ("xml", "<!-- a -->", "<span class=\"hl-comment\">&lt;!-- a --&gt;</span>"),
    ] {
        let html = render(json!({ "type": "code", "language": language, "value": value }));
        assert!(html.contains(expected), "{language}: {html}");
    }
}

#[test]
fn code_in_an_unknown_language_is_shown_without_colors() {
    let block = json!({ "type": "code", "language": "zz", "value": "int a;\n" });
    assert_eq!(render(block), "<pre><code class=\"language-zz\">int a;\n</code></pre>\n");
    let block = json!({ "type": "code", "value": "int a;" });
    assert_eq!(render(block), "<pre><code>int a;</code></pre>\n");
}

#[test]
fn internal_links_wait_for_their_docspace_and_external_links_do_not() {
    let links = json!([
        link("sym://api/start?chip=ex100", json!([text("a")])),
        link("leaf://b/c", json!([])),
        external("https://a.example/?b&c", json!([text("d")])),
        external("https://a.example", json!([])),
    ]);
    assert_eq!(
        render(paragraph(links)),
        "<p><a data-ref=\"sym://api/start?chip=ex100\">a</a><a data-ref=\"leaf://b/c\"></a><a href=\"https://a.example/?b&amp;c\">d</a><a href=\"https://a.example\">https://a.example</a></p>\n"
    );
}

#[test]
fn header_rows_are_in_the_head_of_the_table() {
    let word = |header, value: &str| cell(header, json!([paragraph(json!([text(value)]))]));
    let table = json!({ "type": "table", "rows": [
        [word(true, "A"), word(true, "B")],
        [word(true, "c"), word(false, "d")],
    ] });
    assert_eq!(
        render(table),
        "<table>\n<thead>\n<tr><th scope=\"col\">A</th><th scope=\"col\">B</th></tr>\n</thead>\n<tbody>\n<tr><th scope=\"row\">c</th><td>d</td></tr>\n</tbody>\n</table>\n"
    );
}

#[test]
fn cell_that_leaves_the_header_rows_keeps_its_height() {
    let table = json!({ "type": "table", "rows": [
        [{ "header": true, "rowspan": 2, "colspan": 3, "children": [] }],
        [cell(false, json!([]))],
    ] });
    assert_eq!(
        render(table),
        "<table>\n<tbody>\n<tr><th scope=\"col\" colspan=\"3\" rowspan=\"2\"></th></tr>\n<tr><td></td></tr>\n</tbody>\n</table>\n"
    );
}

#[test]
fn every_tab_is_shown_with_its_title() {
    let tab = |title: &str| json!({ "title": title, "children": [paragraph(json!([text("x")]))] });
    assert_eq!(
        render(json!({ "type": "tabs", "tabs": [tab("A"), tab("B")] })),
        "<div class=\"tabs\">\n<section class=\"tab\">\n<p class=\"tab-title\">A</p>\n<p>x</p>\n</section>\n<section class=\"tab\">\n<p class=\"tab-title\">B</p>\n<p>x</p>\n</section>\n</div>\n"
    );
}

#[test]
fn sanitized_html_is_written_as_it_is() {
    assert_eq!(render(json!({ "type": "html", "value": "<hr>" })), "<hr>\n");
    let inline = json!([{ "type": "html", "value": "<kbd>" }, text("<"), { "type": "html", "value": "</kbd>" }]);
    assert_eq!(render(paragraph(inline)), "<p><kbd>&lt;</kbd></p>\n");
}
