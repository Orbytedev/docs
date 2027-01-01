mod support;

use std::fs;
use std::path::Path;

use docbinder_adapters::adapt;
use docbinder_model::Docleaf;
use serde_json::{Value, json};
use support::{body, content, docleaf, paragraph, problems, read, read_source, text};

fn cell(header: bool, children: Value) -> Value {
    json!({ "header": header, "colspan": 1, "rowspan": 1, "children": children })
}

#[test]
fn bootloader_guide_matches_the_expected_files() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = crate_dir.join("../../examples/docleafs/bootloader-guide");
    let config =
        Docleaf::from_yaml(&fs::read_to_string(root.join("docleaf.yaml")).unwrap()).unwrap();
    let adapted = adapt(&root, &config, &config.sources[0]);

    assert_eq!(problems(&adapted), Vec::<String>::new());
    let ids: Vec<_> = adapted.pages.iter().map(|page| page.id.as_str()).collect();
    assert_eq!(ids, ["01-overview", "02-format"]);
    let expected = |name: &str| -> Value {
        let path = crate_dir.join("tests/expected/bootloader-guide").join(name);
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    };
    for page in &adapted.pages {
        assert_eq!(serde_json::to_value(page).unwrap(), expected(&format!("{}.json", page.id)));
    }
    assert_eq!(serde_json::to_value(&adapted.nav).unwrap(), expected("nav.json"));
}

#[test]
fn pages_are_sorted_by_path_and_named_after_it() {
    let adapted = read(&[
        ("docs/b.md", b"# B"),
        ("docs/a-z.md", b"# A-Z"),
        ("docs/a/2.md", b"# A2"),
        ("docs/a/1.md", b"# A1"),
        ("docs/a/notes.txt", b"not a page"),
        ("docs/.hidden.md", b"not a page"),
    ]);
    assert_eq!(problems(&adapted), Vec::<String>::new());
    let nav: Vec<_> =
        adapted.nav.items.iter().map(|i| (i.page.as_str(), i.title.as_str())).collect();
    assert_eq!(nav, [("a/1", "A1"), ("a/2", "A2"), ("a-z", "A-Z"), ("b", "B")]);
}

#[test]
fn title_is_the_plain_text_of_the_first_level_1_heading() {
    let adapted = read(&[("docs/p.md", b"## Before\n\n# The `boot` *guide*\n\n# Second")]);
    assert_eq!(adapted.pages[0].title, "The boot guide");
}

#[test]
fn page_without_a_level_1_heading_is_an_error() {
    let adapted = read(&[("docs/p.md", b"## Only level 2\n"), ("docs/q.md", b"")]);
    assert_eq!(
        problems(&adapted),
        ["error docs/p.md:1 the page has no title", "error docs/q.md:1 the page has no title",]
    );
}

#[test]
fn invalid_page_name_is_an_error() {
    let adapted = read(&[("docs/my page.md", b"# T")]);
    assert_eq!(adapted.pages.len(), 0);
    let problems = problems(&adapted);
    assert!(problems[0].starts_with("error docs/my page.md:1 \"my page\" is not a valid page"));
}

#[test]
fn file_that_is_not_utf8_is_an_error_and_other_pages_are_still_read() {
    let adapted = read(&[("docs/a.md", b"# A\n\ncaf\xe9\n"), ("docs/b.md", b"# B")]);
    assert_eq!(problems(&adapted), ["error docs/a.md:3 the file is not UTF-8"]);
    assert_eq!(adapted.pages.len(), 1);
}

#[test]
fn line_endings_and_byte_order_mark_do_not_change_the_page() {
    let unix = read(&[("docs/p.md", b"# T\n\n```c\na\nb\n```\n")]);
    let windows = read(&[("docs/p.md", b"\xef\xbb\xbf# T\r\n\r\n```c\r\na\r\nb\r\n```\r\n")]);
    assert_eq!(problems(&unix), Vec::<String>::new());
    assert_eq!(unix, windows);
}

#[test]
fn source_directory_must_exist_inside_the_docleaf() {
    let dir = docleaf(&[("leaf/docs/p.md", b"# T"), ("other/p.md", b"# T")]);
    let root = dir.path().join("leaf");
    for (path, problem) in [
        ("missing", "error missing:1 cannot read the source directory: not found"),
        ("../other", "error ../other:1 the path leaves the docleaf directory"),
        ("docs/p.md", "error docs/p.md:1 the source of type markdown must be a directory"),
    ] {
        let adapted = read_source(&root, path);
        assert_eq!(problems(&adapted), [problem]);
    }
    assert_eq!(read_source(&root, ".").pages[0].id.as_str(), "docs/p");
}

#[test]
fn source_directory_without_pages_is_an_error() {
    let adapted = read(&[("docs/readme.txt", b"")]);
    assert_eq!(problems(&adapted), ["error docs:1 the source has no .md files"]);
}

#[cfg(unix)]
#[test]
fn symlinks_out_of_the_docleaf_are_errors() {
    use std::os::unix::fs::symlink;

    let dir = docleaf(&[
        ("leaf/docs/p.md", b"# T\n\n![Secret](secret.png)"),
        ("secret.png", b"secret"),
        ("secret.md", b"# Secret"),
        ("folder/q.md", b"# Q"),
    ]);
    let docs = dir.path().join("leaf/docs");
    symlink(dir.path().join("secret.png"), docs.join("secret.png")).unwrap();
    symlink(dir.path().join("secret.md"), docs.join("secret.md")).unwrap();
    symlink(dir.path().join("folder"), docs.join("folder")).unwrap();
    let adapted = read_source(&dir.path().join("leaf"), "docs");
    assert_eq!(
        problems(&adapted),
        [
            "error docs/folder:1 a symbolic link to a directory is not supported",
            "error docs/p.md:3 \"secret.png\" leaves the docleaf directory",
            "error docs/secret.md:1 the path leaves the docleaf directory",
        ]
    );
    assert_eq!(adapted.assets, []);
    assert_eq!(adapted.pages.len(), 1);
}

#[test]
fn repeated_headings_get_numbered_anchors() {
    let content =
        content("## Set up\n\n## Set up\n\n### `Set` up!\n\n## Cài đặt\n\n## ???\n\n## -1 dBm\n");
    let anchors: Vec<_> = content.as_array().unwrap().iter().map(|h| &h["anchor"]).collect();
    assert_eq!(anchors, ["set-up", "set-up-1", "set-up-2", "cài-đặt", "section", "-1-dbm"]);
}

#[test]
fn text_styles() {
    assert_eq!(
        content("one\n*two* **three** `four`  \nfive &amp; \\*"),
        json!([paragraph(json!([
            text("one "),
            { "type": "emphasis", "children": [text("two")] },
            text(" "),
            { "type": "strong", "children": [text("three")] },
            text(" "),
            { "type": "code", "value": "four" },
            { "type": "break" },
            text("five & *"),
        ]))])
    );
}

#[test]
fn lists_keep_their_nesting() {
    let inner = json!({ "type": "list", "ordered": true, "items": [
        { "children": [paragraph(json!([text("two")]))] }
    ] });
    assert_eq!(
        content("- one\n  1. two\n- three\n"),
        json!([{ "type": "list", "ordered": false, "items": [
            { "children": [paragraph(json!([text("one")])), inner] },
            { "children": [paragraph(json!([text("three")]))] },
        ] }])
    );
}

#[test]
fn list_that_does_not_start_at_1_is_a_warning() {
    let body = body("\n3. three\n");
    assert_eq!(body.problems, ["warning docs/p.md:3 the list starts at 3 but is shown from 1"]);
}

#[test]
fn tables() {
    assert_eq!(
        content("\n| a | |\n| --- | --- |\n| `b` | c |\n"),
        json!([{ "type": "table", "rows": [
            [cell(true, json!([paragraph(json!([text("a")]))])), cell(true, json!([]))],
            [
                cell(false, json!([paragraph(json!([{ "type": "code", "value": "b" }]))])),
                cell(false, json!([paragraph(json!([text("c")]))])),
            ],
        ] }])
    );
}

#[test]
fn code_blocks() {
    assert_eq!(
        content("```c\nint a;\n\nint b;\n```\n\n    <plain>\n"),
        json!([
            { "type": "code", "language": "c", "value": "int a;\n\nint b;" },
            { "type": "code", "value": "<plain>" },
        ])
    );
}

#[test]
fn words_after_the_code_language_are_a_warning() {
    let body = body("\n```c  title=\"main.c\" x\nint a;\n```\n");
    assert_eq!(body.content, json!([{ "type": "code", "language": "c", "value": "int a;" }]));
    assert_eq!(
        body.problems,
        ["warning docs/p.md:3 \"title=\\\"main.c\\\" x\" after the code language is not shown"]
    );
}

#[test]
fn thematic_break_is_html() {
    assert_eq!(content("\n---\n"), json!([support::html("<hr>")]));
}

#[test]
fn every_kind_of_note() {
    for (name, kind) in [
        ("NOTE", "note"),
        ("TIP", "tip"),
        ("IMPORTANT", "important"),
        ("WARNING", "warning"),
        ("CAUTION", "danger"),
    ] {
        assert_eq!(
            content(&format!("> [!{name}]\n> Text\n")),
            json!([{ "type": "note", "kind": kind, "children": [paragraph(json!([text("Text")]))] }])
        );
    }
}

#[test]
fn blocks_without_a_place_in_the_page_format_are_errors() {
    for (markdown, problem) in [
        ("> quote", "error docs/p.md:2 block quotes are not supported"),
        ("> [!BUG]\n> x", "error docs/p.md:2 block quotes are not supported"),
        ("> [!NOTE] Title\n> x", "error docs/p.md:2 a note cannot have its own title"),
    ] {
        assert_eq!(body(markdown).problems, [problem], "{markdown}");
    }
    let adapted = read(&[("docs/p.md", b"---\ntitle: x\n---\n# T")]);
    assert_eq!(problems(&adapted), ["error docs/p.md:1 front matter is not supported"]);
}

fn tab(title: &str, value: &str) -> Value {
    json!({ "title": title, "children": [paragraph(json!([text(value)]))] })
}

#[test]
fn tabs_are_closed_together_or_one_by_one_inside_a_longer_fence() {
    let expected = json!([
        { "type": "tabs", "tabs": [tab("Version 2", "two"), tab("Version 3", "three"), tab("C", "c")] },
        paragraph(json!([text("after")])),
    ]);
    let together =
        ":::tabs\n:::tab Version 2\ntwo\n\n:::tab Version 3\nthree\n:::tab C\nc\n:::\nafter";
    let one_by_one = "::::tabs\n:::tab Version 2\ntwo\n:::\n\n:::tab Version 3\nthree\n:::\n:::tab C\nc\n:::\n::::\nafter";
    assert_eq!(content(together), expected);
    assert_eq!(content(one_by_one), expected);
}

#[test]
fn wrong_tabs_are_errors() {
    for (markdown, problem) in [
        (":::tabs\n:::", "2 :::tabs has no :::tab"),
        (":::tabs\ntext\n:::tab A\na\n:::", "3 only :::tab can be directly inside :::tabs"),
        (":::tabs\n:::tab\na\n:::", "3 :::tab has no title"),
        (":::tabs\n:::tab A\na\n", "2 :::tabs is not closed"),
        (":::tab A\na\n:::", "2 :::tab must be inside :::tabs"),
        (":::video\na\n:::", "2 unknown block :::video"),
        ("a\n\n:::", "4 ::: does not close anything"),
    ] {
        assert_eq!(body(markdown).problems, [format!("error docs/p.md:{problem}")], "{markdown}");
    }
}

#[test]
fn closing_each_tab_with_a_short_fence_suggests_a_longer_one() {
    let body = body(":::tabs\n:::tab A\na\n:::\n:::tab B\nb\n:::\n");
    assert_eq!(body.problems, ["error docs/p.md:6 :::tab must be inside :::tabs"]);
    assert!(body.suggestions[0].as_ref().unwrap().contains("::::tabs"));
}

#[test]
fn image_is_copied_once_into_assets() {
    let adapted = read(&[
        ("docs/sub/p.md", b"# T\n\n![A *b*](../img/my%20a.png)\n\ntext ![](../../top.svg)\n"),
        ("docs/q.md", b"# Q\n\n![](img/my%20a.png)"),
        ("docs/img/my a.png", b"png"),
        ("docs/img/unused.png", b"unused"),
        ("top.svg", b"svg"),
    ]);
    assert_eq!(problems(&adapted), Vec::<String>::new());
    let assets: Vec<_> =
        adapted.assets.iter().map(|a| (a.path.as_str(), a.contents.as_slice())).collect();
    assert_eq!(assets, [("docs/img/my a.png", b"png".as_slice()), ("top.svg", b"svg")]);
    let page = adapted.pages.iter().find(|page| page.id.as_str() == "sub/p").unwrap();
    assert_eq!(
        serde_json::to_value(&page.content[1..]).unwrap(),
        json!([
            { "type": "image", "src": "docs/img/my a.png", "alt": "A b" },
            paragraph(json!([text("text "), { "type": "image", "src": "top.svg", "alt": "" }])),
        ])
    );
}

#[test]
fn wrong_images_are_errors() {
    for (markdown, problem) in [
        ("![](../../x.png)", "\"../../x.png\" leaves the docleaf directory"),
        ("![](%2e%2e/../x.png)", "\"%2e%2e/../x.png\" leaves the docleaf directory"),
        ("![](/etc/x.png)", "\"/etc/x.png\" must be a relative path"),
        ("![](x.png)", "image \"x.png\" does not exist"),
        ("![](x.svg#icon)", "image \"x.svg#icon\" has a # or ? after the path"),
        ("![](x.png?raw=true)", "image \"x.png?raw=true\" has a # or ? after the path"),
        ("![](p.md)", "\"p.md\" is not a supported image type"),
        (
            "![](https://example.com/x.png)",
            "image \"https://example.com/x.png\" is not in the docleaf",
        ),
        (
            "![](data:image/png;base64,AA)",
            "image \"data:image/png;base64,AA\" is not in the docleaf",
        ),
    ] {
        let body = body(markdown);
        assert_eq!(body.problems, [format!("error docs/p.md:2 {problem}")], "{markdown}");
        assert!(!body.content.to_string().contains("\"image\""), "{markdown}");
    }
}

#[test]
fn line_endings_do_not_change_svg_files_but_stay_in_other_images() {
    let adapted = read(&[
        ("docs/p.md", b"# T\n\n![](a.SVG) ![](b.png) ![](c.svg) ![](d.svg)"),
        ("docs/a.SVG", b"<svg>\r\n</svg>\r\n"),
        ("docs/b.png", b"\x89PNG\r\n"),
        ("docs/c.svg", b"<svg>\xe9\r\n</svg>"),
        ("docs/d.svg", b"\xff\xfe<\0\r\n"),
    ]);
    assert_eq!(adapted.assets[0].contents, b"<svg>\n</svg>\n");
    assert_eq!(adapted.assets[1].contents, b"\x89PNG\r\n");
    assert_eq!(adapted.assets[2].contents, b"<svg>\xe9\n</svg>");
    assert_eq!(adapted.assets[3].contents, b"\xff\xfe<\0\r\n");
}

#[test]
fn image_names_can_have_an_escaped_hash() {
    let adapted = read(&[("docs/p.md", b"# T\n\n![](a%23b.png)"), ("docs/a#b.png", b"png")]);
    assert_eq!(problems(&adapted), Vec::<String>::new());
    assert_eq!(adapted.assets[0].path, "docs/a#b.png");
}

#[test]
fn content_nested_too_deeply_is_an_error() {
    for markdown in [
        "- ".repeat(20_000) + "a",
        "*a **b ".repeat(20_000) + &"c** d*".repeat(20_000),
        ">".repeat(20_000) + "a",
    ] {
        let adapted = read(&[("docs/p.md", format!("# T\n\n{markdown}").as_bytes())]);
        assert_eq!(problems(&adapted), ["error docs/p.md:3 the content is nested too deeply"]);
    }
}

#[test]
fn page_at_the_nesting_limit_can_be_read_back() {
    let content = content(&("- ".repeat(24) + "a"));
    let text = serde_json::to_string(&json!({
        "schema": 1, "id": "p", "title": "T", "content": content
    }));
    serde_json::from_str::<docbinder_model::Page>(&text.unwrap()).unwrap();
}

#[test]
fn many_tabs_are_not_nesting() {
    let markdown = ":::tabs\n".to_owned() + &":::tab A\nx\n".repeat(80) + ":::";
    assert_eq!(content(&markdown)[0]["tabs"].as_array().unwrap().len(), 80);
}

#[test]
fn many_stray_tabs_are_an_error_and_keep_their_content() {
    let markdown = ":::tab A\nx\n\n".repeat(20_000) + ":::";
    let body = body(&markdown);
    assert_eq!(body.problems, ["error docs/p.md:2 :::tab must be inside :::tabs"]);
    assert_eq!(body.content.as_array().unwrap().len(), 20_000);
}

#[test]
fn tabs_with_shorter_fences_than_the_tab_before_are_kept() {
    let markdown = "::::::tabs\n::::tab A\na\n\n:::tab B\nb\n:::\n:::tab C\nc\n:::\n::::\n::::tab D\nd\n::::\n::::::";
    assert_eq!(
        content(markdown),
        json!([{ "type": "tabs", "tabs": [tab("A", "a"), tab("B", "b"), tab("C", "c"), tab("D", "d")] }])
    );
}

#[test]
fn end_of_a_tab_does_not_close_longer_tabs() {
    let body = body("::::tabs\n:::tab A\na\n:::");
    assert_eq!(body.problems, ["error docs/p.md:2 :::tabs is not closed"]);
}

#[test]
fn page_with_an_uppercase_extension_is_an_error() {
    let adapted = read(&[("docs/a.md", b"# A"), ("docs/b.MD", b"# B")]);
    assert_eq!(problems(&adapted), ["error docs/b.MD:1 the file extension must be lowercase .md"]);
}

#[test]
fn a_page_that_cannot_be_read_makes_the_result_incomplete() {
    for (files, complete) in [
        (&[("docs/p.md", &b"# P"[..])][..], true),
        (&[("docs/p.md", b"no title, [x](leaf:y)")], true),
        (&[("docs/p.md", b"# P"), ("docs/q.md", b"\xff")], false),
        (&[("docs/p.md", b"# P"), ("docs/q.MD", b"# Q")], false),
        (&[("docs/p.md", b"# P"), ("docs/q r.md", b"# Q")], false),
        (&[("docs/p.md", b"# P\n\n:::tabs\n## Lost\n:::")], false),
        (&[("docs/p.md", b"# P\n\n<script>\n\n## Lost")], false),
        (&[("docs/p.md", b"# P\n\n<script>\n</script>\n\n## Kept")], true),
        (&[("docs/p.txt", b"")], false),
        (&[("other.md", b"")], false),
    ] {
        assert_eq!(read(files).complete, complete, "{files:?}");
    }
    let too_deep = format!("# P\n\n{}x", "> ".repeat(60));
    assert!(!read(&[("docs/p.md", too_deep.as_bytes())]).complete);
}
