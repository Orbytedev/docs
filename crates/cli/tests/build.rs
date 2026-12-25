mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::{Checkout, REMOTE, Run, config, files_in, json, markdown_config};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn example() -> Checkout {
    example_docleaf("bootloader-guide")
}

fn example_docleaf(id: &str) -> Checkout {
    let files = files_in(&repo_root().join("examples/docleafs").join(id));
    let files: Vec<_> = files
        .iter()
        .map(|(path, contents)| (path.as_str(), str::from_utf8(contents).unwrap()))
        .collect();
    Checkout::new(&files)
}

fn build_example(checkout: &Checkout) -> BTreeMap<String, Vec<u8>> {
    let run = checkout.build();
    assert_eq!((run.code, run.stderr.as_str()), (Some(0), ""));
    files_in(&checkout.path().join("dist/bootloader-guide/0.2"))
}

fn two_chips() -> Checkout {
    Checkout::new(&[
        (
            "docleaf.yaml",
            &config(
                "sources:\n  - { type: markdown, path: mg24, chip: efr32mg24 }\n  - { type: markdown, path: mg26, chip: efr32mg26 }\naliases: { network: efr32mg24/network }\n",
            ),
        ),
        ("mg24/network.md", "# Network 24\n\n[Radio](radio.md#set-up)\n\n![](a.png)\n"),
        ("mg24/radio.md", "# Radio 24\n\n## Set up\n"),
        ("mg24/a.png", "png"),
        ("mg26/network.md", "# Network 26\n\n[Radio](radio.md)\n"),
        ("mg26/radio.md", "# Radio 26\n"),
    ])
}

#[test]
fn building_in_two_directories_gives_identical_packages() {
    let (first, second) = (example(), example());
    second.git(&["remote", "set-url", "origin", "git@github.com:example/docs.git"]);
    let package = build_example(&first);
    assert_eq!(
        package.keys().collect::<Vec<_>>(),
        [
            "html/01-overview.html",
            "html/02-format.html",
            "links.json",
            "manifest.json",
            "md/01-overview.md",
            "md/02-format.md",
            "nav.json",
            "pages/01-overview.json",
            "pages/02-format.json",
            "symbols.json",
            "xref.json"
        ]
    );
    assert_eq!(package, build_example(&second));
    assert_eq!(package, build_example(&first));
}

#[test]
fn every_page_is_rendered_with_links_that_are_not_resolved() {
    let package = two_chips().build_package();
    let text = |name: &str| str::from_utf8(&package[name]).unwrap();
    let html = text("html/efr32mg24/network.html");
    assert!(
        html.contains("<a data-ref=\"leaf://guide/efr32mg24/radio#set-up\">Radio</a>"),
        "{html}"
    );
    assert!(html.contains("<img data-asset=\"mg24/a.png\" alt=\"\">"), "{html}");
    assert_eq!(
        text("md/efr32mg24/network.md"),
        "# Network 24\n\n[Radio](leaf://guide/efr32mg24/radio#set-up)\n\n![](../../assets/mg24/a.png)\n"
    );
    assert!(package.contains_key("html/efr32mg26/radio.html"));
    assert!(package.contains_key("md/efr32mg26/radio.md"));
}

fn build_api(checkout: &Checkout) -> BTreeMap<String, Vec<u8>> {
    let run = checkout.build();
    assert_eq!((run.code, run.stderr.as_str()), (Some(0), ""));
    files_in(&checkout.path().join("dist/zigbee-api/9.1.0"))
}

#[test]
fn api_example_has_its_symbols() {
    let package = build_api(&example_docleaf("zigbee-api"));
    let symbol = |name: &str, kind: &str, signature: &str| {
        json!({
            "name": name, "kind": kind, "signature": signature, "page": "network", "anchor": name
        })
    };
    let symbols = [
        symbol("example_status_t", "enum", "enum example_status_t"),
        symbol(
            "example_network_start",
            "function",
            "example_status_t example_network_start(int channel)",
        ),
        symbol("example_network_stop", "function", "void example_network_stop(void)"),
    ];
    assert_eq!(json(&package, "symbols.json")["symbols"], json!(symbols));
    let names: Vec<_> = json(&package, "xref.json")["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .map(|symbol| symbol["name"].clone())
        .collect();
    assert_eq!(names, ["example_status_t", "example_network_start", "example_network_stop"]);
    let version = Command::new("doxygen").arg("--version").output().unwrap().stdout;
    let version = String::from_utf8(version).unwrap();
    assert_eq!(
        json(&package, "manifest.json")["tools"],
        json!({
            "docs": env!("CARGO_PKG_VERSION"),
            "doxygen": version.split_whitespace().next().unwrap(),
        })
    );
}

#[test]
fn building_an_api_in_two_directories_gives_identical_packages() {
    let (first, second) = (example_docleaf("zigbee-api"), example_docleaf("zigbee-api"));
    let package = build_api(&first);
    assert_eq!(package, build_api(&second));
    let first = first.path().canonicalize().unwrap();
    for (name, contents) in &package {
        let text = String::from_utf8_lossy(contents);
        assert!(!text.contains(first.to_str().unwrap()), "{name}");
    }
}

#[test]
fn api_package_has_a_tag_file_that_other_docleafs_can_use() {
    let package = build_api(&example_docleaf("zigbee-api"));
    let tag = str::from_utf8(&package["assets/Doxyfile.tag"]).unwrap();
    assert!(json(&package, "manifest.json")["files"]["assets/Doxyfile.tag"].is_string());

    let example = |path: &str| {
        fs::read_to_string(repo_root().join("examples/docleafs/zigbee-api").join(path)).unwrap()
    };
    let docleaf =
        config("primary_docspace: zigbee\nsources: [{ type: doxygen, path: Doxyfile }]\n");
    let docspace = "schema: 1\nid: zigbee\nversion: 9.1.0\nowner: team-zigbee\nnav:\n  - { leaf: zigbee-api, version: 9.1.0 }\n  - { leaf: guide, version: '1.0' }\n";
    let header = example("include/example_network.h");
    let check = |header: &str| {
        let checkout = Checkout::without_git(&[
            ("zigbee/docspace.yaml", docspace),
            ("api/docleaf.yaml", &example("docleaf.yaml")),
            ("api/Doxyfile", &example("Doxyfile")),
            ("api/include/example_network.h", header),
            ("app/docleaf.yaml", &docleaf),
            ("app/Doxyfile", "INPUT = app.h\nTAGFILES = zigbee-api.tag\n"),
            ("app/zigbee-api.tag", tag),
            (
                "app/app.h",
                "/** @file */\n/** Calls @ref example_network_start. */\nvoid app_start(void);\n",
            ),
        ]);
        let run = checkout.docs(&["check", "app"]);
        (run.stderr, run.code)
    };
    assert_eq!(check(&header), (String::new(), Some(0)));
    let (errors, code) = check(&header.replace("example_network_start", "example_network_begin"));
    assert_eq!(code, Some(1));
    assert!(
        errors.starts_with("error: symbol \"example_network_start\" does not exist in leaf://zigbee-api\n  --> app/app.h:3\n"),
        "{errors}"
    );
}

#[test]
fn missing_doxygen_is_an_error_that_says_how_to_install_it() {
    let checkout = example_docleaf("zigbee-api");
    let run = checkout.docs_with_path(&["check", "."], "");
    assert_eq!(run.code, Some(1));
    let error = "error: Doxygen is not installed\n  --> Doxyfile:1\n  help: install it from https://www.doxygen.nl/download.html and make sure doxygen is on PATH\n";
    assert!(run.stderr.contains(error), "{}", run.stderr);
}

fn build_guide(checkout: &Checkout) -> BTreeMap<String, Vec<u8>> {
    let run = checkout.build();
    assert_eq!((run.code, run.stderr.as_str()), (Some(0), ""));
    files_in(&checkout.path().join("dist/mesh-guide/12.0.0"))
}

#[test]
fn building_a_dita_guide_in_two_directories_gives_identical_packages() {
    let (first, second) = (example_docleaf("mesh-guide"), example_docleaf("mesh-guide"));
    let package = build_guide(&first);
    assert_eq!(package, build_guide(&second));
    let first = first.path().canonicalize().unwrap();
    for (name, contents) in &package {
        let text = String::from_utf8_lossy(contents);
        assert!(!text.contains(first.to_str().unwrap()), "{name}");
    }
    let targets: Vec<_> = json(&package, "links.json")["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| link["ref"].clone())
        .collect();
    assert_eq!(
        targets,
        [
            json!({ "kind": "leaf", "leaf": "bootloader-guide", "page": "01-overview" }),
            json!({ "kind": "leaf", "leaf": "bootloader-guide", "page": "02-format" }),
            json!({ "kind": "space", "space": "zigbee", "leaf": "zigbee-api" }),
        ]
    );
    assert!(json(&package, "manifest.json")["tools"]["dita-ot"].is_string());
}

#[test]
fn missing_dita_ot_is_an_error_that_says_how_to_install_it() {
    let run = example_docleaf("mesh-guide").docs_with_path(&["check", "."], "");
    assert_eq!(run.code, Some(1));
    let error = "error: DITA-OT is not installed\n  --> mesh-guide.ditamap:1\n  help: install it from https://www.dita-ot.org/download and make sure dita is on PATH\n";
    assert!(run.stderr.contains(error), "{}", run.stderr);
}

#[cfg(unix)]
#[test]
fn dita_ot_that_cannot_be_used_is_an_error() {
    for (script, error) in [
        (
            "echo 'DITA-OT version 4.3.5'",
            "error: DITA-OT 4.3.5 is too old\n  --> mesh-guide.ditamap:1\n  help: install DITA-OT 4.4 or newer from https://www.dita-ot.org/download\n",
        ),
        (
            "echo 'Error: JAVA_HOME is not defined correctly.'; exit 1",
            "error: DITA-OT cannot find Java\n  --> mesh-guide.ditamap:1\n  help: install Java 17 or newer, and make sure java is on PATH or set JAVA_HOME\n",
        ),
        ("exit 3", "error: DITA-OT failed: exit status: 3\n  --> mesh-guide.ditamap:1\n"),
    ] {
        let errors = check_with_changed_program("mesh-guide", "dita", script);
        assert!(errors.contains(error), "{errors}");
    }
}

#[cfg(unix)]
fn check_with_changed_program(docleaf: &str, name: &str, script: &str) -> String {
    let run = run_with_changed_program(&example_docleaf(docleaf), name, script);
    assert_eq!(run.code, Some(1));
    run.stderr
}

#[cfg(unix)]
fn run_with_changed_program(checkout: &Checkout, name: &str, script: &str) -> Run {
    let programs = tempfile::tempdir().unwrap();
    let program = programs.path().join(name);
    fs::write(&program, format!("#!/bin/sh\nPATH=${{PATH#*:}}\n{script}\n")).unwrap();
    let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(&program, executable).unwrap();
    let path = format!("{}:{}", programs.path().display(), std::env::var("PATH").unwrap());
    checkout.docs_with_path(&["check", "."], &path)
}

#[cfg(unix)]
#[test]
fn old_doxygen_is_an_error() {
    let errors = check_with_changed_program("zigbee-api", "doxygen", "echo 1.9.7");
    let error = "error: Doxygen 1.9.7 is too old\n  --> Doxyfile:1\n  help: install Doxygen 1.9.8 or newer from https://www.doxygen.nl/download.html\n";
    assert!(errors.contains(error), "{errors}");
}

#[cfg(unix)]
#[test]
fn doxygen_that_does_not_show_the_comments_it_reads_is_an_error() {
    let errors = check_with_changed_program(
        "zigbee-api",
        "doxygen",
        "doxygen \"$@\" | sed 's/^CommentCnv:/Comments:/'",
    );
    let error = "error: cannot check which files include/example_network.h includes, because this version of Doxygen does not show its comments\n  --> Doxyfile:1\n";
    assert!(errors.contains(error), "{errors}");
}

#[cfg(unix)]
#[test]
fn doxygen_that_does_not_show_the_files_it_includes_is_an_error() {
    let check = |include: &str, doxygen: &str| {
        let header = format!("/** @file */\n{include}\n/** V */ int v;\n");
        let checkout = Checkout::without_git(&[
            ("docleaf.yaml", &config("sources: [{ type: doxygen, path: Doxyfile }]\n")),
            ("Doxyfile", "INPUT = a.h\nMACRO_EXPANSION = YES\n"),
            ("a.h", &header),
            ("b.txt", "\n"),
        ]);
        let run = run_with_changed_program(&checkout, "doxygen", doxygen);
        (run.code, run.stderr)
    };
    let hides_includes = "doxygen \"$@\" | sed 's/^ *#include .*: .*//'";
    let error = "error: cannot check which file a.h:3 includes, because this version of Doxygen does not show it\n  --> Doxyfile:1\n";
    for include in ["#include H", "#include H // text"] {
        let include = format!("#define H \"b.txt\"\n{include}");
        assert_eq!(check(&include, hides_includes), (Some(1), error.to_owned()), "{include}");
    }
    for include in ["#ifdef H\n#include H\n#endif", "/*\n#include H\n*/", "/* About #include. */"] {
        let run = check(include, "doxygen \"$@\"");
        assert_eq!(run, (Some(0), String::new()), "{include}");
    }
}

#[test]
fn every_json_file_matches_its_schema() {
    let api = build_api(&example_docleaf("zigbee-api"));
    let guide = build_guide(&example_docleaf("mesh-guide"));
    for package in [build_example(&example()), two_chips().build_package(), api, guide] {
        for name in package.keys().filter(|name| name.ends_with(".json")) {
            let schema = if name.starts_with("pages/") { "page.json" } else { name };
            let schema = schema.replace(".json", ".schema.json");
            let schema = fs::read(repo_root().join("schemas").join(schema)).unwrap();
            let schema: Value = serde_json::from_slice(&schema).unwrap();
            if let Err(error) = jsonschema::validate(&schema, &json(&package, name)) {
                panic!("{name}: {error}");
            }
        }
    }
}

#[test]
fn text_files_use_line_feeds_and_end_with_one() {
    for (name, contents) in build_example(&example()) {
        assert!(contents.ends_with(b"\n"), "{name}");
        assert!(!contents.contains(&b'\r'), "{name}");
    }
}

#[test]
fn manifest_lists_the_hash_of_every_other_file() {
    let mut package = two_chips().build_package();
    let manifest = json(&package, "manifest.json");
    package.remove("manifest.json");
    assert!(package.contains_key("assets/mg24/a.png"));
    let expected: BTreeMap<_, _> = package
        .iter()
        .map(|(name, contents)| {
            let hash = Sha256::digest(contents);
            (name.clone(), hash.iter().map(|byte| format!("{byte:02x}")).collect::<String>())
        })
        .collect();
    assert_eq!(manifest["files"], json!(expected));
}

#[test]
fn manifest_describes_the_docleaf() {
    let checkout = example();
    let mut manifest = json(&build_example(&checkout), "manifest.json");
    let commit = fs::read_to_string(checkout.path().join(".git/HEAD")).unwrap();
    let commit = commit.trim().strip_prefix("ref: ").unwrap();
    let commit = fs::read_to_string(checkout.path().join(".git").join(commit)).unwrap();
    manifest.as_object_mut().unwrap().remove("files");
    assert_eq!(
        manifest,
        json!({
            "schema": 1, "id": "bootloader-guide", "version": "0.2", "title": "Bootloader guide",
            "owner": "team-bootloader", "primary_docspace": "zigbee",
            "git": { "repository": REMOTE, "commit": commit.trim() },
            "tools": { "docs": env!("CARGO_PKG_VERSION") },
        })
    );
}

#[test]
fn manifest_has_the_chip_when_every_source_has_the_same_one() {
    let sources = "sources: [{ type: markdown, path: docs, chip: efr32mg24 }]\n";
    let package =
        Checkout::new(&[("docleaf.yaml", &config(sources)), ("docs/p.md", "# P")]).build_package();
    assert_eq!(json(&package, "manifest.json")["chip"], "efr32mg24");
    assert!(package.contains_key("pages/p.json"));
}

#[test]
fn pages_of_the_same_name_for_two_chips_stay_apart() {
    let package = two_chips().build_package();
    let ids = ["efr32mg24/network", "efr32mg24/radio", "efr32mg26/network", "efr32mg26/radio"];
    for (id, title) in ids.iter().zip(["Network 24", "Radio 24", "Network 26", "Radio 26"]) {
        let page = json(&package, &format!("pages/{id}.json"));
        assert_eq!((&page["id"], &page["title"]), (&json!(id), &json!(title)));
    }
    let nav = json(&package, "nav.json");
    let nav: Vec<_> = nav["items"].as_array().unwrap().iter().map(|item| &item["page"]).collect();
    assert_eq!(nav, ids);
    let reference = |page: &str| json!({ "kind": "leaf", "leaf": "guide", "page": page });
    let mut first = reference("efr32mg24/radio");
    first["anchor"] = json!("set-up");
    assert_eq!(
        json(&package, "links.json")["links"],
        json!([
            { "page": "efr32mg24/network", "ref": first,
              "source": { "file": "mg24/network.md", "line": 3 } },
            { "page": "efr32mg26/network", "ref": reference("efr32mg26/radio"),
              "source": { "file": "mg26/network.md", "line": 3 } },
        ])
    );
    assert_eq!(json(&package, "xref.json")["pages"][0]["aliases"], json!(["network"]));
    assert_eq!(json(&package, "manifest.json").get("chip"), None);
}

#[test]
fn xref_has_pages_anchors_and_aliases() {
    let package = build_example(&example());
    assert_eq!(
        json(&package, "xref.json"),
        json!({
            "schema": 1, "id": "bootloader-guide", "version": "0.2", "symbols": [],
            "pages": [
                { "id": "01-overview", "title": "Overview", "anchors": [
                    { "id": "overview", "title": "Overview" }
                ] },
                { "id": "02-format", "title": "File format", "aliases": ["old-format"], "anchors": [
                    { "id": "file-format", "title": "File format" },
                    { "id": "header", "title": "Header", "aliases": ["head"] }
                ] },
            ],
        })
    );
}

fn failure(checkout: &Checkout) -> String {
    let run = checkout.build();
    assert_eq!((run.code, run.stdout.as_str()), (Some(1), ""), "{}", run.stderr);
    let dist = checkout.path().join("dist");
    if dist.exists() {
        assert_eq!(files_in(&dist), BTreeMap::new());
        let left: Vec<_> = fs::read_dir(&dist).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert!(left.iter().all(|name| name == "guide"), "{left:?}");
    }
    run.stderr
}

#[test]
fn page_in_two_sources_is_an_error() {
    let sources = "sources: [{ type: markdown, path: a }, { type: markdown, path: b }]\n";
    let same =
        Checkout::new(&[("docleaf.yaml", &config(sources)), ("a/p.md", "# P"), ("b/p.md", "# P")]);
    assert_eq!(
        failure(&same),
        "error: page \"p\" is in two sources: a and b\n  --> docleaf.yaml\n  help: rename one of the pages, or give the sources different chips\n"
    );
}

#[test]
fn every_problem_is_reported_and_nothing_is_written() {
    let checkout = Checkout::new(&[
        ("docleaf.yaml", &(markdown_config() + "aliases: { old: missing }\n")),
        ("docs/a.md", "# A\n\n3. x\n\n[x](leaf:b)\n"),
        ("docs/b.md", "text"),
    ]);
    assert_eq!(
        failure(&checkout),
        "warning: the list starts at 3 but is shown from 1\n  --> docs/a.md:3\n\
         error: \"leaf:b\": write leaf:// with two slashes\n  --> docs/a.md:5\n\
         error: the page has no title\n  --> docs/b.md:1\n  help: start the page with a level 1 heading: # Title\n\
         error: alias old points to missing, which does not exist\n  --> docleaf.yaml\n"
    );
}

#[test]
fn failure_while_writing_leaves_nothing_behind() {
    let checkout = Checkout::new(&[
        ("docleaf.yaml", &markdown_config()),
        ("docs/a.md", "# A"),
        ("docs/a.json/b.md", "# B"),
    ]);
    assert!(failure(&checkout).starts_with("error: cannot write pages/a.json/b.json: "));
}

#[test]
fn wrong_docleaf_yaml_is_an_error() {
    let missing = Checkout::new(&[("other.txt", "")]);
    assert!(failure(&missing).starts_with("error: cannot read docleaf.yaml: "));
    let unknown = Checkout::new(&[("docleaf.yaml", &(markdown_config() + "extra: 1\n"))]);
    let message = failure(&unknown);
    assert!(message.starts_with("error: ") && message.contains("extra"), "{message}");
    let empty = Checkout::new(&[("docleaf.yaml", &config("sources: []\n"))]);
    assert_eq!(failure(&empty), "error: the docleaf has no sources\n  --> docleaf.yaml\n");
}

#[test]
fn docleaf_outside_git_is_an_error() {
    let files = [("docleaf.yaml", &*markdown_config()), ("docs/p.md", "# P")];
    let checkout = Checkout::without_git(&files);
    assert!(failure(&checkout).starts_with("error: the docleaf is not in a git repository: "));
    checkout.git(&["init", "--quiet"]);
    assert!(failure(&checkout).starts_with("error: the git repository has no commits\n"));
    checkout.commit();
    assert!(failure(&checkout).starts_with("error: the git repository has no remote \"origin\"\n"));
    checkout.git(&["remote", "add", "origin", "/home/me/token"]);
    assert_eq!(
        failure(&checkout),
        "error: the git remote \"origin\" is not the address of a server\n  help: the package records where its source is, use an https:// or ssh address, and write / in a password as %2F and @ as %40\n"
    );
}

#[test]
fn credentials_in_the_remote_are_not_written_or_shown() {
    let checkout = Checkout::new(&[("docleaf.yaml", &markdown_config()), ("docs/p.md", "# P")]);
    checkout.git(&["remote", "set-url", "origin", "https://me:s3cret@github.com/example/docs"]);
    let package = checkout.build_package();
    assert_eq!(json(&package, "manifest.json")["git"]["repository"], REMOTE);
}

#[test]
fn uncommitted_changes_are_a_warning() {
    let checkout = Checkout::new(&[
        ("leaf/docleaf.yaml", &markdown_config()),
        ("leaf/docs/p.md", "# P"),
        ("other.txt", ""),
    ]);
    let build = || {
        let run = checkout.docs(&["build", "leaf", "--out", "leaf/out"]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        run.stderr
    };
    assert_eq!(build(), "");
    checkout.write("other.txt", "changed");
    assert_eq!(build(), "", "the package itself and files outside the docleaf do not count");
    checkout.write("leaf/docs/new.md", "# New");
    let warning = "warning: the docleaf has changes that are not committed\n  help: docs publish will refuse this package\n";
    assert_eq!(build(), warning);
    checkout.commit();
    checkout.write("leaf/docs/p.md", "# Changed");
    assert_eq!(build(), warning);
}

#[test]
fn packages_of_other_versions_are_not_uncommitted_changes() {
    for out in ["dist", ".", "docs"] {
        let checkout = Checkout::new(&[("docleaf.yaml", &markdown_config()), ("docs/p.md", "# P")]);
        let build = || {
            let run = checkout.docs(&["build", ".", "--out", out]);
            assert_eq!(run.code, Some(0), "{}", run.stderr);
            run.stderr
        };
        assert_eq!(build(), "", "{out}");
        checkout.write("docleaf.yaml", &markdown_config().replace("1.0", "1.1"));
        checkout.git(&["commit", "--quiet", "--all", "--message", "Version 1.1"]);
        assert_eq!(build(), "", "{out}");
        checkout.write("docs/new.md", "# New");
        assert!(build().starts_with("warning: the docleaf has changes"), "{out}");
    }
}

#[test]
fn ignored_files_in_the_package_are_warnings() {
    let checkout = Checkout::new(&[
        (".gitignore", "draft.*\n.DS_Store\n"),
        ("docleaf.yaml", &markdown_config()),
        ("docs/p.md", "# P\n\n![](draft.png)"),
        ("docs/draft.md", "# Draft"),
        ("docs/draft.png", "png"),
        ("docs/draft.txt", "not in the package"),
        ("docs/.DS_Store", ""),
    ]);
    let run = checkout.build();
    let help = "help: commit it with git add --force, or remove it";
    assert_eq!(
        (run.code, run.stderr),
        (
            Some(0),
            format!(
                "warning: git ignores this file, but it is in the package\n  --> docs/draft.md\n  {help}\n\
                 warning: git ignores this file, but it is in the package\n  --> docs/draft.png\n  {help}\n"
            )
        )
    );
}

#[test]
fn remote_can_use_a_shortcut_from_the_git_config() {
    for shortcut in ["gh:", "git@gh:", "https://gh/"] {
        let checkout = Checkout::new(&[("docleaf.yaml", &markdown_config()), ("docs/p.md", "# P")]);
        checkout.git(&["config", "url.https://github.com/.insteadOf", shortcut]);
        checkout.git(&["remote", "set-url", "origin", &format!("{shortcut}example/docs")]);
        let package = checkout.build_package();
        assert_eq!(json(&package, "manifest.json")["git"]["repository"], REMOTE, "{shortcut}");
    }
}

#[test]
fn server_name_without_a_dot_is_kept_when_it_is_not_a_shortcut() {
    let checkout = Checkout::new(&[("docleaf.yaml", &markdown_config()), ("docs/p.md", "# P")]);
    checkout.git(&["remote", "set-url", "origin", "git@stash:example/docs"]);
    let package = checkout.build_package();
    let repository = &json(&package, "manifest.json")["git"]["repository"];
    assert_eq!(repository, "https://stash/example/docs");
}

#[test]
fn first_address_of_the_remote_is_used_like_git_fetch_does() {
    let checkout = Checkout::new(&[("docleaf.yaml", &markdown_config()), ("docs/p.md", "# P")]);
    let mirror = "https://mirror.example.com/example/docs";
    checkout.git(&["remote", "set-url", "--add", "origin", mirror]);
    let package = checkout.build_package();
    assert_eq!(json(&package, "manifest.json")["git"]["repository"], REMOTE);
}

#[test]
fn mirror_in_the_git_config_does_not_change_the_package() {
    let checkout = Checkout::new(&[("docleaf.yaml", &markdown_config()), ("docs/p.md", "# P")]);
    checkout.git(&["config", "url.https://mirror.example.com/.insteadOf", "https://github.com/"]);
    let package = checkout.build_package();
    assert_eq!(json(&package, "manifest.json")["git"]["repository"], REMOTE);
}

#[cfg(unix)]
#[test]
fn ignored_file_behind_a_symlink_is_a_warning() {
    let checkout = Checkout::new(&[
        (".gitignore", "cache\n"),
        ("docleaf.yaml", &markdown_config()),
        ("docs/p.md", "# P\n\n![](a.png)"),
        ("cache/a.png", "png"),
    ]);
    std::os::unix::fs::symlink("../cache/a.png", checkout.path().join("docs/a.png")).unwrap();
    checkout.commit();
    let run = checkout.build();
    assert_eq!(run.code, Some(0));
    assert_eq!(
        run.stderr,
        "warning: git ignores cache/a.png, but this link puts it in the package\n  --> docs/a.png\n  help: commit cache/a.png with git add --force, or remove the link\n"
    );
}

#[test]
fn building_again_replaces_the_package() {
    let checkout = Checkout::new(&[
        ("docleaf.yaml", &markdown_config()),
        ("docs/p.md", "# P"),
        ("docs/old.md", "# Old"),
    ]);
    assert!(checkout.build_package().contains_key("pages/old.json"));
    checkout.git(&["rm", "--quiet", "docs/old.md"]);
    checkout.commit();
    assert!(!checkout.build_package().contains_key("pages/old.json"));
    assert_eq!(fs::read_dir(checkout.path().join("dist")).unwrap().count(), 1);
}

#[test]
fn directory_that_is_not_a_package_is_not_replaced() {
    let checkout = Checkout::new(&[
        ("docleaf.yaml", &markdown_config()),
        ("docs/p.md", "# P"),
        ("dist/guide/1.0/notes.txt", "mine"),
    ]);
    let run = checkout.build();
    assert_eq!(run.code, Some(1));
    assert!(run.stderr.contains("exists but is not a package"), "{}", run.stderr);
    let left = files_in(&checkout.path().join("dist"));
    assert_eq!(left.keys().collect::<Vec<_>>(), ["guide/1.0/notes.txt"]);
}

#[test]
fn success_says_where_the_package_is() {
    let checkout = Checkout::new(&[("docleaf.yaml", &markdown_config()), ("docs/p.md", "# P")]);
    let path = Path::new("dist").join("guide").join("1.0");
    assert_eq!(checkout.build().stdout, format!("Built guide 1.0 in {}\n", path.display()));
}

#[test]
fn wrong_arguments_exit_with_2() {
    assert_eq!(example().docs(&["build"]).code, Some(2));
}
