use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use docbinder_model::{Docleaf, PageAddress, PageId, XrefAnchor, XrefPage, apply_aliases};

fn page(id: &str, anchors: &[&str]) -> XrefPage {
    XrefPage {
        id: PageId::new(id).unwrap(),
        title: id.to_owned(),
        aliases: Vec::new(),
        anchors: anchors
            .iter()
            .map(|id| XrefAnchor {
                id: (*id).to_owned(),
                title: (*id).to_owned(),
                aliases: Vec::new(),
            })
            .collect(),
    }
}

fn pages() -> Vec<XrefPage> {
    vec![page("01-overview", &["header"]), page("02-format", &["header", "footer"])]
}

fn aliases(pairs: &[(&str, &str)]) -> BTreeMap<PageAddress, PageAddress> {
    pairs
        .iter()
        .map(|(old, new)| (PageAddress::new(*old).unwrap(), PageAddress::new(*new).unwrap()))
        .collect()
}

fn errors(pairs: &[(&str, &str)]) -> Vec<String> {
    let mut pages = pages();
    let errors = apply_aliases(&aliases(pairs), &mut pages).unwrap_err();
    assert_eq!(pages, self::pages(), "pages changed although there were errors");
    errors.iter().map(ToString::to_string).collect()
}

fn page_aliases(page: &XrefPage) -> Vec<&str> {
    page.aliases.iter().map(PageId::as_str).collect()
}

#[test]
fn old_names_are_recorded_on_the_page_and_anchor_they_became() {
    let mut pages = pages();
    let aliases = aliases(&[("old-format", "02-format"), ("02-format#head", "02-format#header")]);
    apply_aliases(&aliases, &mut pages).unwrap();
    assert_eq!(page_aliases(&pages[1]), ["old-format"]);
    assert_eq!(pages[1].anchors[0].aliases, ["head"]);
    assert_eq!(pages[0], page("01-overview", &["header"]));
    assert_eq!(pages[1].anchors[1].aliases, [""; 0]);
}

#[test]
fn a_chain_of_renames_ends_at_the_current_name() {
    let mut pages = pages();
    let aliases = aliases(&[
        ("a", "b"),
        ("b", "02-format"),
        ("02-format#x", "02-format#y"),
        ("02-format#y", "02-format#header"),
    ]);
    apply_aliases(&aliases, &mut pages).unwrap();
    assert_eq!(page_aliases(&pages[1]), ["a", "b"]);
    assert_eq!(pages[1].anchors[0].aliases, ["x", "y"]);
}

#[test]
fn anchor_aliases_survive_a_later_rename_of_their_page() {
    for anchor_alias in [
        ("old-format#head", "old-format#header"),
        ("old-format#head", "02-format#header"),
        ("02-format#head", "old-format#header"),
        ("older-format#head", "old-format#header"),
    ] {
        let mut pages = pages();
        let aliases =
            aliases(&[("older-format", "old-format"), ("old-format", "02-format"), anchor_alias]);
        apply_aliases(&aliases, &mut pages).unwrap();
        assert_eq!(pages[1].anchors[0].aliases, ["head"], "{anchor_alias:?}");
    }
}

#[test]
fn the_same_old_anchor_under_two_page_names_is_recorded_once() {
    let mut pages = pages();
    let aliases = aliases(&[
        ("old-format", "02-format"),
        ("old-format#head", "old-format#header"),
        ("02-format#head", "02-format#header"),
    ]);
    apply_aliases(&aliases, &mut pages).unwrap();
    assert_eq!(pages[1].anchors[0].aliases, ["head"]);
}

#[test]
fn the_same_old_anchor_cannot_become_two_anchors() {
    assert_eq!(
        errors(&[
            ("old-format", "02-format"),
            ("old-format#head", "old-format#header"),
            ("02-format#head", "02-format#footer"),
        ]),
        [
            "aliases 02-format#head and old-format#head are the same anchor but point to different ones"
        ]
    );
}

#[test]
fn bad_aliases_are_errors() {
    for (pairs, expected) in [
        (vec![("old", "missing")], "alias old points to missing, which does not exist"),
        (
            vec![("02-format#head", "02-format#heeder")],
            "alias 02-format#head points to 02-format#heeder, which does not exist",
        ),
        (vec![("gone#x", "gone#y")], "alias gone#x points to gone#y, which does not exist"),
        (vec![("01-overview", "02-format")], "alias 01-overview is the name of an existing page"),
        (
            vec![("02-format#footer", "02-format#header")],
            "alias 02-format#footer is the name of an existing anchor",
        ),
        (vec![("a", "a")], "alias a never reaches a page: a -> a"),
        (
            vec![("02-format#x", "02-format#x")],
            "alias 02-format#x never reaches an anchor: 02-format#x -> 02-format#x",
        ),
        (
            vec![("old", "02-format#header")],
            "alias old points to 02-format#header: a page can only become a page, and an anchor an anchor",
        ),
        (
            vec![("02-format#head", "02-format")],
            "alias 02-format#head points to 02-format: a page can only become a page, and an anchor an anchor",
        ),
        (
            vec![("02-format#head", "01-overview#header")],
            "alias 02-format#head points to 01-overview#header: an anchor cannot move to another page",
        ),
    ] {
        assert_eq!(errors(&pairs), [expected]);
    }
}

#[test]
fn every_bad_alias_is_reported_at_once() {
    assert_eq!(
        errors(&[("a", "b"), ("b", "a"), ("c", "a"), ("d", "missing"), ("e", "02-format")]),
        [
            "alias a never reaches a page: a -> b -> a",
            "alias b never reaches a page: b -> a -> b",
            "alias c never reaches a page: c -> a -> b -> a",
            "alias d points to missing, which does not exist",
        ]
    );
}

#[test]
fn an_address_is_a_page_with_an_optional_anchor() {
    let address = PageAddress::new("api/clock#cmu").unwrap();
    assert_eq!(address.page().as_str(), "api/clock");
    assert_eq!(address.anchor(), Some("cmu"));
    let address = PageAddress::new("api/clock").unwrap();
    assert_eq!(address.anchor(), None);
    assert!(PageAddress::new("02-format#định-dạng").is_ok());
    for bad in ["", "#x", "a#", "../a#x", "a#x y", "a#x\u{a0}y", "a#x\u{2003}y"] {
        assert!(PageAddress::new(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_shared_example_has_a_page_alias_and_an_anchor_alias() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/docleafs/bootloader-guide/docleaf.yaml");
    let docleaf = Docleaf::from_yaml(&fs::read_to_string(path).unwrap()).unwrap();
    let mut pages = pages();
    apply_aliases(&docleaf.aliases, &mut pages).unwrap();
    assert_eq!(page_aliases(&pages[1]), ["old-format"]);
    assert_eq!(pages[1].anchors[0].aliases, ["head"]);
}
