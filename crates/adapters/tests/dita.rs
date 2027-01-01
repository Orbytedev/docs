mod support;

use std::path::Path;

use docbinder_adapters::{Adapted, adapt};
use docbinder_model::{Id, Source, SourceKind};
use serde_json::{Value, json};
use support::{docleaf, html, paragraph, problems, text, with_sources};

const NO_PROBLEMS: Vec<String> = Vec::new();

fn map(content: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE map PUBLIC \"-//OASIS//DTD DITA Map//EN\" \"map.dtd\">\n<map>\n{content}\n</map>\n"
    )
}

fn topic(kind: &str, id: &str, content: &str) -> String {
    let name = format!("{}{}", kind[..1].to_uppercase(), &kind[1..]);
    format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE {kind} PUBLIC \"-//OASIS//DTD DITA {name}//EN\" \"{kind}.dtd\">\n<{kind} id=\"{id}\"><title>Title of {id}</title>\n{content}\n</{kind}>\n"
    )
}

fn concept(id: &str, body: &str) -> String {
    topic("concept", id, &format!("<conbody>\n{body}\n</conbody>"))
}

fn read_source(root: &Path, path: &str, chip: Option<&str>) -> Adapted {
    let with_chip = |chip: Option<&str>| {
        let chip = chip.map(|chip| Id::new(chip).unwrap());
        Source { kind: SourceKind::Dita, path: path.into(), chip }
    };
    let sources = [with_chip(chip), with_chip(chip.and(Some("other")))];
    adapt(root, &with_sources("guide", &sources), &sources[0])
}

fn read(files: &[(&str, &str)]) -> Adapted {
    let files: Vec<_> = files.iter().map(|(path, text)| (*path, text.as_bytes())).collect();
    read_source(docleaf(&files).path(), "guide.ditamap", None)
}

fn read_topic(kind: &str, content: &str) -> Adapted {
    read(&[
        ("guide.ditamap", &map("<topicref href=\"a.dita\"/>")),
        ("a.dita", &topic(kind, "a", content)),
        ("img/a.png", "png"),
    ])
}

fn blocks(adapted: &Adapted, page: &str) -> Vec<Value> {
    let page = adapted.pages.iter().find(|found| found.id.as_str() == page).unwrap();
    page.content.iter().skip(1).map(|block| serde_json::to_value(block).unwrap()).collect()
}

#[track_caller]
fn body(kind: &str, content: &str) -> Vec<Value> {
    let adapted = read_topic(kind, content);
    assert_eq!(problems(&adapted), NO_PROBLEMS);
    assert!(adapted.complete);
    blocks(&adapted, "a")
}

fn body_problems(content: &str) -> Vec<String> {
    let adapted = read_topic("concept", &format!("<conbody>\n{content}\n</conbody>"));
    assert!(!adapted.complete);
    problems(&adapted)
}

fn line(value: &str) -> Value {
    paragraph(json!([text(value)]))
}

fn strong(value: &str) -> Value {
    json!({ "type": "strong", "children": [text(value)] })
}

fn code(value: &str) -> Value {
    json!({ "type": "code", "value": value })
}

fn list(ordered: bool, items: &[Value]) -> Value {
    let items: Vec<_> = items.iter().map(|children| json!({ "children": children })).collect();
    json!({ "type": "list", "ordered": ordered, "items": items })
}

fn heading(level: u8, anchor: &str, title: &str) -> Value {
    json!({ "type": "heading", "level": level, "anchor": anchor, "children": [text(title)] })
}

fn cell(header: bool, colspan: u32, rowspan: u32, value: &str) -> Value {
    let children = if value.is_empty() { json!([]) } else { json!([line(value)]) };
    json!({ "header": header, "colspan": colspan, "rowspan": rowspan, "children": children })
}

fn links(blocks: &[Value]) -> Vec<(String, Value, u64)> {
    fn collect(value: &Value, found: &mut Vec<(String, Value, u64)>) {
        if value["type"] == "link" {
            let target =
                serde_json::from_value::<docbinder_model::Ref>(value["ref"].clone()).unwrap();
            let line = value["source"]["line"].as_u64().unwrap();
            found.push((target.to_string(), value["children"].clone(), line));
        }
        match value {
            Value::Array(values) => values.iter().for_each(|value| collect(value, found)),
            Value::Object(fields) => fields.values().for_each(|value| collect(value, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    blocks.iter().for_each(|block| collect(block, &mut found));
    found
}

#[test]
fn nested_maps_become_one_menu() {
    let adapted = read(&[
        (
            "guide.ditamap",
            &map("<topicref href=\"a.dita\"><topicref href=\"sub/b.dita\"/></topicref>
<mapref href=\"sub/more.ditamap\"/>
<topicgroup><topicref href=\"d.dita\" toc=\"no\"/></topicgroup>
<topicref href=\"e.dita\" processing-role=\"resource-only\"/>"),
        ),
        (
            "sub/more.ditamap",
            &map("<topicref href=\"c.dita\" navtitle=\"Short\" locktitle=\"yes\"/>"),
        ),
        ("a.dita", &topic("concept", "a", "<shortdesc>About <b>a</b>.</shortdesc>")),
        ("sub/b.dita", &concept("b", "")),
        ("sub/c.dita", &concept("c", "")),
        ("d.dita", &concept("d", "")),
        ("e.dita", &concept("e", "")),
    ]);
    assert_eq!(problems(&adapted), NO_PROBLEMS);
    assert_eq!(
        serde_json::to_value(&adapted.nav.items).unwrap(),
        json!([
            { "page": "a", "title": "Title of a", "children": [
                { "page": "sub/b", "title": "Title of b" }
            ] },
            { "page": "sub/c", "title": "Short" },
        ])
    );
    let ids: Vec<_> = adapted.pages.iter().map(|page| page.id.as_str()).collect();
    assert_eq!(ids, ["a", "sub/b", "sub/c", "d"]);
    assert_eq!(adapted.pages[0].title, "Title of a");
    assert_eq!(adapted.pages[0].description.as_deref(), Some("About a."));
    assert_eq!(
        serde_json::to_value(&adapted.pages[0].content).unwrap(),
        json!([
            heading(1, "a", "Title of a"),
            paragraph(json!([text("About "), strong("a"), text(".")])),
        ])
    );
    let files: Vec<_> = adapted.files.iter().map(String::as_str).collect();
    assert_eq!(
        files,
        [
            "a.dita",
            "d.dita",
            "e.dita",
            "guide.ditamap",
            "sub/b.dita",
            "sub/c.dita",
            "sub/more.ditamap"
        ]
    );
    assert!(adapted.tools["dita-ot"].starts_with(|c: char| c.is_ascii_digit()));
}

#[test]
fn menu_entries_that_cannot_be_shown_are_reported() {
    let adapted = read(&[
        (
            "guide.ditamap",
            &map("<topichead navtitle=\"Group\"><topicref href=\"a.dita\"/></topichead>
<topicref href=\"a.dita\"/>
<topicref href=\"https://example.com\" scope=\"external\" format=\"html\" navtitle=\"Site\"/>
<topicref href=\"gone.dita\"/>
<topicref href=\"https://example.com\" scope=\"external\" format=\"html\" toc=\"no\"/>"),
        ),
        ("a.dita", &concept("a", "")),
    ]);
    assert_eq!(
        problems(&adapted),
        [
            "warning guide.ditamap:4 the menu cannot show \"Group\", because it has no topic; its topics move up one level",
            "warning guide.ditamap:5 a.dita is already in the menu, it is shown only once",
            "error guide.ditamap:6 \"https://example.com\" is not a DITA topic, so it cannot be in the menu",
            "error guide.ditamap:7 topic gone.dita does not exist",
        ]
    );
    assert_eq!(
        serde_json::to_value(&adapted.nav.items).unwrap(),
        json!([{ "page": "a", "title": "Title of a" }])
    );
}

#[test]
fn topics_can_be_outside_the_directory_of_the_map() {
    let dir = docleaf(&[
        (
            "maps/guide.ditamap",
            map("<topicref href=\"../topics/a.dita\"/>\n<topicref href=\"b.dita\"/>").as_bytes(),
        ),
        (
            "topics/a.dita",
            concept("a", "<p><xref href=\"../maps/b.dita\">b</xref><image href=\"i.png\"/></p>")
                .as_bytes(),
        ),
        ("topics/i.png", b"png"),
        ("maps/b.dita", concept("b", "").as_bytes()),
    ]);
    let adapted = read_source(dir.path(), "maps/guide.ditamap", Some("ex100"));
    assert_eq!(problems(&adapted), NO_PROBLEMS);
    let ids: Vec<_> = adapted.pages.iter().map(|page| page.id.as_str()).collect();
    assert_eq!(ids, ["ex100/topics/a", "ex100/b"]);
    assert_eq!(links(&blocks(&adapted, "ex100/topics/a"))[0].0, "leaf://guide/ex100/b");
    assert_eq!(adapted.assets.len(), 1);
    assert_eq!(adapted.assets[0].path, "topics/i.png");
}

#[test]
fn text_and_lists() {
    let blocks = body(
        "concept",
        "<conbody>
<p>See   <i>i</i> <codeph>c<ph>d</ph></codeph> <filepath>/etc</filepath> x<sub>2</sub> <q>q</q>
<menucascade><uicontrol>File</uicontrol><uicontrol>Open</uicontrol></menucascade> <tm tmtype=\"reg\">Arm</tm> <xmlelement>p</xmlelement><indexterm>hidden</indexterm></p>
<p>before<ul><li>one</li><li><p>two</p><ol><li>three</li></ol></li></ul>after</p>
<sl><sli>s</sli></sl>
<dl><dlentry><dt>Term</dt><dd>Text</dd></dlentry></dl>
<note type=\"caution\">care</note>
<note>plain</note>
<codeblock outputclass=\"language-c\">int a;
  <b>b</b> &lt; c;
</codeblock>
<screen>$ ls</screen>
<lines>one
two</lines>
<draft-comment>hidden</draft-comment>
<fig id=\"f\"><title>Figure</title><image href=\"img/a.png\"><alt>Alt text</alt></image></fig>
<p>x <image href=\"img/a.png\" alt=\"inline\"/></p>
</conbody>",
    );
    let image = |alt: &str| json!({ "type": "image", "src": "img/a.png", "alt": alt });
    assert_eq!(
        blocks,
        [
            paragraph(json!([
                text("See "),
                { "type": "emphasis", "children": [text("i")] },
                text(" "),
                code("cd"),
                text(" "),
                code("/etc"),
                text(" x"),
                html("<sub>"),
                text("2"),
                html("</sub>"),
                text(" “q” "),
                strong("File"),
                text(" > "),
                strong("Open"),
                text(" Arm® "),
                code("<p>"),
            ])),
            line("before"),
            list(
                false,
                &[
                    json!([line("one")]),
                    json!([line("two"), list(true, &[json!([line("three")])])])
                ]
            ),
            line("after"),
            list(false, &[json!([line("s")])]),
            list(false, &[json!([paragraph(json!([strong("Term")])), line("Text")])]),
            json!({ "type": "note", "kind": "warning", "children": [line("care")] }),
            json!({ "type": "note", "kind": "note", "children": [line("plain")] }),
            json!({ "type": "code", "language": "c", "value": "int a;\n  b < c;" }),
            code("$ ls"),
            paragraph(json!([text("one"), { "type": "break" }, text("two")])),
            paragraph(json!([strong("Figure")])),
            image("Alt text"),
            paragraph(json!([text("x "), image("inline")])),
        ]
    );
}

#[test]
fn tables_keep_merged_cells() {
    let blocks = body(
        "reference",
        "<refbody><table><title>Sizes</title><tgroup cols=\"3\">
<colspec colname=\"a\"/><colspec colname=\"b\"/><colspec colname=\"c\"/>
<thead><row><entry namest=\"a\" nameend=\"b\">AB</entry><entry>C</entry></row></thead>
<tbody><row><entry morerows=\"1\">1</entry><entry>2</entry><entry>3</entry></row>
<row><entry>4</entry><entry>5</entry></row></tbody></tgroup></table>
<simpletable keycol=\"1\"><sthead><stentry>H</stentry><stentry>I</stentry></sthead><strow><stentry>v</stentry><stentry>w</stentry></strow></simpletable>
<properties><property><propvalue>on</propvalue><propdesc>On</propdesc></property><property><propvalue>off</propvalue></property></properties>
</refbody>",
    );
    assert_eq!(
        blocks,
        [
            paragraph(json!([strong("Sizes")])),
            json!({ "type": "table", "rows": [
                [cell(true, 2, 1, "AB"), cell(true, 1, 1, "C")],
                [cell(false, 1, 2, "1"), cell(false, 1, 1, "2"), cell(false, 1, 1, "3")],
                [cell(false, 1, 1, "4"), cell(false, 1, 1, "5")],
            ] }),
            json!({ "type": "table", "rows": [
                [cell(true, 1, 1, "H"), cell(true, 1, 1, "I")],
                [cell(true, 1, 1, "v"), cell(false, 1, 1, "w")],
            ] }),
            json!({ "type": "table", "rows": [
                [cell(false, 1, 1, "on"), cell(false, 1, 1, "On")],
                [cell(false, 1, 1, "off"), cell(false, 1, 1, "")],
            ] }),
        ]
    );
}

#[test]
fn table_row_with_missing_cells_is_a_warning() {
    let adapted = read_topic(
        "concept",
        "<conbody><table><tgroup cols=\"3\"><colspec colname=\"a\"/><colspec colname=\"b\"/><colspec colname=\"c\"/><tbody>
<row><entry morerows=\"1\">1</entry><entry>2</entry><entry>3</entry></row>
<row><entry colname=\"c\">4</entry></row></tbody></tgroup></table></conbody>",
    );
    assert_eq!(
        problems(&adapted),
        [
            "warning a.dita:6 the row has fewer cells than the table has columns, so a cell can be in the wrong column"
        ]
    );
    let rows = &blocks(&adapted, "a")[0]["rows"];
    assert_eq!(rows[1], json!([cell(false, 1, 1, "4"), cell(false, 1, 1, "")]));
}

#[test]
fn tables_of_dita_2_keep_their_titles() {
    let content = "<refbody><section><simpletable><title>One</title><strow><stentry>1</stentry></strow></simpletable></section>
<properties><title>Two</title><property><proptype>t</proptype></property></properties></refbody>";
    let adapted = read(&[
        ("guide.ditamap", &map("<topicref href=\"a.dita\"/>")),
        ("a.dita", &topic("reference", "a", content).replace("DTD DITA ", "DTD DITA 2.0 ")),
    ]);
    assert_eq!(problems(&adapted), NO_PROBLEMS);
    let table = |value| json!({ "type": "table", "rows": [[cell(false, 1, 1, value)]] });
    let title = |value| paragraph(json!([strong(value)]));
    assert_eq!(blocks(&adapted, "a"), [title("One"), table("1"), title("Two"), table("t")]);
}

#[test]
fn images_inside_text_stay_in_the_text() {
    let image = "<image href=\"img/a.png\" placement=\"break\"/>";
    let content = format!(
        "<conbody><p>a <ph>{image}</ph></p><p><xref href=\"https://example.com\" scope=\"external\" format=\"html\">{image}</xref></p><p><xref href=\"#a\">{image}</xref></p></conbody>"
    );
    let found = body("concept", &content);
    let image = json!({ "type": "image", "src": "img/a.png", "alt": "" });
    assert_eq!(found[0], paragraph(json!([text("a "), image])));
    assert_eq!(found[1]["children"][0]["children"], json!([image]));
    assert_eq!(found[2]["children"][0]["children"], json!([image]));
}

#[test]
fn task_steps_become_ordered_lists() {
    let blocks = body(
        "task",
        "<taskbody><prereq>Need it.</prereq><context>Why.</context>
<steps><step><cmd>Do <b>it</b></cmd><info>More<p>info</p></info><substeps><substep><cmd>Sub</cmd></substep></substeps><stepresult>Done.</stepresult></step>
<step importance=\"optional\"><cmd>Choose</cmd><choices><choice>a</choice></choices></step>
<step><cmd>Pick</cmd><choicetable><chrow><choption>x</choption><chdesc>X</chdesc></chrow></choicetable></step></steps>
<result>Works.</result><example><title>Example</title><p>e</p></example></taskbody>",
    );
    assert_eq!(
        blocks,
        [
            line("Need it."),
            line("Why."),
            list(
                true,
                &[
                    json!([
                        paragraph(json!([text("Do "), strong("it")])),
                        line("More"),
                        line("info"),
                        list(true, &[json!([line("Sub")])]),
                        line("Done."),
                    ]),
                    json!([
                        paragraph(json!([strong("Optional:"), text(" Choose")])),
                        list(false, &[json!([line("a")])]),
                    ]),
                    json!([
                        line("Pick"),
                        { "type": "table", "rows": [
                            [cell(true, 1, 1, "x"), cell(false, 1, 1, "X")],
                        ] },
                    ]),
                ]
            ),
            line("Works."),
            heading(2, "example", "Example"),
            line("e"),
        ]
    );
}

#[test]
fn unordered_steps_and_sections_between_steps() {
    let adapted = read_topic(
        "task",
        "<taskbody><steps-unordered><step><cmd>Any</cmd></step></steps-unordered></taskbody>
<task id=\"t2\"><title>Two</title><taskbody><steps><step><cmd>One</cmd></step><stepsection>Then</stepsection><step><cmd>Two</cmd></step></steps></taskbody></task>",
    );
    assert_eq!(
        problems(&adapted),
        ["warning a.dita:5 the step numbers start again at 1 after this <stepsection>"]
    );
    assert_eq!(
        blocks(&adapted, "a"),
        [
            list(false, &[json!([line("Any")])]),
            heading(2, "t2", "Two"),
            list(true, &[json!([line("One")])]),
            line("Then"),
            list(true, &[json!([line("Two")])]),
        ]
    );
}

#[test]
fn reused_content_keeps_the_place_where_it_was_written() {
    let adapted = read(&[
        (
            "guide.ditamap",
            &map("<topicref href=\"a.dita\"/>
<keydef keys=\"shared\" href=\"sub/shared.dita\" processing-role=\"resource-only\"/>
<keydef keys=\"product\"><topicmeta><keywords><keyword>Gateway</keyword></keywords></topicmeta></keydef>"),
        ),
        (
            "a.dita",
            &concept(
                "a",
                "<p conref=\"sub/shared.dita#shared/p\"/>\n<p conkeyref=\"shared/q\"/>\n<codeblock><coderef href=\"sub/a.c\"/></codeblock>",
            ),
        ),
        (
            "sub/shared.dita",
            &concept(
                "shared",
                "<p id=\"p\"><keyword keyref=\"product\"/> <xref href=\"leaf://boot\" scope=\"external\" format=\"html\">boot</xref> <image href=\"i.png\"/></p>\n<p id=\"q\"><fn>note</fn></p>",
            ),
        ),
        ("sub/i.png", "png"),
        ("sub/a.c", "int a;\n"),
    ]);
    assert_eq!(problems(&adapted), ["error sub/shared.dita:6 <fn> is not supported"]);
    let blocks = blocks(&adapted, "a");
    let source = json!({ "file": "sub/shared.dita", "line": 5 });
    let target = json!({ "kind": "leaf", "leaf": "boot" });
    assert_eq!(
        blocks[0],
        paragraph(json!([
            text("Gateway "),
            { "type": "link", "ref": target, "children": [text("boot")], "source": source },
            text(" "),
            { "type": "image", "src": "sub/i.png", "alt": "" },
        ]))
    );
    assert_eq!(blocks.last(), Some(&code("int a;")));
    assert!(adapted.files.contains("sub/a.c") && adapted.files.contains("sub/i.png"));
}

#[test]
fn links_open_pages_headings_and_addresses() {
    let adapted = read(&[
        (
            "guide.ditamap",
            &map("<topicref href=\"a.dita\"/>
<topicref href=\"b.dita\" keys=\"b\"/>
<keydef keys=\"named\" href=\"leaf://boot/02\" scope=\"external\" format=\"html\"><topicmeta><linktext>File format</linktext></topicmeta></keydef>
<keydef keys=\"plain\" href=\"leaf://boot/03\" scope=\"external\" format=\"html\"/>"),
        ),
        (
            "a.dita",
            &concept(
                "a",
                "<p><xref href=\"b.dita\"/></p>
<p><xref href=\"b.dita#b/s\"/></p>
<p><xref href=\"b.dita#b/s\">written</xref></p>
<p><xref href=\"b.dita#b/t\"/></p>
<p><xref href=\"b.dita#b/item\">item</xref></p>
<p><xref href=\"b.dita#c/s\"/></p>
<p id=\"here\"><xref href=\"#./here\">here</xref></p>
<p><xref keyref=\"b\"/></p>
<p><keyword keyref=\"b\"/></p>
<p><xref keyref=\"named\"/></p>
<p><xref keyref=\"plain\"/></p>
<p><xref
  href=\"sym://api/f?chip=ex100\"
  scope=\"external\" format=\"html\"/></p>
<p><xref href=\"space://sensor@1.0/api\" scope=\"external\" format=\"html\">z</xref></p>
<p><xref href=\"https://example.com/a\" scope=\"external\" format=\"html\"/></p>",
            ),
        ),
        (
            "b.dita",
            &topic(
                "concept",
                "b",
                "<shortdesc>About b.</shortdesc><conbody><section id=\"s\"><title>Sec</title><ul><li id=\"item\">x</li></ul>
<table id=\"t\"><title>Sizes</title><tgroup cols=\"1\"><tbody><row><entry>1</entry></row></tbody></tgroup></table></section></conbody>
<concept id=\"c\"><title>Inner</title><conbody><section id=\"s\"><title>Sec</title></section></conbody></concept>",
            ),
        ),
    ]);
    assert_eq!(problems(&adapted), NO_PROBLEMS);
    let expected = [
        ("leaf://guide/b", json!([]), 5),
        ("leaf://guide/b#s", json!([]), 6),
        ("leaf://guide/b#s", json!([text("written")]), 7),
        ("leaf://guide/b#s", json!([text("Sizes")]), 8),
        ("leaf://guide/b#s", json!([text("item")]), 9),
        ("leaf://guide/b#s-1", json!([]), 10),
        ("leaf://guide/a#a", json!([text("here")]), 11),
        ("leaf://guide/b", json!([]), 12),
        ("leaf://guide/b", json!([]), 13),
        ("leaf://boot/02", json!([text("File format")]), 14),
        ("leaf://boot/03", json!([]), 15),
        ("sym://api/f?chip=ex100", json!([]), 16),
        ("space://sensor@1.0/api", json!([text("z")]), 19),
        ("https://example.com/a", json!([text("https://example.com/a")]), 20),
    ];
    let expected = expected.map(|(target, children, line)| (target.to_owned(), children, line));
    assert_eq!(links(&blocks(&adapted, "a")), expected);
}

#[test]
fn broken_links_are_errors() {
    let adapted = read(&[
        (
            "guide.ditamap",
            &map("<topicref href=\"a.dita\"/>
<keydef keys=\"empty\"><topicmeta><keywords><keyword>E</keyword></keywords></topicmeta></keydef>"),
        ),
        (
            "a.dita",
            &concept(
                "a",
                "<p><xref keyref=\"missing\"/></p>
<p><keyword keyref=\"typo\"/> <ph keyref=\"wrong\">text</ph></p>
<p><xref keyref=\"empty\"/></p>
<p><xref>bare</xref></p>
<p><xref href=\"b.dita\">b</xref></p>
<p><xref href=\"gone.dita\">g</xref></p>
<p><xref href=\"#a/nothing\">n</xref></p>
<p><xref href=\"leaf:boot\" scope=\"external\" format=\"html\">l</xref></p>
<p><xref href=\"file.pdf\" format=\"pdf\">f</xref></p>
<p><image href=\"gone.png\"/></p>
<p conref=\"b.dita#b/nothing\"/>
<p conkeyref=\"nokey/p\"/>",
            ),
        ),
        ("b.dita", &concept("b", "")),
        ("file.pdf", ""),
    ]);
    assert_eq!(
        problems(&adapted),
        [
            "error a.dita:5 key \"missing\" is not defined",
            "error a.dita:6 key \"typo\" is not defined",
            "error a.dita:6 key \"wrong\" is not defined",
            "error a.dita:7 key \"empty\" has no href",
            "error a.dita:8 the link has no address",
            "error a.dita:9 topic b.dita is not in the map",
            "error a.dita:10 topic gone.dita does not exist",
            "error a.dita:11 \"#a/nothing\" does not exist",
            "error a.dita:12 \"leaf:boot\": write leaf:// with two slashes",
            "error a.dita:13 \"file.pdf\" is not a DITA topic",
            "error a.dita:14 image \"gone.png\" does not exist",
            "error a.dita:15 Unable to find the @conref target 'b.dita#b/nothing'. Check 'b.dita#b/nothing' to see if the target resource exists.",
            "error a.dita:16 The @conkeyref attribute value 'nokey/p' cannot be resolved because it does not contain a key or the key is not defined. Using the @conref attribute as fallback if it exists.",
        ]
    );
    assert_eq!(
        adapted.diagnostics[0].suggestion.as_deref(),
        Some(
            "define it in the map, such as <keydef keys=\"missing\" href=\"leaf://...\" scope=\"external\" format=\"html\"/>"
        )
    );
}

#[test]
fn related_links_are_shown_but_not_links_made_from_the_menu() {
    let adapted = read(&[
        (
            "guide.ditamap",
            &map("<topicref href=\"a.dita\" collection-type=\"family\"><topicref href=\"b.dita\"/></topicref>
<reltable><relrow><relcell><topicref href=\"a.dita\"/></relcell><relcell><topicref href=\"c.dita\"/></relcell></relrow></reltable>
<topicref href=\"c.dita\"/>"),
        ),
        (
            "a.dita",
            &topic(
                "concept",
                "a",
                "<related-links><link href=\"https://example.com\" scope=\"external\" format=\"html\"><linktext>Site</linktext></link></related-links>",
            ),
        ),
        ("b.dita", &concept("b", "")),
        ("c.dita", &concept("c", "")),
    ]);
    assert_eq!(problems(&adapted), NO_PROBLEMS);
    let blocks = blocks(&adapted, "a");
    assert_eq!(blocks[0], paragraph(json!([strong("Related information")])));
    let found: Vec<_> = links(&blocks).into_iter().map(|(to, text, _)| (to, text)).collect();
    assert_eq!(
        found,
        [
            ("https://example.com".to_owned(), json!([text("Site")])),
            ("leaf://guide/c".to_owned(), json!([])),
        ]
    );
}

#[test]
fn unknown_elements_and_wrong_xml_are_errors() {
    assert_eq!(
        body_problems(
            "<p>a</p>\n<p><fn>x</fn></p>\n<lq>quote</lq>\n<codeblock>a <fn>b</fn></codeblock>\n<p>a <required-cleanup>b</required-cleanup></p>"
        ),
        [
            "error a.dita:6 <fn> is not supported",
            "error a.dita:7 <lq> is not supported",
            "error a.dita:8 <fn> is not supported",
            "error a.dita:9 <required-cleanup> is not supported",
        ]
    );
    let problems = body_problems("<p>a</p>\n<strange/>");
    assert!(
        problems.contains(&"error a.dita:6 Element type \"strange\" must be declared.".to_owned()),
        "{problems:?}"
    );
    assert!(problems.iter().all(|problem| !problem.contains("must match")), "{problems:?}");
    let problems = body_problems("<p>a</b>");
    assert_eq!(
        problems,
        [
            "error a.dita:5 The element type \"p\" must be terminated by the matching end-tag \"</p>\"."
        ]
    );
}

#[test]
fn topic_without_a_document_type_is_an_error() {
    let adapted = read(&[
        ("guide.ditamap", &map("<topicref href=\"a.dita\"/>")),
        ("a.dita", "<concept id=\"a\"><title>A</title></concept>"),
    ]);
    assert_eq!(problems(&adapted), ["error a.dita:1 the topic has no DITA document type"]);
    assert!(!adapted.complete);
}

#[cfg(unix)]
#[test]
fn topic_that_links_outside_the_docleaf_is_an_error() {
    let dir = docleaf(&[
        ("leaf/guide.ditamap", map("<topicref href=\"a.dita\"/>").as_bytes()),
        ("a.dita", concept("a", "<p>SECRET</p>").as_bytes()),
    ]);
    std::os::unix::fs::symlink("../a.dita", dir.path().join("leaf/a.dita")).unwrap();
    let adapted = read_source(&dir.path().join("leaf"), "guide.ditamap", None);
    assert_eq!(
        problems(&adapted),
        ["error guide.ditamap:1 DITA-OT reads a.dita, which is outside the docleaf"]
    );
    assert!(adapted.pages.is_empty());
}

#[test]
fn wrong_map_is_an_error() {
    let read = |path: &str, files: &[(&str, &[u8])]| {
        let adapted = read_source(docleaf(files).path(), path, None);
        assert!(!adapted.complete);
        problems(&adapted)
    };
    assert_eq!(read("no.ditamap", &[("a", b"")]), ["error no.ditamap:1 the file does not exist"]);
    assert_eq!(
        read("../a.ditamap", &[("a", b"")]),
        ["error ../a.ditamap:1 the path leaves the docleaf directory"]
    );
    assert_eq!(
        read("a.dita", &[("a.dita", b"")]),
        ["error a.dita:1 the source of type dita must be a .ditamap file"]
    );
    assert_eq!(
        read("m.ditamap", &[("m.ditamap", b"<map>\n<topicref")]),
        ["error m.ditamap:2 XML document structures must start and end within the same entity."]
    );
    assert_eq!(
        read("m.ditamap", &[("m.ditamap", map("").as_bytes())]),
        ["error m.ditamap:1 the map has no topics"]
    );
}

#[cfg(unix)]
#[test]
fn path_of_the_map_cannot_run_a_command() {
    let dir = docleaf(&[("a$(touch hacked)/m.ditamap", map("").as_bytes())]);
    let adapted = read_source(dir.path(), "a$(touch hacked)/m.ditamap", None);
    assert_eq!(
        problems(&adapted),
        [
            "error a$(touch hacked)/m.ditamap:1 the path of the map has a character that the dita command cannot read: \", $, ` or \\"
        ]
    );
}

#[test]
fn files_outside_the_docleaf_cannot_be_read() {
    let read = |doctype: &str, content: &str| {
        let topic = concept("a", content).replacen("\"concept.dtd\"", doctype, 1);
        let dir = docleaf(&[
            ("leaf/guide.ditamap", map("<topicref href=\"a.dita\"/>").as_bytes()),
            ("leaf/a.dita", topic.as_bytes()),
            ("secret.txt", b"SECRET"),
            ("secret.dita", concept("s", "<p id=\"p\">SECRET</p>").as_bytes()),
        ]);
        let adapted = read_source(&dir.path().join("leaf"), "guide.ditamap", None);
        assert!(!format!("{adapted:?}").contains("SECRET"));
        problems(&adapted)
    };
    let dtd = "\"concept.dtd\"";
    let outside = |file: &str| {
        vec![format!("error guide.ditamap:1 DITA-OT reads {file}, which is outside the docleaf")]
    };
    let secret_code = "<codeblock><coderef href=\"../secret.txt\"/></codeblock>";
    assert_eq!(read(dtd, secret_code), outside("../secret.txt"));
    assert_eq!(read(dtd, "<p conref=\"../secret.dita#s/p\"/>"), outside("../secret.dita"));

    let entities = "error a.dita:2 entities that read other files are not supported";
    let entity = "\"concept.dtd\" [<!ENTITY e SYSTEM \"../secret.txt\">]";
    assert_eq!(read(entity, "<p>&e;</p>"), [entities]);
    let example = "<codeblock><![CDATA[<!ENTITY e SYSTEM \"../secret.txt\">]]></codeblock>";
    let own_entity = "\"concept.dtd\" [<!ENTITY name \"Gateway\">]";
    assert_eq!(read(own_entity, &format!("<p>&name;</p>{example}")), NO_PROBLEMS);
}

#[test]
fn every_file_that_dita_ot_parses_is_checked() {
    let with_entity = |id: &str| {
        let entity = "\"concept.dtd\" [<!ENTITY e SYSTEM \"../secret.txt\">]";
        concept(id, "<p id=\"p\">&e;</p>").replacen("\"concept.dtd\"", entity, 1)
    };
    let values = "<!DOCTYPE val [<!ENTITY e SYSTEM \"../secret.txt\">]>
<val><prop att=\"platform\" val=\"x\" action=\"flag\"><startflag><alt-text>&e;</alt-text></startflag></prop></val>";
    let map = map("<topicref href=\"a.dita\"><ditavalref href=\"f.ditaval\"/></topicref>
<topicref href=\"b.DITA\"/>
<topicref href=\"c.txt\" format=\"dita\"/>");
    let topic = concept("a", "<p conref=\"d.inc#d/p\"/><p platform=\"x\">x</p>");
    let dir = docleaf(&[
        ("leaf/guide.ditamap", map.as_bytes()),
        ("leaf/a.dita", topic.as_bytes()),
        ("leaf/b.DITA", with_entity("b").as_bytes()),
        ("leaf/c.txt", with_entity("c").as_bytes()),
        ("leaf/d.inc", with_entity("d").as_bytes()),
        ("leaf/f.ditaval", values.as_bytes()),
        ("secret.txt", b"SECRET"),
    ]);
    let adapted = read_source(&dir.path().join("leaf"), "guide.ditamap", None);
    assert!(!format!("{adapted:?}").contains("SECRET"));
    let message = "entities that read other files are not supported";
    assert_eq!(
        problems(&adapted),
        [
            format!("error b.DITA:2 {message}"),
            format!("error c.txt:2 {message}"),
            format!("error d.inc:2 {message}"),
            format!("error f.ditaval:1 {message}"),
        ]
    );
}

#[test]
fn xml_shown_as_code_can_have_any_document_type() {
    let example = "<!DOCTYPE own SYSTEM \"own.dtd\">\n<own/>";
    let adapted = read(&[
        ("guide.ditamap", &map("<topicref href=\"a.dita\"/>")),
        ("a.dita", &concept("a", "<codeblock><coderef href=\"own.xml\"/></codeblock>")),
        ("own.xml", example),
    ]);
    assert_eq!(problems(&adapted), NO_PROBLEMS);
    assert_eq!(blocks(&adapted, "a"), [json!({ "type": "code", "value": example })]);
    assert!(adapted.files.contains("own.xml"));
}

#[test]
fn image_outside_the_docleaf_does_not_hide_other_errors() {
    let content = "<p><image href=\"../x.png\" scope=\"external\"/></p>\n<p conref=\"#a/gone\"/>";
    let found = body_problems(content);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0], "error a.dita:5 image \"../x.png\" does not exist");
    assert!(found[1].starts_with("error a.dita:6 Unable to find the @conref target"), "{found:?}");
}

#[test]
fn topics_with_the_same_page_id_are_errors() {
    let adapted = read(&[
        ("guide.ditamap", &map("<topicref href=\"a.dita\"/>\n<topicref href=\"a.xml\"/>")),
        ("a.dita", &concept("a", "")),
        ("a.xml", &concept("b", "")),
    ]);
    assert_eq!(
        problems(&adapted),
        ["error guide.ditamap:5 a.xml and a.dita have the same page ID \"a\""]
    );
    assert_eq!(adapted.pages.len(), 1);
    assert!(!adapted.complete);
}

#[test]
fn files_that_are_not_utf_8_are_errors() {
    let topic = concept("a", "<p>\u{e9}</p>");
    let latin: Vec<u8> = topic
        .replace("version=\"1.0\"", "version=\"1.0\" encoding=\"iso-8859-1\"")
        .chars()
        .map(|c| c as u8)
        .collect();
    let map = map("<topicref href=\"a.dita\"/>");
    for text in [latin, topic.replace("\"1.0\"", "\"1.0\" encoding='ibm037'").into_bytes()] {
        let dir = docleaf(&[("guide.ditamap", map.as_bytes()), ("a.dita", &text)]);
        let adapted = read_source(dir.path(), "guide.ditamap", None);
        let expected = "error a.dita:1 the file is not UTF-8".to_owned();
        assert!(problems(&adapted).contains(&expected), "{:?}", problems(&adapted));
        assert!(adapted.pages.is_empty());
    }
}

#[test]
fn chunked_topics_share_one_page() {
    let adapted = read(&[
        (
            "guide.ditamap",
            &map("<topicref href=\"a.dita\" chunk=\"to-content\"><topicref href=\"b.dita\"/></topicref>
<topicref href=\"c.dita\"/>"),
        ),
        ("a.dita", &concept("a", "")),
        ("b.dita", &concept("b", "<p id=\"p\">p</p>")),
        ("c.dita", &concept("c", "<p><xref href=\"b.dita\"/> <xref href=\"b.dita#b/p\">p</xref></p>")),
    ]);
    assert_eq!(problems(&adapted), NO_PROBLEMS);
    let ids: Vec<_> = adapted.pages.iter().map(|page| page.id.as_str()).collect();
    assert_eq!(ids, ["a", "c"]);
    assert_eq!(blocks(&adapted, "a"), [heading(2, "b", "Title of b"), line("p")]);
    let found: Vec<_> = links(&blocks(&adapted, "c")).into_iter().map(|link| link.0).collect();
    assert_eq!(found, ["leaf://guide/a#b", "leaf://guide/a#b"]);
    assert!(adapted.files.contains("b.dita"));
}
