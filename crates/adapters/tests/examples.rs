mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::Path;

use docbinder_adapters::adapt;
use docbinder_model::{Docleaf, Nav, SchemaVersion};
use serde_json::Value;
use support::problems;

fn output(docleaf: &str) -> BTreeMap<String, Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/docleafs").join(docleaf);
    let config =
        Docleaf::from_yaml(&fs::read_to_string(root.join("docleaf.yaml")).unwrap()).unwrap();
    let mut files = BTreeMap::new();
    let mut nav = Nav { schema: SchemaVersion, items: Vec::new() };
    for source in &config.sources {
        let adapted = adapt(&root, &config, source);
        assert_eq!(problems(&adapted), Vec::<String>::new(), "{docleaf}");
        for page in &adapted.pages {
            files.insert(format!("{}.json", page.id), serde_json::to_value(page).unwrap());
        }
        nav.items.extend(adapted.nav.items);
    }
    files.insert("nav.json".to_owned(), serde_json::to_value(nav).unwrap());
    files
}

fn matches_the_expected_files(docleaf: &str) {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected").join(docleaf);
    let files = output(docleaf);
    if env::var_os("UPDATE_EXPECTED").is_some() {
        if directory.exists() {
            fs::remove_dir_all(&directory).unwrap();
        }
        for (name, value) in &files {
            let path = directory.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, serde_json::to_string_pretty(value).unwrap() + "\n").unwrap();
        }
    }
    let expected: BTreeSet<String> = names(&directory, "");
    assert_eq!(files.keys().cloned().collect::<BTreeSet<_>>(), expected, "{docleaf}");
    for (name, value) in files {
        let text = fs::read_to_string(directory.join(&name)).unwrap();
        assert_eq!(value, serde_json::from_str::<Value>(&text).unwrap(), "{docleaf}/{name}");
    }
}

fn names(directory: &Path, prefix: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for entry in fs::read_dir(directory).unwrap() {
        let entry = entry.unwrap();
        let name = format!("{prefix}{}", entry.file_name().to_str().unwrap());
        if entry.path().is_dir() {
            found.extend(names(&entry.path(), &format!("{name}/")));
        } else {
            found.insert(name);
        }
    }
    found
}

#[test]
fn every_example_docleaf_has_expected_files() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/docleafs");
    let docleafs: BTreeSet<_> = fs::read_dir(examples)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    let tested = ["bootloader-guide", "network-guide", "sensor-api"];
    assert_eq!(docleafs, tested.map(str::to_owned).into());
}

#[test]
fn the_markdown_example_matches_the_expected_files() {
    matches_the_expected_files("bootloader-guide");
}

#[test]
fn the_dita_example_matches_the_expected_files() {
    matches_the_expected_files("network-guide");
}

#[test]
fn the_doxygen_example_matches_the_expected_files() {
    matches_the_expected_files("sensor-api");
}
