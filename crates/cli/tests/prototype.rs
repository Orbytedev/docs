#![cfg(unix)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use support::server::{Server, command};
use support::{Checkout, files_in};

const DOCSPACES: [&str; 2] = ["zigbee", "btmesh"];

const BROKEN: [(&str, &str); 12] = [
    (
        "`./missing.md`",
        "error: page \"missing\" does not exist in leaf://broken-markdown\n  --> examples/broken/markdown/docs/index.md:3\n",
    ),
    (
        "`leaf://bootloader-guide/02-format#heeder`",
        "error: anchor \"heeder\" does not exist in leaf://bootloader-guide/02-format\n  --> examples/broken/markdown/docs/index.md:4\n  help: did you mean \"header\"?\n",
    ),
    (
        "`leaf://bootloader-gide`",
        "error: docleaf \"bootloader-gide\" is not in the docspace being read, in its uses or in a primary docspace\n  --> examples/broken/markdown/docs/index.md:5\n  help: did you mean \"bootloader-guide\"?\n",
    ),
    (
        "`space://zigbe`",
        "error: docspace \"zigbe\" does not exist\n  --> examples/broken/markdown/docs/index.md:6\n  help: did you mean \"zigbee\"?\n",
    ),
    (
        "`space://zigbee@1.0.0/bootloader-guide`",
        "error: docspace \"zigbee\" has no version 1.0.0\n  --> examples/broken/markdown/docs/index.md:7\n  help: it has 9.1.0\n",
    ),
    (
        "`sym://zigbee-api/example_network_strat`",
        "error: symbol \"example_network_strat\" does not exist in leaf://zigbee-api\n  --> examples/broken/markdown/docs/index.md:8\n  help: did you mean \"example_network_start\"?\n",
    ),
    (
        "`leaf:bootloader-guide`",
        "error: \"leaf:bootloader-guide\": write leaf:// with two slashes\n  --> examples/broken/markdown/docs/index.md:9\n",
    ),
    (
        "`https://docs.silabs.com/…` viết cứng",
        "warning: the link always opens docs.silabs.com, whatever docspace is being read\n  --> examples/broken/markdown/docs/index.md:10\n  help: use leaf://bootloader-guide/02-format\n",
    ),
    (
        "`@ref example_missing`",
        "error: unable to resolve reference to 'example_missing' for \\ref command\n  --> examples/broken/doxygen/broken.h:3\n",
    ),
    (
        "`leaf://bootloader-guide/09-missing`",
        "error: page \"09-missing\" does not exist in leaf://bootloader-guide\n  --> examples/broken/doxygen/broken.h:4\n",
    ),
    (
        "`keyref=\"missing-key\"`",
        "error: key \"missing-key\" is not defined\n  --> examples/broken/dita/broken.dita:6\n  help: define it in the map, such as <keydef keys=\"missing-key\" href=\"leaf://...\" scope=\"external\" format=\"html\"/>\n",
    ),
    (
        "`leaf://bootloader-guide/09-missing`",
        "error: page \"09-missing\" does not exist in leaf://bootloader-guide\n  --> examples/broken/dita/broken.dita:6\n",
    ),
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn checkout_of(examples: &[&str]) -> Checkout {
    let checkout = Checkout::without_git(&[]);
    for directory in examples {
        for (path, contents) in files_in(&repository().join("examples").join(directory)) {
            checkout.write(&format!("{directory}/{path}"), str::from_utf8(&contents).unwrap());
        }
    }
    checkout
}

fn serve_examples() -> (Checkout, Server) {
    let checkout = checkout_of(&["docleafs", "docspaces"]);
    let server = Server::start(command(&checkout.path(), &["--port", "0"]));
    (checkout, server)
}

fn body(response: &str) -> &str {
    response.split_once("\r\n\r\n").unwrap().1
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    text.split_once(start).unwrap().1.split_once(end).unwrap().0
}

fn values<'a>(html: &'a str, attribute: &str) -> Vec<&'a str> {
    let marker = format!(" {attribute}=\"");
    html.split(&marker).skip(1).map(|rest| rest.split('"').next().unwrap()).collect()
}

fn article_links(server: &Server, path: &str) -> Vec<String> {
    let page = server.page(path);
    values(between(&page, "<article>", "</article>"), "href")
        .into_iter()
        .filter(|link| !link.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_shared_docleaf_opens_from_the_menu_of_both_docspaces() {
    let (_checkout, server) = serve_examples();
    for docspace in DOCSPACES {
        let home = server.page(&format!("/{docspace}/latest/"));
        let menu = between(&home, "<nav class=\"menu\"", "</nav>");
        let entry = format!("/{docspace}/latest/bootloader-guide/");
        assert!(values(menu, "href").contains(&entry.as_str()), "{menu}");
        let page = server.page(&entry);
        assert!(page.contains("<h1 id=\"overview\">Overview"), "{page}");
        assert!(page.contains(&format!("<a class=\"space\" href=\"/{docspace}/latest/\">")));
    }
    server.stop();
}

#[test]
fn links_in_the_shared_docleaf_follow_the_docspace_being_read() {
    let (_checkout, server) = serve_examples();
    let overview = |docspace| {
        article_links(&server, &format!("/{docspace}/latest/bootloader-guide/01-overview"))
    };
    let back = |docspace| {
        article_links(&server, &format!("/{docspace}/latest/bootloader-guide/02-format"))
    };

    assert_eq!(
        overview("zigbee"),
        [
            "/zigbee/latest/bootloader-guide/02-format#header",
            "/zigbee/latest/bootloader-guide/02-format",
            "/btmesh/12.0.0/mesh-guide/networks",
            "/zigbee/latest/",
            "/btmesh/12.0.0/mesh-guide/networks",
            "/zigbee/latest/zigbee-api/network#example_network_start",
        ]
    );
    assert_eq!(
        overview("btmesh"),
        [
            "/btmesh/latest/bootloader-guide/02-format#header",
            "/btmesh/latest/bootloader-guide/02-format",
            "/btmesh/latest/mesh-guide/networks",
            "/zigbee/9.1.0/",
            "/btmesh/12.0.0/mesh-guide/networks",
            "/zigbee/9.1.0/zigbee-api/network#example_network_start",
        ]
    );
    for docspace in DOCSPACES {
        assert_eq!(back(docspace), [format!("/{docspace}/latest/bootloader-guide/01-overview")]);
    }
    server.stop();
}

#[test]
fn every_internal_link_of_both_docspaces_opens_a_page_and_an_anchor() {
    let (_checkout, server) = serve_examples();
    let mut waiting: Vec<String> =
        DOCSPACES.iter().map(|docspace| format!("/{docspace}/latest/")).collect();
    let mut pages: BTreeMap<String, String> = BTreeMap::new();
    let mut fragments = BTreeSet::new();
    while let Some(path) = waiting.pop() {
        if pages.contains_key(&path) {
            continue;
        }
        let response = server.page(&path);
        let text = body(&response).to_owned();
        if response.contains("content-type: text/html") {
            assert!(!text.contains("broken-link"), "{path}: {text}");
            for link in [values(&text, "href"), values(&text, "src")].concat() {
                let (target, fragment) = link.split_once('#').unwrap_or((link, ""));
                let target = if target.is_empty() { &path } else { target };
                assert!(target.starts_with('/'), "{path}: {link}");
                if !fragment.is_empty() {
                    fragments.insert((target.to_owned(), fragment.to_owned(), path.clone()));
                }
                waiting.push(target.to_owned());
            }
        }
        pages.insert(path, text);
    }

    for (target, fragment, from) in &fragments {
        let anchor = format!(" id=\"{fragment}\"");
        assert!(pages[target].contains(&anchor), "{from}: {target}#{fragment}");
    }
    for page in [
        "/zigbee/latest/bootloader-guide/01-overview",
        "/zigbee/latest/bootloader-guide/02-format",
        "/zigbee/latest/zigbee-api/network",
        "/btmesh/latest/mesh-guide/networks",
        "/btmesh/latest/bootloader-guide/01-overview",
        "/btmesh/latest/bootloader-guide/02-format",
    ] {
        assert!(pages.contains_key(page), "{page} was not reached: {:?}", pages.keys());
    }
    let stopped = server.stop();
    assert_eq!((stopped.code, stopped.stderr.as_str()), (Some(0), ""));
}

#[test]
fn every_example_docleaf_builds_to_the_same_bytes_in_two_directories() {
    let build = || {
        let examples = repository().join("examples/docleafs");
        let checkout = checkout_of(&["docleafs"]);
        checkout.git(&["init", "--quiet"]);
        checkout.git(&["remote", "add", "origin", support::REMOTE]);
        checkout.commit();
        let mut built = 0;
        for entry in fs::read_dir(examples).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let run = checkout.docs(&["build", &format!("docleafs/{name}"), "--out", "../out"]);
            assert_eq!((run.code, run.stderr.as_str()), (Some(0), ""), "{name}");
            built += 1;
        }
        assert!(built >= 3, "built only {built} docleafs");
        files_in(&checkout.path().join("../out"))
    };
    let (first, second) = (build(), build());
    assert_eq!(first.keys().collect::<Vec<_>>(), second.keys().collect::<Vec<_>>());
    for (name, contents) in &first {
        assert!(contents == &second[name], "{name} is not the same in both builds");
    }
}

#[test]
fn check_reports_every_broken_link_in_the_table_of_the_examples() {
    let readme = fs::read_to_string(repository().join("examples/README.md")).unwrap();
    let table: Vec<_> = readme
        .lines()
        .filter(|line| {
            ["| Markdown |", "| Doxygen |", "| DITA |"].iter().any(|row| line.starts_with(row))
        })
        .map(|line| line.split('|').nth(2).unwrap().trim())
        .collect();
    assert_eq!(table, BROKEN.map(|(link, _)| link));

    let output = Command::new(env!("CARGO_BIN_EXE_docs"))
        .args(["check", "examples/broken", "--root", "examples"])
        .current_dir(repository())
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    for (link, problem) in BROKEN {
        assert!(stderr.contains(problem), "{link} is not reported: {stderr}");
    }
    let expected: usize = BROKEN.iter().map(|(_, problem)| problem.len()).sum();
    assert_eq!(stderr.len(), expected, "{stderr}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Checked 3 docleafs: 11 errors, 1 warning\n"
    );
    assert_eq!(output.status.code(), Some(1));
}
