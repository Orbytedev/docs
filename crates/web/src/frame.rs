use std::sync::LazyLock;

use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use minijinja::value::{Serde, Value};
use minijinja::{Environment, Output, State};
use serde::Serialize;

#[derive(Default, Serialize)]
pub(crate) struct Frame {
    pub(crate) title: String,
    pub(crate) description: Option<String>,
    pub(crate) docspace: Option<Entry>,
    pub(crate) menu: Vec<Entry>,
    pub(crate) breadcrumb: Vec<Entry>,
    pub(crate) toc: Vec<Section>,
    pub(crate) previous: Option<Entry>,
    pub(crate) next: Option<Entry>,
    pub(crate) content: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Entry {
    pub(crate) title: String,
    pub(crate) href: Option<String>,
    pub(crate) current: bool,
    pub(crate) children: Vec<Entry>,
}

impl Entry {
    pub(crate) fn link(title: impl Into<String>, href: impl Into<String>) -> Self {
        Self { title: title.into(), href: Some(href.into()), ..Self::default() }
    }

    pub(crate) fn text(title: impl Into<String>) -> Self {
        Self { title: title.into(), ..Self::default() }
    }
}

#[derive(Serialize)]
pub(crate) struct Section {
    pub(crate) level: u8,
    pub(crate) anchor: String,
    pub(crate) title: String,
}

static TEMPLATES: LazyLock<Environment<'static>> = LazyLock::new(|| {
    let mut templates = Environment::new();
    templates.set_formatter(escape);
    templates
        .add_template("page.html", include_str!("../templates/page.html"))
        .expect("the template is valid");
    templates
});

fn escape(
    out: &mut Output<'_>,
    _: &mut State<'_, '_>,
    value: &Value,
) -> Result<(), minijinja::Error> {
    if value.is_safe() || value.is_none() || value.is_undefined() {
        write!(out, "{value}")?;
        return Ok(());
    }
    out.write_str(&escaped(&value.to_string()))?;
    Ok(())
}

pub(crate) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

impl Frame {
    pub(crate) fn respond(self, status: StatusCode) -> Response {
        let rendered =
            TEMPLATES.get_template("page.html").and_then(|template| template.render(Serde(&self)));
        match rendered {
            Ok(page) => (status, Html(page)).into_response(),
            Err(error) => {
                eprintln!("cannot render a page: {error}");
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            }
        }
    }
}
