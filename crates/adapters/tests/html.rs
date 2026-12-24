mod support;

use serde_json::json;
use support::{body, content, html, paragraph, text};

#[test]
fn allowed_html_is_kept_around_markdown() {
    assert_eq!(
        content(
            "\n<details open>\n<summary>More &amp; <b>more</b></summary>\n\n*x*\n\n</details>\n"
        ),
        json!([
            html("<details open=\"\">\n<summary>More &amp; <b>more</b></summary>"),
            paragraph(json!([{ "type": "emphasis", "children": [text("x")] }])),
            html("</details>"),
        ])
    );
    assert_eq!(
        content("H<sub>2</sub>O<br/>"),
        json!([paragraph(json!([
            text("H"),
            html("<sub>"),
            text("2"),
            html("</sub>"),
            text("O"),
            html("<br>")
        ]))])
    );
}

#[test]
fn comments_are_dropped() {
    assert_eq!(
        content("\n<!-- note\n\nto self -->\n\nx <!-- y -->"),
        json!([paragraph(json!([text("x ")]))])
    );
}

#[test]
fn markup_that_is_not_a_tag_or_comment_is_an_error() {
    for (markdown, problem) in [
        ("\n<?php\necho 1;\n?>\n", "3 HTML <?...?> is not supported"),
        ("a <?php echo 1; ?>", "2 HTML <?...?> is not supported"),
        ("\n<![CDATA[\nx\n]]>\n", "3 HTML <![CDATA[...]]> is not supported"),
        ("a <![CDATA[x]]>", "2 HTML <![CDATA[...]]> is not supported"),
        (
            "\n<!ELEMENT br EMPTY>\n",
            "3 HTML markup that is not a tag or a comment is not supported",
        ),
    ] {
        assert_eq!(body(markdown).problems, [format!("error docs/p.md:{problem}")], "{markdown}");
    }
    assert_eq!(content("\n<!--?x?-->\n\n<!--[CDATA[x]]-->\n"), json!([]));
}

#[test]
fn spaces_around_a_link_address_are_dropped() {
    assert_eq!(
        content("\n<p><a href=\" https://example.com/a\n\">x</a></p>\n"),
        json!([html("<p><a href=\"https://example.com/a\">x</a></p>")])
    );
}

#[test]
fn dangerous_html_is_removed_with_a_warning() {
    for (markdown, kept, problem) in [
        (
            "\n<script>\nalert(1)\n\nalert(2)\n</script>\n",
            json!([]),
            "3 HTML tag <script> was removed",
        ),
        (
            "\n<div>\n<SCRIPT>alert(1)</SCRIPT></div>\n",
            json!([html("<div>\n</div>")]),
            "4 HTML tag <script> was removed",
        ),
        (
            "a<script>alert(1)</script>",
            json!([paragraph(json!([text("a")]))]),
            "2 HTML tag <script> was removed",
        ),
        (
            "\n<div onclick=\"alert(1)\">x</div>\n",
            json!([html("<div>x</div>")]),
            "3 HTML attribute onclick of <div> was removed",
        ),
        (
            "\n<div style='x'>x</div>\n",
            json!([html("<div>x</div>")]),
            "3 HTML attribute style of <div> was removed",
        ),
        (
            "\n<div><a href=\"javascript:alert(1)\">x</a></div>\n",
            json!([html("<div><a>x</a></div>")]),
            "3 HTML attribute href of <a> was removed",
        ),
        (
            "\n<div><a href=\" java&#10;script:alert(1)\">x</a></div>\n",
            json!([html("<div><a>x</a></div>")]),
            "3 HTML attribute href of <a> was removed",
        ),
        (
            "\n<svg><svg></svg><script>x</script><p>y</p></svg>\n",
            json!([]),
            "3 HTML tag <svg> was removed",
        ),
        (
            "\n<div><font>x</font></div>\n",
            json!([html("<div>x</div>")]),
            "3 HTML tag <font> was removed",
        ),
        (
            "\n<iframe src=\"https://example.com\"></iframe>\n",
            json!([]),
            "3 HTML tag <iframe> was removed",
        ),
    ] {
        let body = body(markdown);
        assert_eq!(body.content, kept, "{markdown}");
        assert_eq!(body.problems, [format!("warning docs/p.md:{problem}")], "{markdown}");
    }
}

#[test]
fn text_and_attributes_are_escaped_again() {
    assert_eq!(
        content("\n<div title='\"&lt;x&gt;\"'>&lt;script&gt;</div>\n"),
        json!([html("<div title=\"&quot;&lt;x&gt;&quot;\">&lt;script&gt;</div>")])
    );
}

#[test]
fn unbalanced_html_is_an_error() {
    for (markdown, problem) in [
        ("\n<div>\n\ntext\n", "3 <div> is not closed"),
        ("a </b>", "2 </b> does not close anything"),
        ("\n<div><p>x</div>\n", "3 </div> comes before </p>"),
        ("*<b>x*</b>", "2 <b> is not closed"),
        ("a <script>x", "2 <script> is not closed"),
        ("\n<div class\n", "3 the HTML ends in the middle of a tag or comment"),
        ("\n<!-- x\n", "3 the HTML ends in the middle of a tag or comment"),
    ] {
        let problems = body(markdown).problems;
        assert!(
            problems.contains(&format!("error docs/p.md:{problem}")),
            "{markdown}: {problems:?}"
        );
    }
}

#[test]
fn html_links_and_images_must_be_checkable() {
    assert_eq!(
        content("\n<p><a href=\"https://example.com/?a&amp;b\">x</a></p>\n"),
        json!([html("<p><a href=\"https://example.com/?a&amp;b\">x</a></p>")])
    );
    for (markdown, problem) in [
        ("<a href=\"b.md\">x</a>", "error docs/p.md:2 HTML links can only open external URLs"),
        ("<a href=\"leaf://b\">x</a>", "error docs/p.md:2 HTML links can only open external URLs"),
        (
            "<a href=\"leaf:b\">x</a>",
            "error docs/p.md:2 \"leaf:b\": write leaf:// with two slashes",
        ),
        ("<img src=\"b.png\">", "error docs/p.md:2 HTML images are not supported"),
        (
            "<a href=\"https://docs.silabs.com/zigbee\">x</a>",
            "warning docs/p.md:2 the link always opens docs.silabs.com, whatever docspace is being read",
        ),
    ] {
        assert_eq!(body(markdown).problems, [problem], "{markdown}");
    }
}

#[test]
fn self_closing_tags_do_not_remove_what_follows() {
    for (markdown, tag) in [
        ("\n<div><svg/>x</div>\n", "svg"),
        ("\n<div><iframe />x</div>\n", "iframe"),
        ("\n<div><svg><svg/></svg>x</div>\n", "svg"),
    ] {
        let body = body(markdown);
        assert_eq!(body.content, json!([html("<div>x</div>")]), "{markdown}");
        assert_eq!(body.problems, [format!("warning docs/p.md:3 HTML tag <{tag}> was removed")]);
    }
}
