//! Keeps `schemas/` equal to the Rust types.
//!
//! After changing a type, run
//! `UPDATE_SCHEMAS=1 cargo test -p suds-model --test schemas schemas_match`.

use std::fs;
use std::path::{Path, PathBuf};

use schemars::{JsonSchema, schema_for};
use serde_json::{Value, json};
use suds_model::{Docleaf, Docspace, Manifest, Page, Xref};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check<T: JsonSchema>(name: &str) {
    let path = root().join("schemas").join(format!("{name}.schema.json"));
    let schema = serde_json::to_string_pretty(&schema_for!(T)).unwrap() + "\n";
    if std::env::var_os("UPDATE_SCHEMAS").is_some() {
        fs::write(&path, &schema).unwrap();
    }
    let committed = fs::read_to_string(&path).unwrap_or_default();
    assert!(committed == schema, "{name}.schema.json is out of date, see the top of this file");
}

#[test]
fn schemas_match_the_types() {
    check::<Docleaf>("docleaf");
    check::<Docspace>("docspace");
    check::<Manifest>("manifest");
    check::<Page>("page");
    check::<Xref>("xref");
}

fn validator(name: &str) -> jsonschema::Validator {
    let path = root().join("schemas").join(format!("{name}.schema.json"));
    let schema: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    jsonschema::validator_for(&schema).unwrap()
}

/// The API and the UI rely on the schemas alone, so they must be as strict as the types.
#[test]
fn schemas_accept_good_and_reject_bad_files() {
    let hash = "a".repeat(64);
    let manifest = json!({
        "schema": 1, "id": "bootloader-guide", "version": "0.2", "title": "Bootloader",
        "owner": "team-bootloader",
        "git": { "repository": "https://github.com/example/docs", "commit": "abc123" },
        "tools": { "docs": "0.1.0" }, "files": { "nav.json": hash }
    });
    let page = json!({
        "schema": 1, "id": "01-overview", "title": "Overview",
        "content": [{ "type": "paragraph", "children": [{ "type": "break" }] }]
    });
    let xref = json!({
        "schema": 1, "id": "zigbee-api", "version": "9.1.0", "symbols": [
            { "name": "sl_zigbee_init", "kind": "function", "page": "network", "anchor": "sl_zigbee_init" }
        ],
        "pages": [{ "id": "network", "title": "Network", "aliases": ["net"], "anchors": [] }]
    });
    let cases = [
        ("manifest", manifest, "/version", json!("latest")),
        ("page", page, "/content/0/type", json!("video")),
        ("xref", xref, "/pages/0/id", json!("../secret")),
    ];
    for (name, good, pointer, bad_value) in cases {
        let validator = validator(name);
        assert!(validator.is_valid(&good), "{name}: {:?}", validator.validate(&good));
        let mut bad = good.clone();
        *bad.pointer_mut(pointer).unwrap() = bad_value;
        assert!(!validator.is_valid(&bad), "{name} accepts {bad}");
    }
}

#[test]
fn example_configs_match_the_schemas() {
    let mut checked = 0;
    for (dir, name) in [("docleafs", "docleaf"), ("docspaces", "docspace"), ("broken", "docleaf")] {
        let validator = validator(name);
        for entry in fs::read_dir(root().join("examples").join(dir)).unwrap() {
            let path = entry.unwrap().path().join(format!("{name}.yaml"));
            let config: Value =
                serde_saphyr::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            if let Err(error) = validator.validate(&config) {
                panic!("{}: {error}", path.display());
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 8);
}
