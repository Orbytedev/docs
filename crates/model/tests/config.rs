use suds_model::{Docleaf, Docspace, Id, PageId, Version};

const DOCLEAF: &str = r#"
schema: 1
id: bootloader-guide
version: "0.2"
title: Gecko Bootloader User's Guide
owner: team-bootloader
primary_docspace: zigbee
sources:
  - type: markdown
    path: docs/
"#;

const DOCSPACE: &str = r#"
schema: 1
id: zigbee
version: 9.1.0
owner: team-zigbee
uses:
  gecko-platform: 6.1.0
  bluetooth: 11.1.0
nav:
  - title: Bootloading
    items:
      - leaf: bootloader-guide
        version: "0.2"
  - leaf: zigbee-api
    version: 9.1.0
"#;

#[test]
fn reads_docleaf_yaml() {
    let docleaf = Docleaf::from_yaml(DOCLEAF).unwrap();
    assert_eq!(docleaf.id.as_str(), "bootloader-guide");
    assert_eq!(docleaf.version.as_str(), "0.2");
}

#[test]
fn rejects_bad_docleaf_yaml() {
    for (from, to, message) in [
        ("schema: 1", "schema: 2", "schema"),
        ("id: bootloader-guide", "id: Bootloader Guide", "lowercase"),
        ("\"0.2\"", "latest", "latest"),
        ("owner:", "ownr:", "ownr"),
        ("type: markdown", "type: word", "word"),
    ] {
        let text = DOCLEAF.replacen(from, to, 1);
        let error = Docleaf::from_yaml(&text).unwrap_err().to_string();
        assert!(error.contains(message), "{to}: {error}");
    }
}

#[test]
fn docleaf_has_a_chip_only_when_every_source_has_the_same_one() {
    for (chips, expected) in [
        (vec![None], None),
        (vec![Some("efr32mg24")], Some("efr32mg24")),
        (vec![Some("efr32mg24"), Some("efr32mg24")], Some("efr32mg24")),
        (vec![Some("efr32mg24"), Some("efr32mg26")], None),
        (vec![Some("efr32mg24"), None], None),
        (vec![None, Some("efr32mg24")], None),
    ] {
        let (head, _) = DOCLEAF.split_once("  - type").unwrap();
        let mut text = head.to_owned();
        for chip in &chips {
            text += "  - type: doxygen\n    path: Doxyfile\n";
            if let Some(chip) = chip {
                text += &format!("    chip: {chip}\n");
            }
        }
        let docleaf = Docleaf::from_yaml(&text).unwrap();
        assert_eq!(docleaf.chip().map(Id::as_str), expected, "{chips:?}");
    }
}

#[test]
fn rejects_an_alias_declared_twice() {
    let text = format!("{DOCLEAF}aliases:\n  old: 02-format\n  old: 01-overview\n");
    let error = Docleaf::from_yaml(&text).unwrap_err().to_string();
    assert!(error.contains("duplicate"), "{error}");
}

#[test]
fn unquoted_version_keeps_trailing_zero() {
    let text = DOCLEAF.replace("\"0.2\"", "0.10");
    assert_eq!(Docleaf::from_yaml(&text).unwrap().version.as_str(), "0.10");
}

#[test]
fn uses_keeps_written_order() {
    let docspace = Docspace::from_yaml(DOCSPACE).unwrap();
    let ids: Vec<_> = docspace.uses.keys().map(Id::as_str).collect();
    assert_eq!(ids, ["gecko-platform", "bluetooth"]);
}

#[test]
fn collects_docleafs_at_any_depth() {
    let docspace = Docspace::from_yaml(DOCSPACE).unwrap();
    let docleafs = docspace.docleafs().unwrap();
    let ids: Vec<_> = docleafs.keys().map(Id::as_str).collect();
    assert_eq!(ids, ["bootloader-guide", "zigbee-api"]);
}

#[test]
fn rejects_docleaf_with_two_versions() {
    let text = format!("{DOCSPACE}  - leaf: bootloader-guide\n    version: \"0.3\"\n");
    let error = Docspace::from_yaml(&text).unwrap_err().to_string();
    assert!(error.contains("0.2 and 0.3"), "{error}");
}

#[test]
fn page_ids_cannot_escape_the_docleaf() {
    for bad in ["", "..", "../x", "a//b", "/a", "a/", "a/../b", "a b"] {
        assert!(PageId::new(bad).is_err(), "{bad:?}");
    }
    for good in ["02-format", "api/clock", "group__cmu", "v1.2"] {
        assert!(PageId::new(good).is_ok(), "{good:?}");
    }
}

#[test]
fn versions_reject_the_latest_alias() {
    assert!(Version::new("latest").is_err());
    assert!(Version::new("9.1.0-rc.1").is_ok());
}

#[test]
fn page_ids_start_with_the_chip_only_when_there_are_several_chips() {
    for (chips, prefixes) in [
        (vec![None], vec![None]),
        (vec![Some("mg24"), Some("mg24"), None], vec![None, None, None]),
        (vec![Some("mg24"), None, Some("mg26")], vec![Some("mg24"), None, Some("mg26")]),
    ] {
        let sources: String = chips
            .iter()
            .map(|chip| {
                let chip = chip.map(|chip| format!(", chip: {chip}")).unwrap_or_default();
                format!("\n  - {{ type: markdown, path: docs/{chip} }}")
            })
            .collect();
        let docleaf = Docleaf::from_yaml(&format!(
            "schema: 1\nid: a\nversion: '1'\ntitle: A\nowner: t\nsources:{sources}"
        ))
        .unwrap();
        let found: Vec<_> = docleaf
            .sources
            .iter()
            .map(|source| docleaf.page_prefix(source).map(|chip| chip.as_str()))
            .collect();
        assert_eq!(found, prefixes);
    }
}

#[test]
fn symbols_are_shared_when_a_link_can_find_them_in_two_sources() {
    for (sources, shared) in [
        (vec![("doxygen", None)], vec![false]),
        (vec![("doxygen", None), ("markdown", None)], vec![false, false]),
        (vec![("doxygen", None), ("doxygen", None)], vec![true, true]),
        (vec![("doxygen", Some("mg24")), ("doxygen", None)], vec![false, true]),
        (vec![("doxygen", Some("mg24")), ("doxygen", Some("mg26"))], vec![false, false]),
        (vec![("doxygen", Some("mg24")), ("doxygen", Some("mg24"))], vec![true, true]),
    ] {
        let list: String = sources
            .iter()
            .map(|(kind, chip)| {
                let chip = chip.map(|chip| format!(", chip: {chip}")).unwrap_or_default();
                format!("\n  - {{ type: {kind}, path: a{chip} }}")
            })
            .collect();
        let docleaf = Docleaf::from_yaml(&format!(
            "schema: 1\nid: a\nversion: '1'\ntitle: A\nowner: t\nsources:{list}"
        ))
        .unwrap();
        let found: Vec<_> =
            docleaf.sources.iter().map(|source| docleaf.shares_symbols(source)).collect();
        assert_eq!(found, shared, "{sources:?}");
    }
}

#[test]
fn id_can_be_read_from_a_file_with_other_errors() {
    for (text, id) in [
        ("schema: 9\nid: guide\nextra: 1\n", Some("guide")),
        ("id: Not valid\n", None),
        ("schema: 1\n", None),
        ("id: [\n", None),
    ] {
        assert_eq!(suds_model::id_in_yaml(text), id.map(|id| Id::new(id).unwrap()), "{text}");
    }
}

#[test]
fn a_docspace_cannot_take_an_id_that_the_website_uses() {
    for name in ["assets", "d"] {
        let yaml = format!("schema: 1\nid: {name}\nversion: '1'\nowner: team\nnav: []\n");
        let error = Docspace::from_yaml(&yaml).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("docspace id \"{name}\" is used by the website, choose another one")
        );
    }
}
