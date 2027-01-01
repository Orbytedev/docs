mod support;

use docbinder_model::{Id, Version};

use axum::http::StatusCode;
use serde_json::json;
use support::{Leaf, MemoryStore, config, examples_site, page};

const SENSOR: &str = "/sensor/9.1.0/bootloader-guide";

#[tokio::test]
async fn the_home_page_lists_the_docspaces() {
    let home = examples_site().page("/").await;
    assert_eq!(home.header("content-type"), Some("text/html; charset=utf-8"));
    for href in ["/sensor/latest/", "/gateway/latest/", "/sensor/9.1.0/", "/gateway/12.0.0/"] {
        assert!(home.body.contains(&format!("href=\"{href}\"")), "{href}");
    }
}

#[tokio::test]
async fn an_empty_site_says_so() {
    let home = MemoryStore::default().page("/").await;
    assert!(home.body.contains("No docspace is published yet."));
}

#[tokio::test]
async fn the_home_lists_the_docleafs_added_to_it() {
    let mut store = MemoryStore::default();
    let version = Version::new("1.0").unwrap();
    store.site.add_to_home(Id::new("guide").unwrap(), version, "A <guide>".to_owned());
    let home = store.page("/").await;
    assert!(home.body.contains("<a href=\"/d/guide/1.0/\">A &lt;guide&gt;</a>"), "{}", home.body);
    assert!(!home.body.contains("No docspace is published yet."), "{}", home.body);
}

#[tokio::test]
async fn the_home_of_a_docspace_shows_the_whole_menu() {
    let home = examples_site().page("/sensor/9.1.0/").await;
    let menu = home.part("menu");
    for text in ["Bootloading", "API reference", "Bootloader guide", "Sensor API", "Network"] {
        assert!(menu.contains(text), "{text}: {menu}");
    }
    for href in ["bootloader-guide/", "bootloader-guide/02-format", "sensor-api/network"] {
        assert!(menu.contains(&format!("href=\"/sensor/9.1.0/{href}\"")), "{href}: {menu}");
    }
}

#[tokio::test]
async fn a_menu_group_can_be_closed_and_starts_open() {
    let page = examples_site().page(&format!("{SENSOR}/02-format")).await;
    let menu = page.part("menu");
    for title in ["Bootloading", "API reference"] {
        let group = format!("<details open>\n<summary>{title}</summary>");
        assert!(menu.contains(&group), "{title}: {menu}");
    }
}

#[tokio::test]
async fn a_docleaf_opens_its_first_page() {
    let store = examples_site();
    let first = store.page(&format!("{SENSOR}/")).await;
    assert!(first.body.contains("<title>Overview"), "{}", first.body);
    assert!(first.body.contains("The bootloader checks an upgrade image"));
}

#[tokio::test]
async fn a_page_has_the_menu_breadcrumb_contents_and_neighbours() {
    let page = examples_site().page(&format!("{SENSOR}/02-format")).await;
    assert!(page.body.contains("<html lang=\"en\">"));
    assert!(page.body.contains("name=\"viewport\""));
    assert!(page.body.contains("href=\"/assets/site.css\""));
    assert_eq!(page.body.matches("<script").count(), 1);
    assert!(page.body.contains("<script defer src=\"/assets/site.js\"></script>"));

    let menu = page.part("menu");
    assert!(menu.contains(&format!("href=\"{SENSOR}/02-format\" aria-current=\"page\"")));
    assert!(menu.contains(&format!("href=\"{SENSOR}/01-overview\"")));
    assert!(menu.contains("href=\"/sensor/9.1.0/sensor-api/\""));
    assert!(!menu.contains("sensor-api/network"), "only the open docleaf shows its pages");

    let breadcrumb = page.part("breadcrumb");
    for part in ["href=\"/\"", "href=\"/sensor/9.1.0/\"", "Bootloading", "Bootloader guide"] {
        assert!(breadcrumb.contains(part), "{part}: {breadcrumb}");
    }
    assert!(breadcrumb.contains("File format"));

    assert!(page.part("toc").contains("href=\"#header\">Header</a>"));

    let pager = page.part("pager");
    assert!(pager.contains(&format!("rel=\"prev\" href=\"{SENSOR}/01-overview\"")), "{pager}");
    assert!(pager.contains("rel=\"next\" href=\"/sensor/9.1.0/sensor-api/network\""), "{pager}");
}

#[tokio::test]
async fn the_first_and_last_pages_have_one_neighbour() {
    let store = examples_site();
    let first = store.page(&format!("{SENSOR}/01-overview")).await;
    assert!(!first.part("pager").contains("rel=\"prev\""));
    let last = store.page("/sensor/9.1.0/sensor-api/network").await;
    assert!(!last.part("pager").contains("rel=\"next\""));
}

#[tokio::test]
async fn a_shared_docleaf_stays_in_the_docspace_being_read() {
    let store = examples_site();
    for (space, version, other_group, own_group) in [
        ("sensor", "9.1.0", "Guides", "API reference"),
        ("gateway", "12.0.0", "API reference", "Guides"),
    ] {
        let base = format!("/{space}/{version}/bootloader-guide");
        let page = store.page(&format!("{base}/01-overview")).await;
        let menu = page.part("menu");
        assert!(menu.contains(own_group) && !menu.contains(other_group), "{menu}");
        let link = format!("<a href=\"{base}/02-format\">File format</a>");
        assert!(page.body.contains(&link), "{}", page.body);
        let header = format!("<a href=\"{base}/02-format#header\">File format</a>");
        assert!(page.body.contains(&header), "{}", page.body);
    }
}

#[tokio::test]
async fn links_to_other_docleafs_open_the_docspace_that_has_them() {
    let page = examples_site().page(&format!("{SENSOR}/01-overview")).await;
    for link in [
        "href=\"/gateway/12.0.0/network-guide/networks\">Gateway networks</a>",
        "href=\"/sensor/9.1.0/\">Sensor docs</a>",
        "href=\"/sensor/9.1.0/sensor-api/network#example_network_start\">",
    ] {
        assert!(page.body.contains(link), "{link}: {}", page.body);
    }
}

#[tokio::test]
async fn latest_keeps_the_reader_on_latest() {
    let store = examples_site();
    let page = store.page("/sensor/latest/bootloader-guide/01-overview").await;
    assert!(page.body.contains("href=\"/sensor/latest/bootloader-guide/02-format\""));
    assert!(page.part("menu").contains("href=\"/sensor/latest/sensor-api/\""));
    store.page("/sensor/latest/").await;
    store.page("/sensor/latest/bootloader-guide/").await;
}

#[tokio::test]
async fn a_path_without_its_last_slash_is_redirected() {
    let store = examples_site();
    for path in ["/sensor/9.1.0", "/sensor/latest/bootloader-guide", "/d/network-guide/12.0.0"] {
        let response = store.get(path).await;
        assert_eq!(response.status, StatusCode::PERMANENT_REDIRECT, "{path}");
        assert_eq!(response.header("location"), Some(format!("{path}/").as_str()));
    }
}

#[tokio::test]
async fn a_docleaf_can_be_read_without_a_docspace() {
    let store = examples_site();
    let page = store.page("/d/bootloader-guide/0.2/01-overview").await;
    assert!(page.body.contains("href=\"/d/bootloader-guide/0.2/02-format\">File format</a>"));
    assert!(page.body.contains("href=\"/gateway/latest/network-guide/networks\""), "{}", page.body);
    assert!(page.part("menu").contains("href=\"/d/bootloader-guide/0.2/02-format\""));
    let first = store.page("/d/bootloader-guide/0.2/").await;
    assert!(first.body.contains("<title>Overview"));
}

#[tokio::test]
async fn what_does_not_exist_gives_a_404_page_in_the_same_frame() {
    let store = examples_site();
    for path in [
        "/nothing",
        "/nothing/1/",
        "/sensor/1.0.0/",
        "/sensor/9.1.0/nothing/",
        "/sensor/9.1.0/network-guide/networks",
        "/sensor/9.1.0/bootloader-guide/09-missing",
        "/sensor/9.1.0/bootloader-guide/02-format/",
        "/d/nothing/1/",
        "/d/bootloader-guide/9/",
    ] {
        let response = store.get(path).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
        assert!(response.body.contains("Page not found"), "{path}: {}", response.body);
        assert!(response.body.contains("href=\"/assets/site.css\""), "{path}");
    }
    let inside = store.get("/sensor/9.1.0/bootloader-guide/09-missing").await;
    assert!(inside.part("menu").contains("Bootloading"));
}

#[tokio::test]
async fn a_store_that_fails_gives_an_error_page_without_details() {
    let store = MemoryStore { fails: true, ..examples_site() };
    let response = store.get("/").await;
    assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(response.body.contains("Something went wrong"));
    assert!(!response.body.contains("database"));
}

#[tokio::test]
async fn a_page_missing_from_its_package_is_an_error_not_a_blank_page() {
    let mut store = examples_site();
    for files in store.packages.values_mut() {
        files.remove("html/02-format.html");
    }
    let response = store.get(&format!("{SENSOR}/02-format")).await;
    assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn versions_are_listed_newest_first_by_their_numbers() {
    let mut store = MemoryStore::default();
    store.add_package(Leaf::new(
        &config("guide", "1", "Guide", ""),
        json!([page("start", "Start", vec![])]),
    ));
    for version in ["1.9", "12.0.0", "1.10", "9.1.0"] {
        store.release(&format!(
            "schema: 1\nid: product\nversion: \"{version}\"\nowner: team\nnav:\n  - {{ leaf: guide, version: \"1\" }}\n"
        ));
    }
    let body = store.page("/").await.body;
    let at = |version: &str| body.find(&format!("href=\"/product/{version}/\"")).unwrap();
    let order = [at("12.0.0"), at("9.1.0"), at("1.10"), at("1.9")];
    assert!(order.is_sorted(), "{body}");
}

#[tokio::test]
async fn a_page_that_is_not_in_the_menu_has_no_neighbours() {
    let mut store = MemoryStore::default();
    for id in ["first", "middle", "last"] {
        let mut leaf = Leaf::new(
            &config(id, "1", id, ""),
            json!([page("start", "Start", vec![]), page("hidden", "Hidden", vec![])]),
        );
        leaf.nav.items.truncate(1);
        store.add_package(leaf);
    }
    store.release(
        "schema: 1\nid: product\nversion: \"1\"\nowner: team\nnav:\n  - { leaf: first, version: \"1\" }\n  - { leaf: middle, version: \"1\" }\n  - { leaf: last, version: \"1\" }\n",
    );
    let hidden = store.page("/product/1/middle/hidden").await;
    assert!(!hidden.body.contains("class=\"pager\""), "{}", hidden.body);
}
