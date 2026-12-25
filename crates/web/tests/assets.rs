mod support;

use axum::http::StatusCode;
use serde_json::json;
use support::{Leaf, MemoryStore, SVG, config, page};

fn store() -> (MemoryStore, String) {
    let mut store = MemoryStore::default();
    let image = json!({ "type": "image", "src": "img/a b#1.svg", "alt": "Diagram" });
    let mut leaf =
        Leaf::new(&config("guide", "1", "Guide", ""), json!([page("start", "Start", vec![image])]));
    leaf.assets.push(("img/a b#1.svg".to_owned(), SVG.as_bytes().to_vec()));
    let package = store.add_package(leaf);
    (store, format!("/assets/{}", package.as_str()))
}

#[tokio::test]
async fn an_image_is_loaded_from_the_hash_of_its_package() {
    let (store, base) = store();
    let page = store.page("/d/guide/1/start").await;
    let url = format!("{base}/img/a%20b%231.svg");
    assert!(page.body.contains(&format!("<img src=\"{url}\" alt=\"Diagram\">")), "{}", page.body);
    assert_eq!(store.get(&url).await.body, SVG);
}

#[tokio::test]
async fn a_docleaf_file_cannot_run_scripts() {
    let (store, base) = store();
    let svg = store.get(&format!("{base}/img/a%20b%231.svg")).await;
    assert_eq!(svg.status, StatusCode::OK);
    assert_eq!(svg.header("content-type"), Some("image/svg+xml"));
    assert_eq!(svg.header("content-security-policy"), Some("script-src 'none'; sandbox"));
    assert_eq!(svg.header("x-content-type-options"), Some("nosniff"));
}

#[tokio::test]
async fn the_style_of_the_frame_is_not_restricted() {
    let css = MemoryStore::default().get("/assets/site.css").await;
    assert_eq!(css.status, StatusCode::OK);
    assert_eq!(css.header("content-type"), Some("text/css; charset=utf-8"));
    assert_eq!(css.header("content-security-policy"), None);
    for rule in ["prefers-color-scheme: dark", ".note", ".tabs", ".symbol", ".hl-keyword"] {
        assert!(css.body.contains(rule), "{rule}");
    }
}

#[tokio::test]
async fn the_script_of_the_frame_is_served() {
    let script = MemoryStore::default().get("/assets/site.js").await;
    assert_eq!(script.status, StatusCode::OK);
    assert_eq!(script.header("content-type"), Some("text/javascript; charset=utf-8"));
    assert_eq!(script.header("x-content-type-options"), Some("nosniff"));
}

#[tokio::test]
async fn nothing_outside_the_assets_of_a_package_can_be_read() {
    let (mut store, base) = store();
    for files in store.packages.values_mut() {
        files.insert("assets/not-listed.png".to_owned(), b"secret".to_vec());
    }
    for path in [
        format!("{base}/../manifest.json"),
        format!("{base}/%2e%2e/manifest.json"),
        format!("{base}/..%2Fmanifest.json"),
        format!("{base}/img/..%2F..%2Fmanifest.json"),
        format!("{base}/%2Fetc%2Fpasswd"),
        format!("{base}/manifest.json"),
        format!("{base}/not-listed.png"),
        "/assets/..%2Fsite.css".to_owned(),
        format!("/assets/{}/img/a%20b%231.svg", "0".repeat(64)),
        "/d/guide/1/..%2F..%2Fmanifest.json".to_owned(),
        "/d/guide/1/%2e%2e/start".to_owned(),
        "/d/%2e%2e/1/".to_owned(),
        "//evil.example/1".to_owned(),
        "/%2F%2Fevil.example/1".to_owned(),
    ] {
        let response = store.get(&path).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}: {}", response.body);
        assert!(!response.body.contains("secret") && !response.body.contains("\"files\""));
    }
}
