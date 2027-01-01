use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use docbinder_model::{Id, Version};
use percent_encoding::percent_decode_str;

use crate::docs::{self, Place};
use crate::failure::Failure;
use crate::frame::Frame;
use crate::{Store, assets};

/// Serves every page and file of the docs in `store`.
pub fn router<S: Store>(store: S) -> Router {
    Router::new().fallback(get(serve::<S>)).with_state(Arc::new(store))
}

async fn serve<S: Store>(State(store): State<Arc<S>>, uri: Uri) -> Response {
    let path = uri.path();
    match route(store.as_ref(), path).await {
        Ok(response) => response,
        Err(Failure::NotFound) => not_found(store.as_ref(), path).await,
        Err(Failure::Broken(problem)) => broken(path, &problem),
    }
}

async fn route<S: Store>(store: &S, path: &str) -> Result<Response, Failure> {
    let segments = segments(path).ok_or(Failure::NotFound)?;
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    match segments.as_slice() {
        [""] => docs::home(store.site().await?.as_ref()),
        ["assets", "site.css"] => Ok(assets::style()),
        ["assets", "site.js"] => Ok(assets::script()),
        ["assets", package, path @ ..] => assets::file(store, package, &path.join("/")).await,
        ["d", docleaf, version] => {
            let (docleaf, version) = (id(docleaf)?, number(version)?);
            Ok(redirect(StatusCode::PERMANENT_REDIRECT, &format!("/d/{docleaf}/{version}/")))
        }
        ["d", docleaf, version, page @ ..] => {
            let place = Place::Standalone { docleaf: id(docleaf)?, version: number(version)? };
            docs::docleaf(store, place, &page.join("/"), path).await
        }
        [docspace, version] => {
            let (docspace, version) = (id(docspace)?, shown(version)?);
            Ok(redirect(StatusCode::PERMANENT_REDIRECT, &format!("/{docspace}/{version}/")))
        }
        [docspace, version, ""] => docs::docspace(store, &id(docspace)?, &shown(version)?).await,
        [docspace, version, docleaf] => {
            let (docspace, version) = (id(docspace)?, shown(version)?);
            Ok(redirect(
                StatusCode::PERMANENT_REDIRECT,
                &format!("/{docspace}/{version}/{}/", id(docleaf)?),
            ))
        }
        [docspace, version, docleaf, page @ ..] => {
            let place = Place::Docspace {
                id: id(docspace)?,
                shown: shown(version)?,
                docleaf: id(docleaf)?,
            };
            docs::docleaf(store, place, &page.join("/"), path).await
        }
        _ => Err(Failure::NotFound),
    }
}

fn segments(path: &str) -> Option<Vec<String>> {
    path.strip_prefix('/')?
        .split('/')
        .map(|segment| {
            let decoded = percent_decode_str(segment).decode_utf8().ok()?;
            (!decoded.contains('/')).then(|| decoded.into_owned())
        })
        .collect()
}

fn id(segment: &str) -> Result<Id, Failure> {
    Id::new(segment).map_err(|_| Failure::NotFound)
}

fn number(segment: &str) -> Result<Version, Failure> {
    Version::new(segment).map_err(|_| Failure::NotFound)
}

fn shown(segment: &str) -> Result<docs::Shown, Failure> {
    if segment == "latest" {
        Ok(docs::Shown::Latest)
    } else {
        number(segment).map(docs::Shown::Exact)
    }
}

pub(crate) fn redirect(status: StatusCode, location: &str) -> Response {
    (status, [(header::LOCATION, location)]).into_response()
}

async fn not_found<S: Store>(store: &S, path: &str) -> Response {
    let menu = async {
        let segments = segments(path)?;
        let [docspace, version, ..] = segments.as_slice() else { return None };
        docs::docspace_menu(store, &id(docspace).ok()?, &shown(version).ok()?).await.ok()
    };
    let (docspace, menu) = menu.await.unzip();
    Frame {
        title: "Page not found".to_owned(),
        docspace,
        menu: menu.unwrap_or_default(),
        content: "<h1>Page not found</h1>\n<p>There is nothing at this address. <a href=\"/\">See all docspaces</a>.</p>\n".to_owned(),
        ..Frame::default()
    }
    .respond(StatusCode::NOT_FOUND)
}

fn broken(path: &str, problem: &str) -> Response {
    eprintln!("cannot show {path}: {problem}");
    Frame {
        title: "Something went wrong".to_owned(),
        content: "<h1>Something went wrong</h1>\n<p>This page cannot be shown right now.</p>\n"
            .to_owned(),
        ..Frame::default()
    }
    .respond(StatusCode::INTERNAL_SERVER_ERROR)
}
