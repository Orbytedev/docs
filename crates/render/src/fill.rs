use docbinder_link::AddressError;
use docbinder_model::{Ref, XrefAnchor};

use crate::escape::{escape, unescape};

pub(crate) const LINK_START: &str = "<a data-ref=\"";
pub(crate) const IMAGE_START: &str = "<img data-asset=\"";

/// Where a link goes in the docspace being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTarget {
    pub href: String,
    /// Title of the target, shown when the link has no text of its own.
    pub title: String,
    /// Why the link opens nothing. The link is then marked and has no `href`.
    pub broken: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FillError<E> {
    #[error("cannot read the link address {address:?}: {error}")]
    BadAddress { address: String, error: AddressError },
    #[error(transparent)]
    Unresolved(E),
}

/// Gives every internal link in `html` the `href` that `resolve` picks.
///
/// `html` must come from [`html`](crate::html()). External links already have
/// their `href` and do not reach `resolve`.
pub fn fill_links<E>(
    html: &str,
    mut resolve: impl FnMut(&Ref) -> Result<LinkTarget, E>,
) -> Result<String, FillError<E>> {
    fill(html, LINK_START, |address, after| {
        let reference = docbinder_link::parse(&address)
            .map_err(|error| FillError::BadAddress { address, error })?;
        let target = resolve(&reference).map_err(FillError::Unresolved)?;
        let mut link = match &target.broken {
            Some(problem) => format!("<a class=\"broken-link\" title=\"{}\"", escape(problem)),
            None => format!("<a href=\"{}\"", escape(&target.href)),
        };
        if after.starts_with("></a>") {
            link += &format!(">{}", escape(&target.title));
            return Ok((link, 1));
        }
        Ok((link, 0))
    })
}

/// Gives every image in `html` the address that `url` returns for its path under
/// `assets/`.
///
/// `html` must come from [`html`](crate::html()).
pub fn fill_assets(html: &str, mut url: impl FnMut(&str) -> String) -> String {
    let filled = fill(html, IMAGE_START, |path, _| {
        Ok::<_, std::convert::Infallible>((format!("<img src=\"{}\"", escape(&url(&path))), 0))
    });
    match filled {
        Ok(html) => html,
    }
}

/// Keeps old anchor names working: puts an empty element for each alias before
/// the element that has the current name.
///
/// `html` must come from [`html`](crate::html()).
pub fn add_anchor_aliases(html: &str, anchors: &[XrefAnchor]) -> String {
    let mut html = html.to_owned();
    for anchor in anchors.iter().filter(|anchor| !anchor.aliases.is_empty()) {
        let attribute = format!(" id=\"{}\"", escape(&anchor.id));
        let start = html.find(&attribute).and_then(|found| html[..found].rfind('<'));
        if let Some(start) = start {
            let aliases: String = anchor
                .aliases
                .iter()
                .map(|alias| {
                    format!("<span class=\"anchor-alias\" id=\"{}\"></span>", escape(alias))
                })
                .collect();
            html.insert_str(start, &aliases);
        }
    }
    html
}

fn fill<E>(
    html: &str,
    start: &str,
    mut replace: impl FnMut(String, &str) -> Result<(String, usize), E>,
) -> Result<String, E> {
    let mut filled = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((before, found)) = rest.split_once(start) {
        let (value, after) = found.split_once('"').unwrap_or((found, ""));
        let (replacement, used) = replace(unescape(value), after)?;
        filled += before;
        filled += &replacement;
        rest = &after[used..];
    }
    Ok(filled + rest)
}
