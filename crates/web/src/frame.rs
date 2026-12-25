use std::fmt::Write as _;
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
    for c in value.to_string().chars() {
        match c {
            '&' => out.write_str("&amp;")?,
            '<' => out.write_str("&lt;")?,
            '>' => out.write_str("&gt;")?,
            '"' => out.write_str("&quot;")?,
            '\'' => out.write_str("&#39;")?,
            _ => out.write_char(c)?,
        }
    }
    Ok(())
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
