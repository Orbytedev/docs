mod support;

use axum::http::StatusCode;
use support::examples_site;

#[tokio::test]
async fn an_old_page_name_is_redirected_to_the_new_one() {
    let store = examples_site();
    for (base, status) in [
        ("/sensor/9.1.0/bootloader-guide", StatusCode::PERMANENT_REDIRECT),
        ("/d/bootloader-guide/0.2", StatusCode::PERMANENT_REDIRECT),
        ("/gateway/latest/bootloader-guide", StatusCode::TEMPORARY_REDIRECT),
    ] {
        let response = store.get(&format!("{base}/old-format")).await;
        assert_eq!(response.status, status, "{base}");
        assert_eq!(response.header("location"), Some(format!("{base}/02-format").as_str()));
    }
}

#[tokio::test]
async fn an_old_anchor_name_still_points_to_its_place() {
    let page = examples_site().page("/sensor/9.1.0/bootloader-guide/02-format").await;
    assert!(
        page.body.contains("<span class=\"anchor-alias\" id=\"head\"></span><h2 id=\"header\">"),
        "{}",
        page.body
    );
}
