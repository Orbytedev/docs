use docbinder_link::{Contents, parse};
use docbinder_model::{Nav, Xref};

const TWO_CHIPS: &str = r#"{
    "schema": 1, "id": "radio-api", "version": "1.0",
    "pages": [
        { "id": "ex100/network", "title": "Network", "aliases": ["old-network"], "anchors": [
            { "id": "network", "title": "Network" },
            { "id": "set-up", "title": "Set up", "aliases": ["setup"] },
            { "id": "start", "title": "start" }
        ] },
        { "id": "ex200/network", "title": "Network", "anchors": [
            { "id": "start", "title": "start" }
        ] },
        { "id": "guide", "title": "Guide", "anchors": [{ "id": "guide", "title": "Guide" }] }
    ],
    "symbols": [
        { "name": "start", "kind": "function", "page": "ex100/network", "anchor": "start", "chip": "ex100" },
        { "name": "start", "kind": "function", "page": "ex200/network", "anchor": "start", "chip": "ex200" },
        { "name": "reset", "kind": "function", "page": "ex100/network", "anchor": "reset", "chip": "ex100" },
        { "name": "status", "kind": "struct", "page": "guide", "anchor": "status" },
        { "name": "status", "kind": "function", "page": "guide", "anchor": "status-1" }
    ]
}"#;

const NAV: &str = r#"{ "schema": 1, "items": [
    { "page": "guide", "title": "Guide" },
    { "page": "ex100/network", "title": "Network" }
] }"#;

fn contents() -> Contents {
    let xref: Xref = serde_json::from_str(TWO_CHIPS).unwrap();
    let nav: Nav = serde_json::from_str(NAV).unwrap();
    Contents::new(xref, &nav)
}

#[test]
fn finds_the_page_and_anchor_a_link_opens() {
    for (rule, address, opens) in [
        ("page", "leaf://radio-api/ex100/network", "ex100/network"),
        ("anchor", "leaf://radio-api/ex100/network#set-up", "ex100/network#set-up"),
        ("no page opens the first in nav", "leaf://radio-api", "guide"),
        ("anchor of the first page", "leaf://radio-api#guide", "guide#guide"),
        ("old page", "leaf://radio-api/old-network", "ex100/network"),
        ("old anchor", "leaf://radio-api/ex100/network#setup", "ex100/network#set-up"),
        ("old page and anchor", "leaf://radio-api/old-network#setup", "ex100/network#set-up"),
        ("space", "space://sensor/radio-api/guide#guide", "guide#guide"),
        ("space, first page", "space://sensor@1.0/radio-api", "guide"),
        ("symbol of one chip", "sym://radio-api/reset", "ex100/network#reset"),
        ("symbol with chip", "sym://radio-api/start?chip=ex200", "ex200/network#start"),
    ] {
        let place = contents().find(&parse(address).unwrap()).unwrap().unwrap();
        let anchor = place.anchor.map(|anchor| format!("#{anchor}")).unwrap_or_default();
        assert_eq!(format!("{}{anchor}", place.page), opens, "{rule}: {address}");
    }
}

#[test]
fn links_that_open_no_page_have_no_place() {
    let external = docbinder_model::Ref::External { url: "https://example.com".into() };
    for reference in [parse("space://sensor").unwrap(), external] {
        assert_eq!(contents().find(&reference), Ok(None));
    }
}

#[test]
fn reports_what_is_missing_with_a_suggestion() {
    for (address, message, suggestion) in [
        (
            "leaf://radio-api/giude",
            "page \"giude\" does not exist in leaf://radio-api",
            Some("did you mean \"guide\"?"),
        ),
        (
            "leaf://radio-api/Guide",
            "page \"Guide\" does not exist in leaf://radio-api",
            Some("did you mean \"guide\"?"),
        ),
        ("leaf://radio-api/xyz", "page \"xyz\" does not exist in leaf://radio-api", None),
        (
            "leaf://radio-api/network",
            "page \"network\" does not exist in leaf://radio-api",
            Some("did you mean \"ex100/network\" or \"ex200/network\"?"),
        ),
        (
            "leaf://radio-api/old-network#sett-up",
            "anchor \"sett-up\" does not exist in leaf://radio-api/ex100/network",
            Some("did you mean \"set-up\"?"),
        ),
        (
            "leaf://radio-api#giude",
            "anchor \"giude\" does not exist in leaf://radio-api/guide",
            Some("did you mean \"guide\"?"),
        ),
        (
            "sym://radio-api/strat",
            "symbol \"strat\" does not exist in leaf://radio-api",
            Some("did you mean \"start\"?"),
        ),
        (
            "sym://radio-api/start?chip=ex300",
            "symbol \"start\" of leaf://radio-api does not exist for chip \"ex300\"",
            Some("it exists for \"ex100\" and \"ex200\""),
        ),
        (
            "sym://radio-api/status?chip=ex100",
            "symbol \"status\" of leaf://radio-api does not exist for chip \"ex100\"",
            Some("remove ?chip=ex100, this symbol is not for a specific chip"),
        ),
        (
            "sym://radio-api/start",
            "symbol \"start\" is in leaf://radio-api 2 times",
            Some("use sym://radio-api/start?chip=ex100 or sym://radio-api/start?chip=ex200"),
        ),
        (
            "sym://radio-api/status",
            "symbol \"status\" is in leaf://radio-api 2 times",
            Some("use leaf://radio-api/guide#status or leaf://radio-api/guide#status-1"),
        ),
    ] {
        let error = contents().find(&parse(address).unwrap()).unwrap_err();
        assert_eq!(error.to_string(), message, "{address}");
        assert_eq!(error.suggestion().as_deref(), suggestion, "{address}");
    }
}

#[test]
fn docleaf_without_pages_has_nothing_to_open() {
    let xref = r#"{ "schema": 1, "id": "empty", "version": "1", "pages": [], "symbols": [] }"#;
    let nav: Nav = serde_json::from_str(r#"{ "schema": 1, "items": [] }"#).unwrap();
    let contents = Contents::new(serde_json::from_str(xref).unwrap(), &nav);
    let error = contents.find(&parse("leaf://empty").unwrap()).unwrap_err();
    assert_eq!(error.to_string(), "leaf://empty has no pages");
    assert_eq!(error.suggestion(), None);
}
