use suds_link::{Catalog, Reader, ResolveError, parse, resolve};
use suds_model::{Docspace, Id, PageId, Version};

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

fn version(value: &str) -> Version {
    Version::new(value).unwrap()
}

fn docspace(name: &str, release: &str, uses: &[(&str, &str)], docleafs: &[&str]) -> Docspace {
    let mut yaml = format!("schema: 1\nid: {name}\nversion: '{release}'\nowner: team\nuses:\n");
    if uses.is_empty() {
        yaml = yaml.replace("uses:\n", "");
    }
    for (other, release) in uses {
        yaml += &format!("  {other}: '{release}'\n");
    }
    yaml += "nav:\n";
    for docleaf in docleafs {
        yaml += &format!("  - leaf: {docleaf}\n    version: '1'\n");
    }
    Docspace::from_yaml(&yaml).unwrap()
}

/// `platform` 6.0 is what zigbee 9.1.0 was released with; 7.0 is newer.
fn catalog() -> Catalog {
    let mut catalog = Catalog::default();
    for docspace in [
        docspace(
            "zigbee",
            "9.1.0",
            &[("bluetooth", "11.1.0"), ("platform", "6.0")],
            &["bootloader-guide", "zigbee-api"],
        ),
        docspace("zigbee", "9.2.0", &[], &["bootloader-guide", "zigbee-api"]),
        docspace("btmesh", "12.0.0", &[], &["bootloader-guide", "mesh-guide"]),
        docspace("bluetooth", "11.1.0", &[], &["bluetooth-api", "radio-guide"]),
        docspace("bluetooth", "12.0.0", &[], &["bluetooth-api", "radio-guide"]),
        docspace("platform", "6.0", &[], &["clock-api", "radio-guide"]),
        docspace("platform", "7.0", &[], &["bootloader-guide", "clock-api", "radio-guide"]),
        docspace("openthread", "3.0", &[("platform", "5.0")], &["thread-guide"]),
    ] {
        catalog.add_docspace(&docspace).unwrap();
    }
    for (name, latest) in [
        ("zigbee", "9.2.0"),
        ("btmesh", "12.0.0"),
        ("bluetooth", "12.0.0"),
        ("platform", "7.0"),
        ("openthread", "3.0"),
    ] {
        catalog.set_latest(&id(name), &version(latest)).unwrap();
    }
    for (docleaf, docspace) in [
        ("bootloader-guide", "platform"),
        ("clock-api", "platform"),
        ("mesh-guide", "btmesh"),
        ("moved-guide", "platform"),
        ("unreleased-guide", "matter"),
    ] {
        catalog.set_primary(id(docleaf), id(docspace));
    }
    catalog
}

fn open(reader: (&str, &str, &str), address: &str) -> Result<String, ResolveError> {
    let reader =
        Reader { docspace: id(reader.0), version: version(reader.1), docleaf: id(reader.2) };
    resolve(&catalog(), &reader, &parse(address).unwrap())
        .map(|target| target.expect("internal link").url(None, None))
}

const ZIGBEE: (&str, &str, &str) = ("zigbee", "9.1.0", "zigbee-api");
const BTMESH: (&str, &str, &str) = ("btmesh", "12.0.0", "mesh-guide");

#[test]
fn picks_the_target_in_order() {
    for (rule, reader, address, url) in [
        ("1 same docleaf", ZIGBEE, "leaf://zigbee-api", "/zigbee/9.1.0/zigbee-api/"),
        ("2 this docspace", ZIGBEE, "leaf://bootloader-guide", "/zigbee/9.1.0/bootloader-guide/"),
        ("2 this docspace", BTMESH, "leaf://bootloader-guide", "/btmesh/12.0.0/bootloader-guide/"),
        ("3 uses", ZIGBEE, "leaf://clock-api", "/platform/6.0/clock-api/"),
        ("3 first in uses wins", ZIGBEE, "leaf://radio-guide", "/bluetooth/11.1.0/radio-guide/"),
        ("4 primary", BTMESH, "leaf://clock-api", "/platform/latest/clock-api/"),
        ("sym follows the same rules", ZIGBEE, "sym://clock-api/f", "/platform/6.0/clock-api/"),
        ("space version", ZIGBEE, "space://bluetooth@12.0.0", "/bluetooth/12.0.0/"),
        ("space uses", ZIGBEE, "space://bluetooth", "/bluetooth/11.1.0/"),
        ("space latest", BTMESH, "space://bluetooth", "/bluetooth/latest/"),
        ("space keeps version", ZIGBEE, "space://zigbee", "/zigbee/9.1.0/"),
        (
            "space docleaf",
            ZIGBEE,
            "space://platform@7.0/bootloader-guide",
            "/platform/7.0/bootloader-guide/",
        ),
    ] {
        assert_eq!(open(reader, address).as_deref(), Ok(url), "{rule}: {address}");
    }
}

#[test]
fn reports_links_without_a_target() {
    let not_found = |name| ResolveError::DocleafNotFound(id(name));
    for (reader, address, error) in [
        // Rule 5: known nowhere, or no longer in its primary docspace.
        (ZIGBEE, "leaf://nothing", not_found("nothing")),
        (ZIGBEE, "leaf://moved-guide", not_found("moved-guide")),
        (ZIGBEE, "leaf://unreleased-guide", ResolveError::DocspaceNotFound(id("matter"))),
        (ZIGBEE, "space://matter", ResolveError::DocspaceNotFound(id("matter"))),
        (
            ZIGBEE,
            "space://bluetooth@1.0",
            ResolveError::VersionNotFound { docspace: id("bluetooth"), version: version("1.0") },
        ),
        (
            ZIGBEE,
            "space://platform/bootloader-guide",
            ResolveError::DocleafNotInDocspace {
                docspace: id("platform"),
                docleaf: id("bootloader-guide"),
            },
        ),
    ] {
        assert_eq!(open(reader, address), Err(error), "{address}");
    }
}

/// Falling back to `latest` here would quietly send readers to the wrong version.
#[test]
fn an_unpublished_version_in_uses_is_an_error() {
    let reader = ("openthread", "3.0", "thread-guide");
    let missing =
        ResolveError::VersionNotFound { docspace: id("platform"), version: version("5.0") };
    assert_eq!(open(reader, "leaf://clock-api"), Err(missing));
}

#[test]
fn external_links_have_no_target() {
    let reader = Reader { docspace: id("zigbee"), version: version("9.1.0"), docleaf: id("a") };
    let external = suds_model::Ref::External { url: "https://example.com".into() };
    assert_eq!(resolve(&catalog(), &reader, &external), Ok(None));
}

#[test]
fn urls_include_the_page_and_anchor() {
    let reader = Reader { docspace: id("zigbee"), version: version("9.1.0"), docleaf: id("a") };
    let reference = parse("leaf://bootloader-guide").unwrap();
    let target = resolve(&catalog(), &reader, &reference).unwrap().unwrap();
    let page = PageId::new("02-format").unwrap();
    for (page, anchor, url) in [
        (Some(&page), Some("header"), "/zigbee/9.1.0/bootloader-guide/02-format#header"),
        (Some(&page), None, "/zigbee/9.1.0/bootloader-guide/02-format"),
        (None, Some("header"), "/zigbee/9.1.0/bootloader-guide/#header"),
    ] {
        assert_eq!(target.url(page, anchor), url);
    }
}

#[test]
fn latest_must_be_a_known_version() {
    let error = catalog().set_latest(&id("zigbee"), &version("1.0")).unwrap_err();
    assert!(matches!(error, ResolveError::VersionNotFound { .. }));
}
