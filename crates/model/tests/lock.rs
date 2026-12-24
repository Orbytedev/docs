use serde_json::{Value, json};
use suds_model::Lock;

fn lock() -> Value {
    json!({
        "schema": 1, "id": "zigbee", "version": "9.1.0",
        "uses": [
            { "id": "gecko-platform", "version": "6.1.0" },
            { "id": "bluetooth", "version": "11.1.0" }
        ],
        "nav": [
            { "title": "Bootloading", "items": [{ "leaf": "bootloader-guide", "version": "0.2" }] },
            { "leaf": "zigbee-api", "version": "9.1.0" }
        ],
        "docleafs": {
            "bootloader-guide": { "version": "0.2", "package": "a".repeat(64) },
            "zigbee-api": { "version": "9.1.0", "package": "b".repeat(64) }
        }
    })
}

#[test]
fn reads_a_lock_and_keeps_the_order_of_uses() {
    let lock = Lock::from_json(&lock().to_string()).unwrap();
    let ids: Vec<_> = lock.uses.iter().map(|docspace| docspace.id.as_str()).collect();
    assert_eq!(ids, ["gecko-platform", "bluetooth"]);
}

#[test]
fn rejects_a_lock_that_contradicts_itself() {
    let package = "c".repeat(64);
    for (pointer, value, expected) in [
        (
            "/docleafs/bootloader-guide/version",
            json!("0.3"),
            "docleaf bootloader-guide has version 0.2 in `nav` but 0.3 in `docleafs`",
        ),
        ("/nav/1", json!({ "title": "API", "items": [] }), "docleaf zigbee-api is not in `nav`"),
        (
            "/docleafs",
            json!({ "zigbee-api": { "version": "9.1.0", "package": package } }),
            "docleaf bootloader-guide is not in `docleafs`",
        ),
        (
            "/nav/1",
            json!({ "leaf": "bootloader-guide", "version": "0.3" }),
            "docleaf bootloader-guide appears in the menu with two versions: 0.2 and 0.3",
        ),
        (
            "/uses/1",
            json!({ "id": "gecko-platform", "version": "6.2.0" }),
            "docspace gecko-platform appears twice in `uses`",
        ),
    ] {
        let mut lock = lock();
        *lock.pointer_mut(pointer).unwrap() = value;
        let error = Lock::from_json(&lock.to_string()).unwrap_err();
        assert_eq!(error.to_string(), expected);
    }
}
