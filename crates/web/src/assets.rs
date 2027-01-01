use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use docbinder_model::Sha256;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::Store;
use crate::failure::Failure;
use crate::package::Package;

const STYLE: &str = include_str!("../assets/site.css");
const SCRIPT: &str = include_str!("../assets/site.js");

const KEPT_IN_URLS: &AsciiSet =
    &NON_ALPHANUMERIC.remove(b'/').remove(b'.').remove(b'-').remove(b'_').remove(b'~');

pub(crate) fn url(package: &Sha256, path: &str) -> String {
    format!("/assets/{package}/{}", utf8_percent_encode(path, KEPT_IN_URLS))
}

pub(crate) fn style() -> Response {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], STYLE).into_response()
}

pub(crate) fn script() -> Response {
    let headers = [
        (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    (headers, SCRIPT).into_response()
}

pub(crate) async fn file<S: Store>(
    store: &S,
    package: &str,
    path: &str,
) -> Result<Response, Failure> {
    let package = Package::new(store, Sha256::new(package).map_err(|_| Failure::NotFound)?);
    let name = format!("assets/{path}");
    if store.file(&package.hash, "manifest.json").await?.is_none()
        || !package.manifest().await?.files.contains_key(&name)
    {
        return Err(Failure::NotFound);
    }
    let contents = store
        .file(&package.hash, &name)
        .await?
        .ok_or_else(|| Failure::Broken(format!("package {} has no {name}", package.hash)))?;
    let headers = [
        (header::CONTENT_TYPE, content_type(path)),
        (header::CONTENT_SECURITY_POLICY, "script-src 'none'; sandbox"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
    ];
    Ok((StatusCode::OK, headers, contents).into_response())
}

fn content_type(path: &str) -> &'static str {
    let extension = path.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension.to_ascii_lowercase().as_str() {
        "avif" => "image/avif",
        "gif" => "image/gif",
        "jpeg" | "jpg" => "image/jpeg",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}
