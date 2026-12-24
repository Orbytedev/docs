mod support;

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use suds_adapters::{Adapted, adapt};
use suds_model::{Id, Source, SourceKind};
use support::{docleaf, paragraph, problems, text};

const DOXYFILE: &str = "PROJECT_NAME = \"Test\"\nINPUT = include\n";

fn read_source(root: &Path, path: &str, chip: Option<&str>, prefix: Option<&str>) -> Adapted {
    let id = |id| Id::new(id).unwrap();
    let source = Source { kind: SourceKind::Doxygen, path: path.into(), chip: chip.map(id) };
    adapt(root, &id("api"), &source, prefix.map(id).as_ref())
}

fn read(files: &[(&str, &str)]) -> Adapted {
    let mut all: Vec<(&str, &[u8])> = vec![("Doxyfile", DOXYFILE.as_bytes())];
    all.extend(files.iter().map(|(path, contents)| (*path, contents.as_bytes())));
    read_source(docleaf(&all).path(), "Doxyfile", None, None)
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
    let one = read_source(dir.path(), "mg24/Doxyfile", Some("efr32mg24"), None);
    assert_eq!(page_ids(&one), ["radio"]);
    let several = read_source(dir.path(), "mg24/Doxyfile", Some("efr32mg24"), Some("efr32mg24"));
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
    let adapted = read_source(dir.path(), "my docs/Doxyfile", None, None);
    assert_eq!(problems(&adapted), Vec::<String>::new());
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
    let adapted = read_source(&dir.path().join("a b \"c\" #d"), "Doxyfile", None, None);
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
        let adapted = read_source(docleaf(&files).path(), path, None, None);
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
    let outside = read_source(&dir.path().join("leaf"), "Doxyfile", None, None);
    let shown = dir.path().canonicalize().unwrap().join("include/a.h");
    assert_eq!(
        problems(&outside),
        [format!(
            "error Doxyfile:1 Doxygen reads {}, which is outside the docleaf",
            shown.display()
        )]
    );
}
