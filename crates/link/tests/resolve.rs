use docbinder_link::{Catalog, Context, Reader, ResolveError, parse, resolve};
use docbinder_model::{Docspace, Id, PageId, Version};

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
            "sensor",
            "9.1.0",
            &[("beacon", "11.1.0"), ("platform", "6.0")],
            &["bootloader-guide", "sensor-api"],
        ),
        docspace("sensor", "9.2.0", &[], &["bootloader-guide", "sensor-api"]),
        docspace("gateway", "12.0.0", &[], &["bootloader-guide", "network-guide"]),
        docspace("beacon", "11.1.0", &[], &["beacon-api", "radio-guide"]),
        docspace("beacon", "12.0.0", &[], &["beacon-api", "radio-guide"]),
        docspace("platform", "6.0", &[], &["clock-api", "radio-guide"]),
        docspace("platform", "7.0", &[], &["bootloader-guide", "clock-api", "radio-guide"]),
        docspace("relay", "3.0", &[("platform", "5.0")], &["relay-guide"]),
    ] {
        catalog.add_docspace(&docspace).unwrap();
    }
    for (name, latest) in [
        ("sensor", "9.2.0"),
        ("gateway", "12.0.0"),
        ("beacon", "12.0.0"),
        ("platform", "7.0"),
        ("relay", "3.0"),
    ] {
        catalog.set_latest(&id(name), &version(latest)).unwrap();
    }
    for (docleaf, docspace) in [
        ("bootloader-guide", "platform"),
        ("clock-api", "platform"),
        ("network-guide", "gateway"),
        ("moved-guide", "platform"),
        ("unreleased-guide", "monitor"),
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
const SENSOR: (&str, &str, &str) = ("sensor", "9.1.0", "sensor-api");
const GATEWAY: (&str, &str, &str) = ("gateway", "12.0.0", "network-guide");
const ALONE: (&str, &str, &str) = (NO_DOCSPACE, "0.3", "draft-guide");

#[test]
fn picks_the_target_in_order() {
    for (rule, reader, address, url) in [
        ("1 same docleaf", SENSOR, "leaf://sensor-api", "/sensor/9.1.0/sensor-api/"),
        ("2 this docspace", SENSOR, "leaf://bootloader-guide", "/sensor/9.1.0/bootloader-guide/"),
        (
            "2 this docspace",
            GATEWAY,
            "leaf://bootloader-guide",
            "/gateway/12.0.0/bootloader-guide/",
        ),
        ("3 uses", SENSOR, "leaf://clock-api", "/platform/6.0/clock-api/"),
        ("3 first in uses wins", SENSOR, "leaf://radio-guide", "/beacon/11.1.0/radio-guide/"),
        ("4 primary", GATEWAY, "leaf://clock-api", "/platform/latest/clock-api/"),
        ("sym follows the same rules", SENSOR, "sym://clock-api/f", "/platform/6.0/clock-api/"),
        ("space version", SENSOR, "space://beacon@12.0.0", "/beacon/12.0.0/"),
        ("space uses", SENSOR, "space://beacon", "/beacon/11.1.0/"),
        ("space latest", GATEWAY, "space://beacon", "/beacon/latest/"),
        ("space keeps version", SENSOR, "space://sensor", "/sensor/9.1.0/"),
        (
            "space docleaf",
            SENSOR,
            "space://platform@7.0/bootloader-guide",
            "/platform/7.0/bootloader-guide/",
        ),
        ("no docspace: 1 same docleaf", ALONE, "leaf://draft-guide", "/d/draft-guide/0.3/"),
        ("no docspace: 4 primary", ALONE, "leaf://clock-api", "/platform/latest/clock-api/"),
        ("no docspace: space latest", ALONE, "space://beacon", "/beacon/latest/"),
        ("no docspace: space version", ALONE, "space://sensor@9.1.0", "/sensor/9.1.0/"),
    ] {
        assert_eq!(open(reader, address).as_deref(), Ok(url), "{rule}: {address}");
    }
}

#[test]
fn reports_links_without_a_target() {
    let not_found = |name| ResolveError::DocleafNotFound(id(name));
    for (reader, address, error) in [
        (SENSOR, "leaf://nothing", not_found("nothing")),
        (ALONE, "leaf://nothing", not_found("nothing")),
        (ALONE, "leaf://radio-guide", not_found("radio-guide")),
        (SENSOR, "leaf://moved-guide", not_found("moved-guide")),
        (SENSOR, "leaf://unreleased-guide", ResolveError::DocspaceNotFound(id("monitor"))),
        (SENSOR, "space://monitor", ResolveError::DocspaceNotFound(id("monitor"))),
        (
            SENSOR,
            "space://beacon@1.0",
            ResolveError::VersionNotFound { docspace: id("beacon"), version: version("1.0") },
        ),
        (
            SENSOR,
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
    let reader = ("relay", "3.0", "relay-guide");
    let missing =
        ResolveError::VersionNotFound { docspace: id("platform"), version: version("5.0") };
    assert_eq!(open(reader, "leaf://clock-api"), Err(missing));
}

#[test]
fn external_links_have_no_target() {
    let reader = in_docspace("sensor", "9.1.0", "a");
    let external = docbinder_model::Ref::External { url: "https://example.com".into() };
    assert_eq!(resolve(&catalog(), &reader, &external), Ok(None));
}

#[test]
fn urls_include_the_page_and_anchor() {
    let reader = in_docspace("sensor", "9.1.0", "a");
    let reference = parse("leaf://bootloader-guide").unwrap();
    let target = resolve(&catalog(), &reader, &reference).unwrap().unwrap();
    let page = PageId::new("02-format").unwrap();
    for (page, anchor, url) in [
        (Some(&page), Some("header"), "/sensor/9.1.0/bootloader-guide/02-format#header"),
        (Some(&page), None, "/sensor/9.1.0/bootloader-guide/02-format"),
        (None, Some("header"), "/sensor/9.1.0/bootloader-guide/#header"),
    ] {
        assert_eq!(target.url(page, anchor), url);
    }
}

#[test]
fn latest_must_be_a_known_version() {
    let error = catalog().set_latest(&id("sensor"), &version("1.0")).unwrap_err();
    assert!(matches!(error, ResolveError::VersionNotFound { .. }));
}

#[test]
fn suggests_names_that_the_reader_can_open() {
    for (from, address, suggestion) in [
        (SENSOR, "leaf://bootloader-gide", Some("did you mean \"bootloader-guide\"?")),
        (SENSOR, "leaf://sensr-api", Some("did you mean \"sensor-api\"?")),
        (SENSOR, "leaf://radio-gide", Some("did you mean \"radio-guide\"?")),
        (ALONE, "leaf://radio-gide", None),
        (ALONE, "leaf://draft-gide", Some("did you mean \"draft-guide\"?")),
        (SENSOR, "leaf://moved-gide", None),
        (SENSOR, "leaf://nothing", None),
        (SENSOR, "space://sensr", Some("did you mean \"sensor\"?")),
        (SENSOR, "space://monitor", None),
        (SENSOR, "space://platform/clok-api", Some("did you mean \"clock-api\"?")),
        (SENSOR, "space://sensor@1.0", Some("it has 9.1.0 and 9.2.0")),
        (SENSOR, "space://sensr@9.1.0", Some("did you mean \"sensor\"?")),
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
        ("space://monitor", "docspace \"monitor\" does not exist"),
        ("space://monitor@1.0", "docspace \"monitor\" does not exist"),
        ("space://sensor@1.0", "docspace \"sensor\" has no version 1.0"),
        ("space://sensor/clock-api", "docspace \"sensor\" does not contain docleaf \"clock-api\""),
    ] {
        assert_eq!(open(SENSOR, address).unwrap_err().to_string(), message);
    }
}

#[test]
fn a_published_lock_resolves_like_the_docspace_it_came_from() {
    let lock = docbinder_model::Lock::from_json(&format!(
        r#"{{ "schema": 1, "id": "sensor", "version": "9.1.0",
            "uses": [{{ "id": "beacon", "version": "11.1.0" }}],
            "nav": [{{ "leaf": "sensor-api", "version": "1" }}],
            "docleafs": {{ "sensor-api": {{ "version": "1", "package": "{}" }} }} }}"#,
        "0".repeat(64)
    ))
    .unwrap();
    let mut catalog = catalog();
    catalog.add_lock(&lock);
    let open = |address: &str| {
        let reader = in_docspace("sensor", "9.1.0", "sensor-api");
        resolve(&catalog, &reader, &parse(address).unwrap())
            .map(|target| target.unwrap().url(None, None))
    };
    assert_eq!(open("leaf://radio-guide").unwrap(), "/beacon/11.1.0/radio-guide/");
    assert_eq!(open("leaf://sensor-api").unwrap(), "/sensor/9.1.0/sensor-api/");
    assert_eq!(open("leaf://bootloader-guide").unwrap(), "/platform/latest/bootloader-guide/");
}

#[test]
fn a_reader_on_latest_stays_on_latest() {
    for (rule, address, url) in [
        ("same docspace", "leaf://bootloader-guide", "/sensor/latest/bootloader-guide/"),
        ("space without version", "space://sensor", "/sensor/latest/"),
        ("a written version is kept", "space://sensor@9.1.0", "/sensor/9.1.0/"),
        ("uses keeps its version", "leaf://clock-api", "/platform/6.0/clock-api/"),
    ] {
        let reader = reader(SENSOR);
        let reference = parse(address).unwrap();
        let target = resolve(&catalog(), &reader, &reference).unwrap().unwrap();
        assert_eq!(
            target.kept_on_latest(&reader, &reference).url(None, None),
            url,
            "{rule}: {address}"
        );
    }
}
