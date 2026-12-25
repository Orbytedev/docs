use std::fs;
use std::path::{Path, PathBuf};

use schemars::{JsonSchema, schema_for};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use suds_model::{Docleaf, Docspace, Links, Lock, Manifest, Nav, Page, Symbols, Xref};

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
    assert!(
        committed == schema,
        "{name}.schema.json is out of date, run: UPDATE_SCHEMAS=1 cargo test -p suds-model --test schemas schemas_match"
    );
}

#[test]
fn schemas_match_the_types() {
    check::<Docleaf>("docleaf");
    check::<Docspace>("docspace");
    check::<Links>("links");
    check::<Lock>("lock");
    check::<Manifest>("manifest");
    check::<Nav>("nav");
    check::<Page>("page");
    check::<Symbols>("symbols");
    check::<Xref>("xref");
}

fn validator(name: &str) -> jsonschema::Validator {
    let path = root().join("schemas").join(format!("{name}.schema.json"));
    let schema: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    jsonschema::validator_for(&schema).unwrap()
}

fn nav() -> Value {
    json!({ "schema": 1, "items": [
        { "page": "01-overview", "title": "Overview", "children": [
            { "page": "02-format", "title": "File format" }
        ] }
    ] })
}

fn symbols() -> Value {
    json!({ "schema": 1, "symbols": [{
        "name": "sl_zigbee_init", "kind": "function", "signature": "void sl_zigbee_init(void)",
        "page": "network", "anchor": "sl_zigbee_init", "chip": "efr32mg24"
    }] })
}

fn links() -> Value {
    json!({ "schema": 1, "links": [{
        "page": "01-overview",
        "ref": { "kind": "leaf", "leaf": "bootloader-guide", "page": "02-format" },
        "source": { "file": "docs/01-overview.md", "line": 8 }
    }] })
}

fn lock() -> Value {
    json!({
        "schema": 1, "id": "zigbee", "version": "9.1.0", "uses": [{ "id": "btmesh", "version": "12.0.0" }],
        "nav": [
            { "title": "Bootloading", "items": [{ "leaf": "bootloader-guide", "version": "0.2" }] }
        ],
        "docleafs": { "bootloader-guide": { "version": "0.2", "package": "a".repeat(64) } }
    })
}

fn objects(value: &Value, pointer: &str) -> Vec<String> {
    let children: Vec<_> = match value {
        Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), value)).collect(),
        Value::Array(items) => {
            items.iter().enumerate().map(|(i, value)| (i.to_string(), value)).collect()
        }
        _ => Vec::new(),
    };
    let own = value.is_object().then(|| pointer.to_owned());
    let nested =
        children.iter().flat_map(|(key, value)| objects(value, &format!("{pointer}/{key}")));
    own.into_iter().chain(nested).collect()
}

fn rejects_unknown_fields<T: DeserializeOwned>(name: &str, good: &Value) {
    let validator = validator(name);
    serde_json::from_value::<T>(good.clone()).unwrap();
    for pointer in objects(good, "") {
        let mut bad = good.clone();
        bad.pointer_mut(&pointer).unwrap()["unknown"] = json!(true);
        assert!(!validator.is_valid(&bad), "{name} schema accepts {bad}");
        assert!(serde_json::from_value::<T>(bad).is_err(), "{name} type accepts {pointer}/unknown");
    }
}

#[test]
fn unknown_fields_are_rejected_at_every_level() {
    rejects_unknown_fields::<Nav>("nav", &nav());
    rejects_unknown_fields::<Symbols>("symbols", &symbols());
    rejects_unknown_fields::<Links>("links", &links());
    rejects_unknown_fields::<Lock>("lock", &lock());
}

#[test]
fn package_files_are_written_back_unchanged() {
    fn check<T: DeserializeOwned + serde::Serialize>(value: Value) {
        let read: T = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), value);
    }
    check::<Nav>(nav());
    check::<Symbols>(symbols());
    check::<Links>(links());
    check::<Lock>(lock());
}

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
        ("nav", nav(), "/items/0/children/0/page", json!("../secret")),
        ("symbols", symbols(), "/symbols/0/kind", json!("class")),
        ("links", links(), "/links/0/source/line", json!(0)),
        ("lock", lock(), "/docleafs/bootloader-guide/package", json!("abc")),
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
            let directory = entry.unwrap().path();
            if !directory.is_dir() {
                continue;
            }
            let path = directory.join(format!("{name}.yaml"));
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
