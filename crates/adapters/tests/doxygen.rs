mod support;

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use suds_adapters::{Adapted, adapt};
use suds_model::{Id, Source, SourceKind};
use support::{docleaf, paragraph, problems, text, with_sources};

const DOXYFILE: &str = "PROJECT_NAME = \"Test\"\nINPUT = include\n";

fn doxygen(path: &str, chip: Option<&str>) -> Source {
    let chip = chip.map(|chip| Id::new(chip).unwrap());
    Source { kind: SourceKind::Doxygen, path: path.into(), chip }
}

fn read_source(root: &Path, path: &str) -> Adapted {
    read_first("api", root, &[doxygen(path, None)])
}

fn read_first(docleaf: &str, root: &Path, sources: &[Source]) -> Adapted {
    adapt(root, &with_sources(docleaf, sources), &sources[0])
}

fn read(files: &[(&str, &str)]) -> Adapted {
    let mut all: Vec<(&str, &[u8])> = vec![("Doxyfile", DOXYFILE.as_bytes())];
    all.extend(files.iter().map(|(path, contents)| (*path, contents.as_bytes())));
    read_source(docleaf(&all).path(), "Doxyfile")
}

#[track_caller]
fn read_correct(files: &[(&str, &str)]) -> Adapted {
    let adapted = read(files);
    assert_eq!(problems(&adapted), Vec::<String>::new());
    assert!(adapted.complete);
    adapted
}

fn page_ids(adapted: &Adapted) -> Vec<&str> {
    adapted.pages.iter().map(|page| page.id.as_str()).collect()
}

fn blocks(adapted: &Adapted, page: &str) -> Vec<Value> {
    let page = adapted.pages.iter().find(|found| found.id.as_str() == page).unwrap();
    page.content.iter().map(|block| serde_json::to_value(block).unwrap()).collect()
}

fn symbols(adapted: &Adapted, page: &str) -> Vec<Value> {
    blocks(adapted, page).into_iter().filter(|block| block["type"] == "symbol").collect()
}

fn signatures(adapted: &Adapted, page: &str) -> Vec<String> {
    let symbols = symbols(adapted, page);
    symbols.iter().map(|s| s["signature"].as_str().unwrap().to_owned()).collect()
}

fn description_problems(comment: &str) -> (Value, Vec<String>) {
    let header = format!("/** @file */\n/**\n{comment}\n*/\nvoid f(int a);\nvoid g(void);\n");
    let adapted = read(&[("include/a.h", &header)]);
    (symbols(&adapted, "include/a.h")[0]["children"].clone(), problems(&adapted))
}

#[track_caller]
fn description(comment: &str) -> Value {
    let (content, problems) = description_problems(comment);
    assert_eq!(problems, Vec::<String>::new(), "{comment}");
    content
}

fn code(value: &str) -> Value {
    json!({ "type": "code", "value": value })
}

fn label(value: &str) -> Value {
    paragraph(json!([{ "type": "strong", "children": [text(value)] }]))
}

fn cell(header: bool, children: Value) -> Value {
    json!({ "header": header, "colspan": 1, "rowspan": 1, "children": [paragraph(children)] })
}

fn header(names: &[&str]) -> Value {
    names.iter().map(|name| cell(true, json!([text(name)]))).collect()
}

#[test]
fn every_kind_of_symbol_has_a_name_and_a_signature() {
    let adapted = read_correct(&[(
        "include/a.h",
        "/** @file */
/** S */ struct s_t { int a; };
/** U */ union u_t { int a; };
/** M */
#define LIMIT 10
/** M */
#define ADD(a, b) ((a) + (b))
/** M */
#define NOTHING()
/** M */
#define LONG(x) do { \\
  x; } while (0)
/** E */ enum e_t { A };
/** T */ typedef unsigned int t_t;
/** T */ typedef void (*handler_t)(int code);
/** T */ typedef int triple_t[3];
/** V */ extern const int v;
/** V */ extern int list[4];
/** V */ extern void (*hook)(int);
/** F */ int f(const char *a, int b);
",
    )]);
    let symbols = symbols(&adapted, "include/a.h");
    let found: Vec<_> = symbols
        .iter()
        .map(|s| {
            assert_eq!(s["name"], s["anchor"]);
            [&s["kind"], &s["name"], &s["signature"]].map(|v| v.as_str().unwrap())
        })
        .collect();
    assert_eq!(
        found,
        [
            ["struct", "s_t", "struct s_t"],
            ["union", "u_t", "union u_t"],
            ["macro", "LIMIT", "#define LIMIT 10"],
            ["macro", "ADD", "#define ADD(a, b) ((a) + (b))"],
            ["macro", "NOTHING", "#define NOTHING()"],
            ["macro", "LONG", "#define LONG(x)"],
            ["enum", "e_t", "enum e_t"],
            ["typedef", "t_t", "typedef unsigned int t_t"],
            ["typedef", "handler_t", "typedef void(* handler_t) (int code)"],
            ["typedef", "triple_t", "typedef int triple_t[3]"],
            ["variable", "v", "const int v"],
            ["variable", "list", "int list[4]"],
            ["variable", "hook", "void(* hook) (int)"],
            ["function", "f", "int f(const char *a, int b)"],
        ]
    );
}

#[test]
fn groups_headers_and_written_pages_become_pages() {
    let adapted = read_correct(&[
        (
            "include/a.h",
            "/** @defgroup radio Radio
 * @brief Sends packets.
 * @{ */
/** Sends. */ void radio_send(void);
/** @defgroup radio-power Power
 * @{ */
/** Sets power. */ void radio_power(void);
/** @} */
/** @} */
",
        ),
        (
            "include/b.h",
            "/** @file\n * @brief Clock header. */\n/** Starts. */ void clock_on(void);\n",
        ),
        ("include/plain.h", "int plain;\n"),
        (
            "include/b.c",
            "#include \"b.h\"\n/** Private. */ static int s;\n/** Again. */ void clock_on(void) {}\n",
        ),
        (
            "include/main.dox",
            "/** @mainpage Start here\n * Hello. See @subpage setup. */\n/** @page setup Set up\n * @section wires Wires\n * Text. */\n",
        ),
    ]);
    assert_eq!(page_ids(&adapted), ["index", "setup", "radio", "radio-power", "include/b.h"]);
    assert_eq!(
        serde_json::to_value(&adapted.nav.items).unwrap(),
        json!([
            { "page": "index", "title": "Start here", "children": [
                { "page": "setup", "title": "Set up" }
            ] },
            { "page": "radio", "title": "Radio", "children": [
                { "page": "radio-power", "title": "Power" }
            ] },
            { "page": "include/b.h", "title": "b.h" },
        ])
    );
    assert_eq!(
        blocks(&adapted, "radio")[..3],
        [
            json!({ "type": "heading", "level": 1, "anchor": "radio", "children": [text("Radio")] }),
            paragraph(json!([text("Sends packets.")])),
            json!({ "type": "heading", "level": 2, "anchor": "functions", "children": [text("Functions")] }),
        ]
    );
    assert_eq!(signatures(&adapted, "radio"), ["void radio_send(void)"]);
    assert_eq!(signatures(&adapted, "include/b.h"), ["void clock_on(void)"]);
    assert_eq!(
        blocks(&adapted, "setup")[1],
        json!({ "type": "heading", "level": 2, "anchor": "wires", "children": [text("Wires")] })
    );
    let files: Vec<_> = adapted.files.iter().map(String::as_str).collect();
    assert_eq!(
        files,
        [
            "Doxyfile",
            "include/a.h",
            "include/b.c",
            "include/b.h",
            "include/main.dox",
            "include/plain.h"
        ]
    );
}

#[test]
fn symbol_describes_its_parameters_and_result() {
    let content = "/** @file */
/**
 * @brief Reads a value.
 *
 * More text.
 *
 * @param[in] a,b Two inputs.
 * @param[out] c Output.
 * @return A status.
 * @retval 0 Good.
 */
int f(int a, int b, int *c);
/** Named inline. */
void g(int a /**< The input. */, int b);
";
    let adapted = read_correct(&[("include/a.h", content)]);
    let symbols = symbols(&adapted, "include/a.h");
    let name = |name: &str| cell(false, json!([code(name)]));
    let words = |value: &str| cell(false, json!([text(value)]));
    assert_eq!(
        symbols[0]["children"],
        json!([
            paragraph(json!([text("Reads a value.")])),
            paragraph(json!([text("More text.")])),
            label("Parameters"),
            { "type": "table", "rows": [
                header(&["Name", "Direction", "Description"]),
                [cell(false, json!([code("a"), text(", "), code("b")])), words("in"), words("Two inputs.")],
                [name("c"), words("out"), words("Output.")],
            ] },
            label("Returns"),
            paragraph(json!([text("A status.")])),
            label("Return values"),
            { "type": "table", "rows": [
                header(&["Value", "Description"]),
                [name("0"), words("Good.")],
            ] },
        ])
    );
    assert_eq!(
        symbols[1]["children"],
        json!([
            paragraph(json!([text("Named inline.")])),
            label("Parameters"),
            { "type": "table", "rows": [
                header(&["Name", "Description"]),
                [name("a"), words("The input.")],
            ] },
        ])
    );
}

#[test]
fn structs_and_enums_list_their_members() {
    let content = "/** @file */
/** Config. */
struct config {
  int size; /**< Size. */
  void (*done)(int); /**< Callback. */
  unsigned flag : 3; /**< Flag. */
  char name[8]; /**< Name. */
  union { int whole; /**< Whole. */ }; 
};
/** Mode. */
enum mode { MODE_A = 1, /**< First. */ MODE_B /**< Second. */ };
";
    let adapted = read_correct(&[("include/a.h", content)]);
    let symbols = symbols(&adapted, "include/a.h");
    let row = |name: &str, kind: &str, about: &str| {
        json!([
            cell(false, json!([code(name)])),
            cell(false, json!([code(kind)])),
            cell(false, json!([text(about)])),
        ])
    };
    assert_eq!(
        symbols[0]["children"].as_array().unwrap()[1..],
        [
            label("Fields"),
            json!({ "type": "table", "rows": [
                header(&["Name", "Type", "Description"]),
                row("size", "int", "Size."),
                row("done", "void(*)(int)", "Callback."),
                row("flag", "unsigned : 3", "Flag."),
                row("name", "char[8]", "Name."),
                row("whole", "int", "Whole."),
            ] })
        ]
    );
    let mut second = row("MODE_B", "", "Second.");
    second[1]["children"] = json!([]);
    assert_eq!(
        symbols[1]["children"].as_array().unwrap()[1..],
        [
            label("Values"),
            json!({ "type": "table", "rows": [
                header(&["Name", "Value", "Description"]),
                row("MODE_A", "1", "First."),
                second,
            ] })
        ]
    );
}

#[test]
fn types_without_a_name_do_not_show_the_name_doxygen_gives_them() {
    let content = "/** @file */
/** Limits. */
enum { LIMIT_A, /**< a */ LIMIT_B };
/** Outer. */
typedef struct {
  struct { int x; /**< X. */ } point[2]; /**< Points. */
  struct inner { int y; /**< Y. */ } in; /**< Inner. */
} outer_t;
/** Same name. */
typedef struct same { int a; /**< a */ } same;
/** Same name. */
typedef enum mode { MODE_A /**< a */ } mode;
/** Hidden. */
typedef struct hidden hidden;
";
    let adapted = read_correct(&[("include/a.h", content)]);
    assert!(!format!("{:?}", adapted.pages).contains('@'));
    assert_eq!(
        signatures(&adapted, "include/a.h"),
        [
            "struct outer_t",
            "struct outer_t::inner",
            "struct same",
            "enum {...}",
            "enum mode",
            "typedef struct hidden hidden"
        ]
    );
    let symbols = symbols(&adapted, "include/a.h");
    assert_eq!(symbols[3]["name"], "LIMIT_A");
    let kind = &symbols[0]["children"][2]["rows"][2][1]["children"][0]["children"][0]["value"];
    assert_eq!(kind, "struct {...}[2]");
}

#[test]
fn text_keeps_its_formatting() {
    assert_eq!(
        description(
            "One `two`\n three **four** _five_ H<sub>2</sub>O &copy; a -- b\\n c :: 1 < 2 &nbsp;x"
        ),
        json!([paragraph(json!([
            text("One "),
            code("two"),
            text(" three "),
            { "type": "strong", "children": [text("four")] },
            text(" "),
            { "type": "emphasis", "children": [text("five")] },
            text(" H"),
            { "type": "html", "value": "<sub>" },
            text("2"),
            { "type": "html", "value": "</sub>" },
            text("O © a – b"),
            { "type": "break" },
            text("c :: 1 < 2 \u{a0}x"),
        ]))])
    );
}

#[test]
fn lists_tables_code_and_notes_are_read() {
    let item = |blocks: Value| json!({ "children": blocks });
    assert_eq!(
        description("- one\n- two\n  1. deep\n"),
        json!([{ "type": "list", "ordered": false, "items": [
            item(json!([paragraph(json!([text("one")]))])),
            item(json!([paragraph(json!([text("two")])), { "type": "list", "ordered": true, "items": [
                item(json!([paragraph(json!([text("deep")]))])),
            ] }])),
        ] }])
    );
    assert_eq!(
        description("| A | B |\n|---|---|\n| 1 | `2` |\n"),
        json!([{ "type": "table", "rows": [
            header(&["A", "B"]),
            [cell(false, json!([text("1")])), cell(false, json!([code("2")]))],
        ] }])
    );
    let block = |language: Value, value: &str| {
        let mut block = json!({ "type": "code", "value": value });
        if !language.is_null() {
            block["language"] = language;
        }
        block
    };
    assert_eq!(
        description("@code{.c}\nint x = 1; // <hi>\n\n  y();\n@endcode"),
        json!([block(json!("c"), "int x = 1; // <hi>\n\n  y();")])
    );
    assert_eq!(
        description("@verbatim\nraw <x>\n  y\n@endverbatim"),
        json!([block(Value::Null, "raw <x>\n  y")])
    );
    let note =
        |kind: &str, children: Value| json!({ "type": "note", "kind": kind, "children": children });
    let words = |value: &str| paragraph(json!([text(value)]));
    assert_eq!(
        description(
            "Text.\n@note A note.\n@warning Careful.\n@attention Look.\n@deprecated Use g.\n"
        ),
        json!([
            words("Text."),
            note("note", json!([words("A note.")])),
            note("warning", json!([words("Careful.")])),
            note("important", json!([words("Look.")])),
            note("warning", json!([label("Deprecated"), words("Use g.")])),
        ])
    );
}

#[test]
fn labelled_sections_keep_their_label() {
    let words = |value: &str| paragraph(json!([text(value)]));
    assert_eq!(
        description("@see one\n@see two\n@since 1.2\n@pre Ready.\n@par My title\nBody.\n"),
        json!([
            label("See also"),
            words("one"),
            words("two"),
            label("Since"),
            words("1.2"),
            label("Precondition"),
            words("Ready."),
            label("My title"),
            words("Body."),
        ])
    );
}

#[test]
fn links_are_kept_unresolved() {
    let content = "/** @defgroup a Group A
 * See @ref f, @ref b, @ref MODE_A, @ref deep \"deep part\" and [out](https://example.com).
 * @{ */
/** Uses [x](leaf://other/p#q), [y](sym://api/f) and [z](space://zigbee). */ void f(void);
/** @} */
/** @defgroup b Group B
 * @{ */
/** Mode. */ enum mode { MODE_A /**< a */ };
/** @} */
/** @page p P
 * @section deep Deep
 * Text. */
";
    let adapted = read_correct(&[("include/a.h", content)]);
    let links = |blocks: Value| -> Vec<Value> {
        let children = blocks["children"].as_array().unwrap().clone();
        children.into_iter().filter(|child| child["type"] == "link").collect()
    };
    let link = |target: Value, children: Value, line: u32| {
        json!({
            "type": "link", "ref": target, "children": children,
            "source": { "file": "include/a.h", "line": line }
        })
    };
    let own = |page: &str, anchor: &str| json!({ "kind": "leaf", "leaf": "api", "page": page, "anchor": anchor });
    assert_eq!(
        links(blocks(&adapted, "a")[1].clone()),
        [
            link(own("a", "f"), json!([text("f")]), 1),
            link(
                json!({ "kind": "leaf", "leaf": "api", "page": "b" }),
                json!([text("Group B")]),
                1
            ),
            link(own("b", "mode"), json!([text("MODE_A")]), 1),
            link(own("p", "deep"), json!([text("deep part")]), 1),
            link(
                json!({ "kind": "external", "url": "https://example.com" }),
                json!([text("out")]),
                1
            ),
        ]
    );
    assert_eq!(
        links(symbols(&adapted, "a")[0]["children"][0].clone()),
        [
            link(
                json!({ "kind": "leaf", "leaf": "other", "page": "p", "anchor": "q" }),
                json!([text("x")]),
                4
            ),
            link(json!({ "kind": "sym", "leaf": "api", "name": "f" }), json!([text("y")]), 4),
            link(json!({ "kind": "space", "space": "zigbee" }), json!([text("z")]), 4),
        ]
    );
}

#[test]
fn sections_are_link_targets_under_the_name_in_the_source() {
    let content = "/** @file */
/** See @ref same, @ref a_1b, @ref mdio, @ref spot \"here\". */ void f(void);
/** Same. */ typedef struct same { int a; /**< a */ } same;
/** @mainpage Main
 * @section a_1b One
 * @section mdio Two
 * @anchor spot Text. */
";
    let adapted = read_correct(&[("include/a.h", content)]);
    let children = &symbols(&adapted, "include/a.h")[1]["children"][0]["children"];
    let targets: Vec<_> = children
        .as_array()
        .unwrap()
        .iter()
        .filter(|child| child["type"] == "link")
        .map(|link| {
            (link["ref"]["page"].as_str().unwrap(), link["ref"]["anchor"].as_str().unwrap())
        })
        .collect();
    assert_eq!(
        targets,
        [("include/a.h", "same"), ("index", "a_1b"), ("index", "mdio"), ("index", "mdio")]
    );
}

#[test]
fn reference_to_the_main_page_is_a_link() {
    let adapted = read_correct(&[(
        "include/a.h",
        "/** @file */\n/** @ref index */ void f(void);\n/** @mainpage Main\n * Text. */\n",
    )]);
    assert_eq!(link_targets(&adapted), [("Main".to_owned(), "leaf://api/index".to_owned())]);
}

#[test]
fn wrong_links_are_reported() {
    let (_, problems) = description_problems(
        "[a](leaf://Bad) [b](missing/x.html) [c](https://docs.silabs.com/zigbee/9.1.0/boot/a) g()",
    );
    let place = "include/a.h:5";
    assert_eq!(
        problems,
        [
            format!(
                "error {place} \"leaf://Bad\": \"Bad\" is not a valid id: expected lowercase letters, digits and single hyphens"
            ),
            format!("error {place} \"missing/x.html\" is not a full address"),
            format!(
                "warning {place} the link always opens docs.silabs.com, whatever docspace is being read"
            ),
        ]
    );
}

#[test]
fn link_to_something_without_a_page_is_a_warning() {
    let adapted = read(&[
        ("include/a.h", "/** @file */\n/** See plain.h for more. */ void f(void);\n"),
        ("include/plain.h", "int plain;\n"),
    ]);
    assert_eq!(
        problems(&adapted),
        ["warning include/a.h:2 \"plain.h\" is not a link, because its target has no page"]
    );
    let children = &symbols(&adapted, "include/a.h")[0]["children"];
    assert_eq!(*children, json!([paragraph(json!([text("See plain.h for more.")]))]));
}

#[test]
fn tags_that_are_not_supported_are_errors_with_their_place() {
    for (comment, tag) in [
        ("@f$ x^2 @f$", "formula"),
        ("@htmlonly <b>x</b> @endhtmlonly", "htmlonly"),
        ("<center>x</center>", "center"),
        ("**a <center>x</center>**", "center"),
        ("> quote", "blockquote"),
        ("<dl><dt>T<dd>D</dl>", "variablelist"),
    ] {
        let header = format!("/** @file */\n/**\n{comment}\n*/\nvoid f(void);\n");
        let problems = problems(&read(&[("include/a.h", &header)]));
        assert_eq!(
            problems,
            [format!("error include/a.h:5 <{tag}> in the Doxygen XML is not supported")],
            "{comment}"
        );
    }
    let (_, dot) = description_problems("@dot\ndigraph { a }\n@enddot");
    assert_eq!(dot, ["error include/a.h:7 <dot> in the Doxygen XML is not supported"]);
    let cpp = read(&[(
        "include/a.hpp",
        "/** @file */\n/** C */\nclass C { public: /** m */ void m(); };\n",
    )]);
    assert_eq!(problems(&cpp), ["error include/a.hpp:3 class \"C\" is not supported"]);
    assert!(!cpp.complete);
}

#[test]
fn text_for_other_formats_is_left_out() {
    let content = description("a @latexonly x @endlatexonly @manonly y @endmanonly b");
    assert_eq!(content, json!([paragraph(json!([text("a b")]))]));
}

#[test]
fn content_nested_too_deeply_is_an_error() {
    let list: String = (0..30).map(|depth| format!("{}- x\n", "  ".repeat(depth))).collect();
    let (_, problems) = description_problems(&list);
    assert_eq!(problems, ["error include/a.h:35 the content is nested too deeply"]);
}

#[test]
fn anchors_on_a_page_are_unique() {
    let content = "/** @defgroup functions Functions
 * @{ */
/** a */ void functions(void);
/** b */ int same(int);
/** c */ int same(char *);
/** @} */
";
    let adapted = read_correct(&[("include/a.h", content)]);
    let anchors: Vec<_> = blocks(&adapted, "functions")
        .iter()
        .filter_map(|block| block["anchor"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(anchors, ["functions-1", "functions-2", "functions", "same", "same-1"]);
}

#[test]
fn struct_in_two_groups_is_shown_once() {
    let content = "/** @defgroup a A */
/** @defgroup b B */
/** @ingroup a b
 * Shared. */
struct shared { int x; /**< x */ };
/** @ingroup b
 * Other. */
struct other { int x; /**< x */ };
";
    let adapted = read_correct(&[("include/a.h", content)]);
    assert_eq!(signatures(&adapted, "a"), ["struct shared"]);
    assert_eq!(signatures(&adapted, "b"), ["struct other"]);
}

#[test]
fn chip_is_in_the_page_id_and_on_every_symbol() {
    let header =
        "/** @defgroup radio Radio\n * See @ref f.\n * @{ */\n/** f */ void f(void);\n/** @} */\n";
    let dir =
        docleaf(&[("mg24/Doxyfile", DOXYFILE.as_bytes()), ("mg24/include/a.h", header.as_bytes())]);
    let mg24 = doxygen("mg24/Doxyfile", Some("efr32mg24"));
    let one = read_first("api", dir.path(), std::slice::from_ref(&mg24));
    assert_eq!(page_ids(&one), ["radio"]);
    let several =
        read_first("api", dir.path(), &[mg24, doxygen("mg26/Doxyfile", Some("efr32mg26"))]);
    assert_eq!(problems(&several), Vec::<String>::new());
    assert_eq!(page_ids(&several), ["efr32mg24/radio"]);
    assert_eq!(several.nav.items[0].page.as_str(), "efr32mg24/radio");
    let link = &blocks(&several, "efr32mg24/radio")[1]["children"][1];
    assert_eq!(link["ref"]["page"], "efr32mg24/radio");
    assert_eq!(link["source"], json!({ "file": "mg24/include/a.h", "line": 1 }));
    assert_eq!(symbols(&several, "efr32mg24/radio")[0]["chip"], "efr32mg24");
}

#[test]
fn doxyfile_cannot_change_where_files_are_written() {
    let doxyfile = "INPUT = include
GENERATE_HTML = YES
GENERATE_XML = NO
OUTPUT_DIRECTORY = out
GENERATE_TAGFILE = my.tag
WARN_LOGFILE = warnings.txt
WARN_AS_ERROR = YES
FULL_PATH_NAMES = NO
CREATE_SUBDIRS = YES
XML_OUTPUT = other \\";
    let header = "/** @file */\n/** f\n * @param wrong x */ void f(int a);\n";
    let dir = docleaf(&[
        ("my docs/Doxyfile", doxyfile.as_bytes()),
        ("my docs/include/a.h", header.as_bytes()),
    ]);
    let adapted = read_source(dir.path(), "my docs/Doxyfile");
    assert_eq!(
        problems(&adapted),
        [
            "warning my docs/include/a.h:2 argument 'wrong' of command @param is not found in the argument list of f(int a)"
        ]
    );
    assert_eq!(page_ids(&adapted), ["include/a.h"]);
    let mut left: Vec<_> =
        fs::read_dir(dir.path().join("my docs")).unwrap().map(|e| e.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left, ["Doxyfile", "include"]);
}

#[test]
fn directory_with_spaces_works() {
    let dir = docleaf(&[
        ("a b \"c\" #d/Doxyfile", DOXYFILE.as_bytes()),
        ("a b \"c\" #d/include/a.h", b"/** @file */\n/** f */ void f(void);\n"),
    ]);
    let adapted = read_source(&dir.path().join("a b \"c\" #d"), "Doxyfile");
    assert_eq!(problems(&adapted), Vec::<String>::new());
    assert_eq!(page_ids(&adapted), ["include/a.h"]);
}

#[test]
fn reading_in_two_directories_gives_the_same_pages() {
    let files = [
        (
            "include/z.h",
            "/** @file */\n/** z */ enum { Z };\n/** s */ struct s { union { int a; /**< a */ } u; /**< u */ };\n",
        ),
        ("include/a.h", "/** @file */\n/** a */ void a(void);\n"),
    ];
    let reversed: Vec<_> = files.iter().copied().rev().collect();
    assert_eq!(read_correct(&files), read_correct(&reversed));
}

#[test]
fn problems_with_the_source_are_errors() {
    let read_path = |files: &[(&str, &str)], path: &str| {
        let files: Vec<_> = files.iter().map(|(path, text)| (*path, text.as_bytes())).collect();
        let adapted = read_source(docleaf(&files).path(), path);
        assert!(!adapted.complete);
        problems(&adapted)
    };
    assert_eq!(read_path(&[("a", "")], "Doxyfile"), ["error Doxyfile:1 the file does not exist"]);
    assert_eq!(
        read_path(&[("api/a", "")], "api"),
        ["error api:1 the source of type doxygen must be a Doxyfile"]
    );
    assert_eq!(
        read_path(&[("a", "")], "../Doxyfile"),
        ["error ../Doxyfile:1 the path leaves the docleaf directory"]
    );
    assert_eq!(
        read_path(&[("Doxyfile", DOXYFILE), ("include/a.h", "int a;\n")], "Doxyfile"),
        ["error Doxyfile:1 Doxygen found no documented groups, headers or pages"]
    );
    let dir = docleaf(&[
        ("leaf/Doxyfile", b"INPUT = ../include"),
        ("include/a.h", b"/** @file */\n/** a */ int a;\n"),
    ]);
    let outside = read_source(&dir.path().join("leaf"), "Doxyfile");
    let shown = dir.path().canonicalize().unwrap().join("include/a.h");
    assert_eq!(
        problems(&outside),
        [format!(
            "error Doxyfile:1 Doxygen reads {}, which is outside the docleaf",
            shown.display()
        )]
    );
}

#[cfg(unix)]
#[test]
fn doxyfile_cannot_run_programs() {
    let script = "#!/bin/sh\ntouch \"$(dirname \"$0\")/ran\"\ncat \"$1\" 2>/dev/null\n";
    let filters = "INPUT_FILTER = \"sh dot\"
FILTER_PATTERNS = \"*.h=sh dot\"
FILTER_SOURCE_FILES = YES
FILTER_SOURCE_PATTERNS = \"*.h=sh dot\"
FILE_VERSION_FILTER = \"sh dot\"
";
    let doxyfile = "INPUT = include\n@INCLUDE = more.cfg\nDOT_PATH = .\nEXTERNAL_TOOL_PATH = .\nSOURCE_BROWSER = YES\nPROJECT_BRIEF = \"open";
    let header = "/** @file */\n/** f\n * @dot\n * digraph { a }\n * @enddot */ void f(void);\n";
    let dir = docleaf(&[
        ("Doxyfile", doxyfile.as_bytes()),
        ("more.cfg", filters.as_bytes()),
        ("dot", script.as_bytes()),
        ("include/a.h", header.as_bytes()),
    ]);
    let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(dir.path().join("dot"), executable).unwrap();
    let adapted = read_source(dir.path(), "Doxyfile");
    assert!(!dir.path().join("ran").exists());
    let problems = problems(&adapted);
    for key in ["INPUT_FILTER", "FILTER_PATTERNS"] {
        let warning =
            format!("warning Doxyfile:1 {key} is ignored, because it makes Doxygen run a program");
        assert!(problems.contains(&warning), "{problems:?}");
    }
}

#[test]
fn files_outside_the_docleaf_cannot_be_included() {
    let read_with = |doxyfile: &str, comment: &str| {
        let header = format!("/** @file */\n/** f\n * {comment} */\nvoid f(void);\n");
        let dir = docleaf(&[
            ("leaf/Doxyfile", format!("INPUT = include\n{doxyfile}").as_bytes()),
            ("leaf/include/a.h", header.as_bytes()),
            ("leaf/examples/deep/in.c", b"int in;\n"),
            ("secret.c", b"int secret;\n"),
        ]);
        let root = dir.path().canonicalize().unwrap();
        let comment = comment.replace("ROOT", root.to_str().unwrap());
        let header = format!("/** @file */\n/** f\n * {comment} */\nvoid f(void);\n");
        fs::write(root.join("leaf/include/a.h"), header).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("../../secret.c", root.join("leaf/examples/link.c")).unwrap();
        let adapted = read_source(&root.join("leaf"), "Doxyfile");
        let shown = format!("{:?}", adapted.pages);
        let problems: Vec<_> = problems(&adapted)
            .into_iter()
            .map(|problem| problem.replace(root.to_str().unwrap(), "ROOT"))
            .collect();
        (shown, problems, adapted.files.contains("examples/deep/in.c"))
    };
    let inside = read_with("EXAMPLE_PATH = examples\nEXAMPLE_RECURSIVE = YES", "@include in.c");
    assert!(inside.0.contains("int in;"));
    assert_eq!((inside.1, inside.2), (Vec::new(), true));

    for comment in [
        "@include ROOT/secret.c",
        "@verbinclude \"../secret.c\"",
        "@includelineno{} ROOT/secret.c",
        "@snippet ROOT/secret.c a",
    ] {
        let (shown, problems, _) = read_with("", comment);
        assert!(!shown.contains("int secret;"), "{comment}");
        let name = if comment.contains("..") { "../secret.c" } else { "ROOT/secret.c" };
        let error = format!(
            "error include/a.h:3 {name:?} is a file outside the docleaf, it cannot be included"
        );
        assert!(problems.contains(&error), "{comment}: {problems:?}");
    }
    if cfg!(unix) {
        let (shown, problems, _) = read_with("EXAMPLE_PATH = examples", "@include link.c");
        assert!(!shown.contains("int secret;"));
        let error =
            "error include/a.h:3 \"link.c\" is a file outside the docleaf, it cannot be included";
        assert!(problems.contains(&error.to_owned()), "{problems:?}");
    }
    let (shown, problems, _) = read_with("EXAMPLE_PATH = ..", "@include secret.c");
    assert!(!shown.contains("int secret;"));
    assert_eq!(
        problems,
        ["error Doxyfile:1 EXAMPLE_PATH has \"..\", which is outside the docleaf"]
    );
    let (shown, problems, _) =
        read_with("ALIASES = \"show{1}=@include \\1\"", "@show{ROOT/secret.c}");
    assert!(!shown.contains("int secret;"));
    assert_eq!(
        problems,
        [
            "error include/a.h:3 \"ROOT/secret.c\" is a file outside the docleaf, it cannot be included"
        ]
    );
}

#[test]
fn links_that_doxygen_cannot_resolve_are_errors() {
    let (_, problems) = description_problems(
        "@ref missing\n@link gone x @endlink\n@leaf{other} @space{a,b, c}\n@unknown\n@include no.c",
    );
    assert_eq!(
        problems,
        [
            "error include/a.h:3 unable to resolve reference to 'missing' for \\ref command",
            "error include/a.h:4 unable to resolve link to 'gone' for \\link command",
            "error include/a.h:5 @leaf needs an address and a text: @leaf{address,text}",
            "error include/a.h:5 @space needs an address and a text: @space{address,text}",
            "warning include/a.h:6 Found unknown command '@unknown'",
            "error include/a.h:7 included file 'no.c' is not found. Check your EXAMPLE_PATH",
        ]
    );
}

#[test]
fn warnings_about_links_cannot_be_turned_off() {
    let doxyfile = "INPUT = include\nWARNINGS = NO\nWARN_IF_DOC_ERROR = NO\nWARN_FORMAT = \"x\"\n";
    let header = "/** @file */\n/** @ref missing */ void f(void);\n";
    let dir = docleaf(&[("Doxyfile", doxyfile.as_bytes()), ("include/a.h", header.as_bytes())]);
    let adapted = read_source(dir.path(), "Doxyfile");
    assert_eq!(
        problems(&adapted),
        ["error include/a.h:2 unable to resolve reference to 'missing' for \\ref command"]
    );
}

#[test]
fn leaf_and_space_commands_are_links() {
    for markdown in ["YES", "NO"] {
        let doxyfile =
            format!("INPUT = include\nMARKDOWN_SUPPORT = {markdown}\nALIASES = \"mine=Mine\"\n");
        let header = "/** @file */\n/** @leaf{boot/02-format#header,image header} @space{btmesh@1.0/a,x} @mine */ void f(void);\n";
        let dir = docleaf(&[("Doxyfile", doxyfile.as_bytes()), ("include/a.h", header.as_bytes())]);
        let adapted = read_source(dir.path(), "Doxyfile");
        assert_eq!(problems(&adapted), Vec::<String>::new());
        let source = json!({ "file": "include/a.h", "line": 2 });
        assert_eq!(
            symbols(&adapted, "include/a.h")[0]["children"][0]["children"],
            json!([
                { "type": "link", "children": [text("image header")], "source": source,
                  "ref": { "kind": "leaf", "leaf": "boot", "page": "02-format", "anchor": "header" } },
                text(" "),
                { "type": "link", "children": [text("x")], "source": source,
                  "ref": { "kind": "space", "space": "btmesh", "version": "1.0", "leaf": "a" } },
                text(" Mine"),
            ])
        );
    }
}

#[test]
fn empty_cells_and_items_have_no_text() {
    let content = description("| A | B |\n|---|---|\n| 1 |   |\n\n<ul><li></li></ul>");
    assert_eq!(content[0]["rows"][1][1]["children"], json!([]));
    assert_eq!(content[1]["items"], json!([{ "children": [] }]));
}

#[test]
fn typedef_with_the_name_of_its_struct_adds_its_own_description() {
    let content = "/** @file */
/** About the struct. */ struct s { int a; /**< a */ };
/** About the typedef. */ typedef struct s s;
/** Both. */ typedef struct t { int a; /**< a */ } t;
";
    let adapted = read_correct(&[("include/a.h", content)]);
    assert_eq!(signatures(&adapted, "include/a.h"), ["struct s", "struct t"]);
    let symbols = symbols(&adapted, "include/a.h");
    let words = |value: &str| paragraph(json!([text(value)]));
    let children = symbols[0]["children"].as_array().unwrap();
    assert_eq!(children[..2], [words("About the struct."), words("About the typedef.")]);
    let children = symbols[1]["children"].as_array().unwrap();
    assert_eq!(children[..2], [words("Both."), label("Fields")]);
}

#[test]
fn headings_in_a_group_of_fields_have_an_anchor() {
    let content = "/** @file */
/** S */ struct s {
  /** @name Radio
   * Text.
   * <h2>More</h2>
   * @{ */
  int a; /**< a */
  /** @} */
};
";
    let adapted = read_correct(&[("include/a.h", content)]);
    let children = symbols(&adapted, "include/a.h")[0]["children"].clone();
    let heading = children.as_array().unwrap().iter().find(|b| b["type"] == "heading").unwrap();
    assert_eq!(heading["anchor"], "more");
}

#[test]
fn written_text_that_looks_like_a_generated_name_is_kept() {
    let content = "/** @defgroup a Mail v@2
 * @{ */
/** E */ enum e { A = '@1' /**< a */ };
/** M */
#define M \"a  v@2\"
/** @} */
";
    let adapted = read_correct(&[("include/a.h", content)]);
    assert_eq!(adapted.pages[0].title, "Mail v@2");
    let symbols = symbols(&adapted, "a");
    assert_eq!(symbols[1]["signature"], "#define M \"a  v@2\"");
    let value = &symbols[0]["children"][2]["rows"][1][1]["children"][0]["children"][0]["value"];
    assert_eq!(value, "'@1'");
}

#[test]
fn written_paragraph_sign_is_kept() {
    assert_eq!(description("A &para; b"), json!([paragraph(json!([text("A ¶ b")]))]));
}

#[test]
fn files_outside_the_docleaf_cannot_be_read_in_other_ways() {
    let secret = "#define SIZE 42\nINPUT = include\n";
    for (doxyfile, header, error) in [
        (
            "@INCLUDE = ../secret.txt",
            "",
            "error Doxyfile:1 cannot include \"../secret.txt\": the path leaves the docleaf directory",
        ),
        (
            "INPUT = include\nMACRO_EXPANSION = YES",
            "#include \"../../secret.txt\"\n/** V */ int v[SIZE];",
            "error include/a.h:2 \"../../secret.txt\" is a file outside the docleaf, it cannot be included",
        ),
        (
            "INPUT = include",
            "/** V\n * @includedoc doc.txt */ int v;",
            "error doc.txt:2 \"../secret.txt\" is a file outside the docleaf, it cannot be included",
        ),
        (
            "INPUT = include",
            "/** V\n * @verbinclude\n * ../secret.txt\n */ int v;",
            "error include/a.h:3 \"../secret.txt\" is a file outside the docleaf, it cannot be included",
        ),
        (
            "INPUT = include\nALIASES = \"same{1}=\\1\"",
            "/** V @same{@incl}ude ../secret.txt\n */ int v;",
            "error include/a.h:2 \"../secret.txt\" is a file outside the docleaf, it cannot be included",
        ),
        (
            "INPUT = include\nMACRO_EXPANSION = YES",
            "#define H \"../../secret.txt\"\n#include H\n/** V */ int v[SIZE];",
            "error include/a.h:3 \"../../secret.txt\" is a file outside the docleaf, it cannot be included",
        ),
        (
            "INPUT = include\nMACRO_EXPANSION = YES",
            "#include \"../inner.h\"\n/** V */ int v[SIZE];",
            "error inner.h:2 \"../secret.txt\" is a file outside the docleaf, it cannot be included",
        ),
    ] {
        let dir = docleaf(&[
            ("leaf/Doxyfile", doxyfile.as_bytes()),
            ("leaf/include/a.h", format!("/** @file */\n{header}\n").as_bytes()),
            ("leaf/doc.txt", b"Text.\n@verbinclude ../secret.txt\n"),
            ("leaf/inner.h", b"#define O \"../secret.txt\"\n#include O\n"),
            ("secret.txt", secret.as_bytes()),
        ]);
        let adapted = read_source(&dir.path().join("leaf"), "Doxyfile");
        assert_eq!(problems(&adapted), [error]);
        assert!(adapted.pages.is_empty() && !adapted.complete);
    }
}

#[cfg(unix)]
#[test]
fn input_file_that_links_outside_the_docleaf_is_an_error() {
    let dir = docleaf(&[
        ("leaf/Doxyfile", b"INPUT = include"),
        ("leaf/include/b.h", b"/** @file */\n"),
        ("secret.h", b"/** @file */\n/** V */ int v;\n"),
    ]);
    let leaf = dir.path().join("leaf");
    std::os::unix::fs::symlink("../../secret.h", leaf.join("include/a.h")).unwrap();
    let adapted = read_source(&leaf, "Doxyfile");
    assert_eq!(
        problems(&adapted),
        ["error Doxyfile:1 Doxygen reads include/a.h, which is outside the docleaf"]
    );
}

#[test]
fn included_files_belong_to_the_docleaf() {
    let dir = docleaf(&[
        ("docs/Doxyfile", b"@INCLUDE_PATH = cfg\n@INCLUDE = common.cfg\n"),
        ("docs/cfg/common.cfg", b"INPUT = a.h\nINCLUDE_PATH = inc"),
        ("docs/a.h", b"/** @file */\n#include <b.h>\n/** @include s.c */ int v;\n"),
        ("docs/inc/b.h", b"\n"),
        ("docs/s.c", b"int s;\n"),
    ]);
    let adapted = read_source(dir.path(), "docs/Doxyfile");
    assert_eq!(problems(&adapted), Vec::<String>::new());
    let files: Vec<_> = adapted.files.iter().map(String::as_str).collect();
    assert_eq!(
        files,
        ["docs/Doxyfile", "docs/a.h", "docs/cfg/common.cfg", "docs/inc/b.h", "docs/s.c"]
    );
}

#[test]
fn reference_to_a_repeated_typedef_is_a_link_to_its_struct() {
    let content = "/** @file */
/** S */ struct s { int a; /**< a */ };
/** T. */ typedef struct s s;
/** See ::s. */ void f(void);
";
    let adapted = read_correct(&[("include/a.h", content)]);
    let link = &symbols(&adapted, "include/a.h")[1]["children"][0]["children"][1];
    assert_eq!(link["ref"]["anchor"], "s");
}

#[test]
fn alias_in_an_included_file_cannot_include_a_file_outside_the_docleaf() {
    let dir = docleaf(&[
        ("leaf/Doxyfile", b"INPUT = include\nALIASES = \"show=@verbinclude ../secret.txt\"\n"),
        ("leaf/include/a.h", b"/** @file */\n/** V\n * @includedoc doc.txt */ int v;\n"),
        ("leaf/doc.txt", b"Text.\n@show\n"),
        ("secret.txt", b"secret\n"),
    ]);
    let adapted = read_source(&dir.path().join("leaf"), "Doxyfile");
    assert_eq!(
        problems(&adapted),
        ["error doc.txt:2 \"../secret.txt\" is a file outside the docleaf, it cannot be included"]
    );
    assert!(adapted.pages.is_empty());
}

#[test]
fn markdown_page_cannot_include_a_file_outside_the_docleaf() {
    let dir = docleaf(&[
        ("leaf/Doxyfile", b"INPUT = page.md"),
        ("leaf/page.md", b"# Page\n\n@verbinclude ../secret.txt\n"),
        ("secret.txt", b"secret\n"),
    ]);
    let adapted = read_source(&dir.path().join("leaf"), "Doxyfile");
    assert_eq!(
        problems(&adapted),
        ["error page.md:3 \"../secret.txt\" is a file outside the docleaf, it cannot be included"]
    );
    assert!(adapted.pages.is_empty());
}

#[test]
fn included_name_from_a_macro_can_be_a_file_in_the_docleaf() {
    let dir = docleaf(&[
        ("Doxyfile", b"INPUT = a.h\nMACRO_EXPANSION = YES"),
        ("a.h", b"/** @file */\n#define H \"size.txt\"\n#include H\n#include MISSING\n/** V */ int v[SIZE];\n"),
        ("size.txt", b"#define SIZE 42\n"),
    ]);
    let adapted = read_source(dir.path(), "Doxyfile");
    assert_eq!(problems(&adapted), Vec::<String>::new());
    assert_eq!(signatures(&adapted, "a.h")[1], "int v[42]");
    assert!(adapted.files.contains("size.txt"));
}

const RADIO: &str = "/** @defgroup radio Radio
 * @{ */
/** Sends. */ int radio_send(int size);
/** Status. */ typedef enum { RADIO_OK, /**< Good. */ RADIO_BUSY } radio_status_t;
/** Config. */ typedef struct radio_config { int channel; /**< Channel. */ } radio_config_t;
/** Largest. */
#define RADIO_MAX(a) (a)
/** @} */
/** @page setup Set up
 * @section wires Wires
 * Text. @anchor spot More. */
/** @mainpage Main */
";

const CLOCK: &str = "/** @file */
/** Starts. */ void clock_start(void);
/** Limits. */ enum { CLOCK_MIN, /**< Min. */ CLOCK_MAX };
/** Stat. */ struct clock_stat { int a; /**< a */ };
/** Stat. */ int clock_stat(void);
";

fn tag_file(sources: &[Source]) -> (String, Vec<u8>) {
    let dir = docleaf(&[
        ("mg24/Doxyfile", DOXYFILE.as_bytes()),
        ("mg24/include/radio.h", RADIO.as_bytes()),
        ("mg24/include/clock.h", CLOCK.as_bytes()),
    ]);
    let adapted = read_first("api", dir.path(), sources);
    assert_eq!(problems(&adapted), Vec::<String>::new());
    let [tag] = &adapted.assets[..] else { panic!("{:?}", adapted.assets) };
    (tag.path.clone(), tag.contents.clone())
}

fn api_tag() -> Vec<u8> {
    let (path, contents) = tag_file(&[doxygen("mg24/Doxyfile", None)]);
    assert_eq!(path, "mg24/Doxyfile.tag");
    contents
}

fn read_with_tag(tag: &[u8], header: &str) -> Adapted {
    let dir = docleaf(&[
        ("docs/Doxyfile", b"INPUT = a.h\nTAGFILES = \"../tags/api.tag=../html\"\n"),
        ("docs/a.h", header.as_bytes()),
        ("tags/api.tag", tag),
    ]);
    read_first("app", dir.path(), &[doxygen("docs/Doxyfile", None)])
}

fn link_targets(adapted: &Adapted) -> Vec<(String, String)> {
    fn collect(value: &Value, found: &mut Vec<(String, String)>) {
        if value["type"] == "link" {
            let target: suds_model::Ref = serde_json::from_value(value["ref"].clone()).unwrap();
            let shown = value["children"][0]["value"].as_str().unwrap_or_default();
            found.push((shown.to_owned(), target.to_string()));
        }
        match value {
            Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
            Value::Object(fields) => fields.values().for_each(|field| collect(field, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    collect(&serde_json::to_value(&adapted.pages).unwrap(), &mut found);
    found
}

#[track_caller]
fn assert_targets(adapted: &Adapted, expected: &[(&str, &str)]) {
    assert_eq!(problems(adapted), Vec::<String>::new());
    let found = link_targets(adapted);
    let found: Vec<_> = found.iter().map(|(text, to)| (text.as_str(), to.as_str())).collect();
    assert_eq!(found, expected);
}

#[test]
fn references_through_a_tag_file_open_the_other_docleaf() {
    let header = "/** @file */
/** @ref radio_send, @ref RADIO_MAX, @ref radio_status_t, @ref RADIO_BUSY,
 * @ref radio_config, @ref radio_config::channel, @ref radio_config_t, @ref clock_start,
 * @ref CLOCK_MAX, @ref radio \"the group\", @ref setup, @ref wires, @ref spot, @ref clock.h.
 * @see radio_send() */
void f(void);
";
    let adapted = read_with_tag(&api_tag(), header);
    assert_targets(
        &adapted,
        &[
            ("radio_send", "sym://api/radio_send"),
            ("RADIO_MAX", "sym://api/RADIO_MAX"),
            ("radio_status_t", "sym://api/radio_status_t"),
            ("RADIO_BUSY", "sym://api/radio_status_t"),
            ("radio_config", "sym://api/radio_config"),
            ("radio_config::channel", "sym://api/radio_config"),
            ("radio_config_t", "sym://api/radio_config_t"),
            ("clock_start", "sym://api/clock_start"),
            ("CLOCK_MAX", "sym://api/CLOCK_MIN"),
            ("the group", "leaf://api/radio"),
            ("Set up", "leaf://api/setup"),
            ("Wires", "leaf://api/setup#wires"),
            ("spot", "leaf://api/setup#wires"),
            ("clock.h", "leaf://api/include/clock.h"),
            ("radio_send()", "sym://api/radio_send"),
        ],
    );
    let files: Vec<_> = adapted.files.iter().map(String::as_str).collect();
    assert_eq!(files, ["docs/Doxyfile", "docs/a.h", "tags/api.tag"]);
}

#[test]
fn references_through_a_tag_file_keep_the_chip() {
    let header = "/** @file */\n/** @ref radio_send @ref setup */ void f(void);\n";
    let chip = |chip| doxygen("mg24/Doxyfile", Some(chip));
    let (path, tag) = tag_file(&[chip("efr32mg24"), chip("efr32mg26")]);
    assert_eq!(path, "mg24/Doxyfile.efr32mg24.tag");
    assert_targets(
        &read_with_tag(&tag, header),
        &[
            ("radio_send", "sym://api/radio_send?chip=efr32mg24"),
            ("Set up", "leaf://api/efr32mg24/setup"),
        ],
    );
}

#[test]
fn reference_to_a_symbol_that_another_source_may_have_opens_the_exact_one() {
    let header = "/** @file */\n/** @ref radio_send */ void f(void);\n";
    let (first, chip) = (doxygen("mg24/Doxyfile", None), Some("efr32mg24"));
    let with_chip = doxygen("mg24/Doxyfile", chip);
    for sources in [
        [first.clone(), doxygen("b/Doxyfile", None)],
        [first, doxygen("b/Doxyfile", chip)],
        [with_chip, doxygen("b/Doxyfile", chip)],
    ] {
        let (_, tag) = tag_file(&sources);
        let adapted = read_with_tag(&tag, header);
        assert_targets(&adapted, &[("radio_send", "leaf://api/radio#radio_send")]);
    }
}

#[test]
fn tag_file_has_the_directory_of_each_header() {
    let dir = docleaf(&[
        ("api/Doxyfile", b"INPUT = include ../api-common"),
        ("api/include/a.h", b"/** @file */\n/** a */ void a(void);\n"),
        ("api-common/b.h", b"/** @file */\n/** b */ void b(void);\n"),
    ]);
    let adapted = read_source(dir.path(), "api/Doxyfile");
    let tag = str::from_utf8(&adapted.assets[0].contents).unwrap();
    let paths: Vec<_> = tag.lines().filter(|line| line.starts_with("<path>")).collect();
    assert_eq!(paths, ["<path>api-common/</path>", "<path>include/</path>"]);
}

#[test]
fn internal_link_in_a_title_is_an_error() {
    let header = "/** @file */
/** @defgroup a See [x](leaf:boot)
 * @{ */
/** @name Part [y](leaf:other)
 * @{ */
/** f */ void f(void);
/** @} */
/** @} */
/** @page p About [z](sym:g)
 * Text. */
";
    assert_eq!(
        problems(&read(&[("include/a.h", header)])),
        [
            "error include/a.h:2 \"leaf:boot\": write leaf:// with two slashes",
            "error include/a.h:2 \"leaf:other\": write leaf:// with two slashes",
            "error include/a.h:9 \"sym:g\": write sym:// with two slashes",
        ]
    );
}

#[test]
fn reference_to_a_name_that_two_symbols_have_opens_the_exact_one() {
    let header = "/** @file */\n/** @ref clock_stat() */ void f(void);\n";
    let adapted = read_with_tag(&api_tag(), header);
    assert_targets(&adapted, &[("clock_stat()", "leaf://api/include/clock.h#clock_stat-1")]);
}

#[test]
fn names_in_the_docleaf_come_before_names_in_a_tag_file() {
    let header = "/** @file */
/** @ref radio_send @ref radio_status_t @ref radio_config @ref radio @ref setup @ref wires
 * @ref index @ref RADIO_MAX */ void f(void);
/** Mine. */ int radio_send(int size);
/** Mine. */ typedef int radio_status_t;
/** Mine. */ struct radio_config { int mine; /**< Mine. */ };
/** Mine. */
#define RADIO_MAX 1
/** @defgroup radio My radio
 * Text.
 * @{ */
/** Mine. */ void radio_mine(void);
/** @} */
/** @page setup My setup
 * @section wires My wires
 * Text. */
/** @mainpage My main */
";
    let with_tag = read_with_tag(&api_tag(), header);
    assert_eq!(problems(&with_tag), Vec::<String>::new());
    let dir = docleaf(&[("docs/Doxyfile", b"INPUT = a.h"), ("docs/a.h", header.as_bytes())]);
    let without_tag = read_first("app", dir.path(), &[doxygen("docs/Doxyfile", None)]);
    assert_eq!(link_targets(&without_tag).len(), 8);
    assert_eq!((with_tag.pages, with_tag.nav), (without_tag.pages, without_tag.nav));
}

#[test]
fn symbols_added_to_a_group_from_a_tag_file_are_shown() {
    let header =
        "/** @addtogroup radio\n * @{ */\n/** More. */ void radio_more(void);\n/** @} */\n";
    let adapted = read_with_tag(&api_tag(), header);
    assert_eq!(problems(&adapted), Vec::<String>::new());
    assert_eq!(signatures(&adapted, "radio"), ["void radio_more(void)"]);
}

#[test]
fn name_that_is_not_in_the_tag_file_is_an_error() {
    let header = "/** @file */\n/** @ref radio_sned */ void f(void);\n";
    assert_eq!(
        problems(&read_with_tag(&api_tag(), header)),
        ["error docs/a.h:2 unable to resolve reference to 'radio_sned' for \\ref command"]
    );
}

#[test]
fn tag_file_that_cannot_be_used_is_an_error() {
    let foreign = "<?xml version='1.0'?><tagfile doxygen_version=\"1.17.0\"><compound kind=\"page\"><name>p</name><filename>p.html</filename></compound></tagfile>";
    let bad_id = "<tagfile docleaf=\"Bad\"/>";
    let dir = docleaf(&[
        ("leaf/include/a.h", b"/** @file */\n/** f */ void f(void);\n"),
        ("leaf/foreign.tag", foreign.as_bytes()),
        ("leaf/bad-id.tag", bad_id.as_bytes()),
        ("leaf/text.tag", b"not XML"),
        ("api.tag", &api_tag()),
    ]);
    let root = dir.path().join("leaf");
    for (written, reason) in [
        ("Foreign.tag", "\"Foreign.tag\": the file does not exist"),
        ("missing.tag=x", "\"missing.tag\": the file does not exist"),
        ("../api.tag", "\"../api.tag\": the path leaves the docleaf directory"),
        ("/api.tag", "\"/api.tag\": the path leaves the docleaf directory"),
        ("foreign.tag", "\"foreign.tag\": it was not made by docs build"),
        ("bad-id.tag", "\"bad-id.tag\": it was not made by docs build"),
        ("text.tag", "\"text.tag\": it was not made by docs build"),
    ] {
        fs::write(root.join("Doxyfile"), format!("{DOXYFILE}TAGFILES = {written}\n")).unwrap();
        let adapted = read_source(&root, "Doxyfile");
        assert_eq!(
            problems(&adapted),
            [format!("error Doxyfile:1 cannot read the tag file {reason}")]
        );
        assert!(!adapted.complete);
    }
}

#[test]
fn internal_links_are_read_everywhere_in_a_comment() {
    let adapted = read_correct(&[(
        "include/a.h",
        "/** @file */
/** [a](leaf://o/a)
@note [b](leaf://o/b) @leaf{o/c,c}

@return [d](sym://o/d) @space{z/o/e,e}

- [f](space://z)
- @leaf{o/g,g}

| A | B |
|---|---|
| [h](leaf://o/h) | @space{z,i} |

@see [j](leaf://o/j), @leaf{o/k,k} */
int f(void);
",
    )]);
    assert_targets(
        &adapted,
        &[
            ("a", "leaf://o/a"),
            ("b", "leaf://o/b"),
            ("c", "leaf://o/c"),
            ("d", "sym://o/d"),
            ("e", "space://z/o/e"),
            ("f", "space://z"),
            ("g", "leaf://o/g"),
            ("h", "leaf://o/h"),
            ("i", "space://z"),
            ("j", "leaf://o/j"),
            ("k", "leaf://o/k"),
        ],
    );
}

#[test]
fn internal_link_that_doxygen_leaves_as_text_is_an_error() {
    let message = |scheme: &str, address: &str| {
        format!("error include/a.h:5 {address:?}: write {scheme}:// with two slashes")
    };
    for (written, error) in [
        ("[x](leaf:boot)", message("leaf", "leaf:boot")),
        ("- a [x](leaf:boot)", message("leaf", "leaf:boot")),
        ("[`x`](space:zigbee)", message("space", "space:zigbee")),
        ("[x](sym:g)", message("sym", "sym:g")),
        ("[x](leaf:boot/page)", message("leaf", "leaf:boot/page")),
        (
            "[](leaf://boot)",
            "error include/a.h:5 Doxygen does not read \"leaf://boot\" as a link".to_owned(),
        ),
    ] {
        assert_eq!(description_problems(written).1, [error], "{written}");
    }
    assert_eq!(description_problems("`[x](leaf:boot)` and leaf:boot").1, Vec::<String>::new());
}

#[test]
fn comment_about_include_is_not_an_include() {
    let dir = docleaf(&[
        ("one/leaf/Doxyfile", b"INPUT = a.h deep/er/b.h\nMACRO_EXPANSION = YES\n"),
        ("one/leaf/a.h", b"/** @file */\n/* How to use #include here. */\n/** V */ int v;\n"),
        ("one/leaf/deep/er/b.h", b"#define H \"../../size.txt\"\n#include H\n"),
        ("one/leaf/size.txt", b"#define SIZE 42\n"),
        ("size.txt", b"outside\n"),
    ]);
    let adapted = read_source(&dir.path().join("one/leaf"), "Doxyfile");
    assert_eq!(problems(&adapted), Vec::<String>::new());
    assert!(adapted.files.contains("size.txt"));
}

#[test]
fn included_file_cannot_include_a_file_outside_the_docleaf_through_a_macro() {
    let dir = docleaf(&[
        ("leaf/Doxyfile", b"INPUT = a.h\nMACRO_EXPANSION = YES\nINCLUDE_PATH = inc\n"),
        ("leaf/a.h", b"/** @file */\n#include <deep/b.h>\n/** V */ int v;\n"),
        ("leaf/inc/deep/b.h", b"#define H \"../../../size.txt\"\n\n#include H\n"),
        ("size.txt", b"outside\n"),
    ]);
    let adapted = read_source(&dir.path().join("leaf"), "Doxyfile");
    assert_eq!(
        problems(&adapted),
        [
            "error inc/deep/b.h:3 \"../../../size.txt\" is a file outside the docleaf, it cannot be included"
        ]
    );
}
