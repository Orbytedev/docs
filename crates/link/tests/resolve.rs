use suds_link::{Catalog, Context, Reader, ResolveError, parse, resolve};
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

fn in_docspace(docspace: &str, release: &str, docleaf: &str) -> Reader {
    let context = Context::Docspace { id: id(docspace), version: version(release) };
    Reader { context, docleaf: id(docleaf) }
}

fn reader((docspace, release, docleaf): (&str, &str, &str)) -> Reader {
    if docspace == NO_DOCSPACE {
        Reader { context: Context::Standalone { version: version(release) }, docleaf: id(docleaf) }
    } else {
        in_docspace(docspace, release, docleaf)
    }
}

fn open(from: (&str, &str, &str), address: &str) -> Result<String, ResolveError> {
    let reader = reader(from);
    resolve(&catalog(), &reader, &parse(address).unwrap())
        .map(|target| target.expect("internal link").url(None, None))
}

const NO_DOCSPACE: &str = "";
const ZIGBEE: (&str, &str, &str) = ("zigbee", "9.1.0", "zigbee-api");
const BTMESH: (&str, &str, &str) = ("btmesh", "12.0.0", "mesh-guide");
const ALONE: (&str, &str, &str) = (NO_DOCSPACE, "0.3", "draft-guide");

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
        ("no docspace: 1 same docleaf", ALONE, "leaf://draft-guide", "/d/draft-guide/0.3/"),
        ("no docspace: 4 primary", ALONE, "leaf://clock-api", "/platform/latest/clock-api/"),
        ("no docspace: space latest", ALONE, "space://bluetooth", "/bluetooth/latest/"),
        ("no docspace: space version", ALONE, "space://zigbee@9.1.0", "/zigbee/9.1.0/"),
    ] {
        assert_eq!(open(reader, address).as_deref(), Ok(url), "{rule}: {address}");
    }
}

#[test]
fn reports_links_without_a_target() {
    let not_found = |name| ResolveError::DocleafNotFound(id(name));
    for (reader, address, error) in [
        (ZIGBEE, "leaf://nothing", not_found("nothing")),
        (ALONE, "leaf://nothing", not_found("nothing")),
        (ALONE, "leaf://radio-guide", not_found("radio-guide")),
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

#[test]
fn an_unpublished_version_in_uses_is_an_error() {
    let reader = ("openthread", "3.0", "thread-guide");
    let missing =
        ResolveError::VersionNotFound { docspace: id("platform"), version: version("5.0") };
    assert_eq!(open(reader, "leaf://clock-api"), Err(missing));
}

#[test]
fn external_links_have_no_target() {
    let reader = in_docspace("zigbee", "9.1.0", "a");
    let external = suds_model::Ref::External { url: "https://example.com".into() };
    assert_eq!(resolve(&catalog(), &reader, &external), Ok(None));
}

#[test]
fn urls_include_the_page_and_anchor() {
    let reader = in_docspace("zigbee", "9.1.0", "a");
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

#[test]
fn suggests_names_that_the_reader_can_open() {
    for (from, address, suggestion) in [
        (ZIGBEE, "leaf://bootloader-gide", Some("did you mean \"bootloader-guide\"?")),
        (ZIGBEE, "leaf://zigbe-api", Some("did you mean \"zigbee-api\"?")),
        (ZIGBEE, "leaf://radio-gide", Some("did you mean \"radio-guide\"?")),
        (ALONE, "leaf://radio-gide", None),
        (ALONE, "leaf://draft-gide", Some("did you mean \"draft-guide\"?")),
        (ZIGBEE, "leaf://moved-gide", None),
        (ZIGBEE, "leaf://nothing", None),
        (ZIGBEE, "space://zigbe", Some("did you mean \"zigbee\"?")),
        (ZIGBEE, "space://matter", None),
        (ZIGBEE, "space://platform/clok-api", Some("did you mean \"clock-api\"?")),
        (ZIGBEE, "space://zigbee@1.0", Some("it has 9.1.0 and 9.2.0")),
        (ZIGBEE, "space://zigbe@9.1.0", Some("did you mean \"zigbee\"?")),
    ] {
        let error = open(from, address).unwrap_err();
        let found = catalog().suggest(&reader(from), &error);
        assert_eq!(found.as_deref(), suggestion, "{address}");
    }
}

#[test]
fn errors_name_what_is_missing() {
    for (address, message) in [
        (
            "leaf://nothing",
            "docleaf \"nothing\" is not in the docspace being read, in its uses or in a primary docspace",
        ),
        ("space://matter", "docspace \"matter\" does not exist"),
        ("space://matter@1.0", "docspace \"matter\" does not exist"),
        ("space://zigbee@1.0", "docspace \"zigbee\" has no version 1.0"),
        ("space://zigbee/clock-api", "docspace \"zigbee\" does not contain docleaf \"clock-api\""),
    ] {
        assert_eq!(open(ZIGBEE, address).unwrap_err().to_string(), message);
    }
}

#[test]
fn a_published_lock_resolves_like_the_docspace_it_came_from() {
    let lock = suds_model::Lock::from_json(&format!(
        r#"{{ "schema": 1, "id": "zigbee", "version": "9.1.0",
            "uses": [{{ "id": "bluetooth", "version": "11.1.0" }}],
            "nav": [{{ "leaf": "zigbee-api", "version": "1" }}],
            "docleafs": {{ "zigbee-api": {{ "version": "1", "package": "{}" }} }} }}"#,
        "0".repeat(64)
    ))
    .unwrap();
    let mut catalog = catalog();
    catalog.add_lock(&lock);
    let open = |address: &str| {
        let reader = in_docspace("zigbee", "9.1.0", "zigbee-api");
        resolve(&catalog, &reader, &parse(address).unwrap())
            .map(|target| target.unwrap().url(None, None))
    };
    assert_eq!(open("leaf://radio-guide").unwrap(), "/bluetooth/11.1.0/radio-guide/");
    assert_eq!(open("leaf://zigbee-api").unwrap(), "/zigbee/9.1.0/zigbee-api/");
    assert_eq!(open("leaf://bootloader-guide").unwrap(), "/platform/latest/bootloader-guide/");
}

#[test]
fn a_reader_on_latest_stays_on_latest() {
    for (rule, address, url) in [
        ("same docspace", "leaf://bootloader-guide", "/zigbee/latest/bootloader-guide/"),
        ("space without version", "space://zigbee", "/zigbee/latest/"),
        ("a written version is kept", "space://zigbee@9.1.0", "/zigbee/9.1.0/"),
        ("uses keeps its version", "leaf://clock-api", "/platform/6.0/clock-api/"),
    ] {
        let reader = reader(ZIGBEE);
        let reference = parse(address).unwrap();
        let target = resolve(&catalog(), &reader, &reference).unwrap().unwrap();
        assert_eq!(
            target.kept_on_latest(&reader, &reference).url(None, None),
            url,
            "{rule}: {address}"
        );
    }
}
