use suds_link::AddressError;
use suds_model::Ref;

use crate::escape::{escape, unescape};

pub(crate) const LINK_START: &str = "<a data-ref=\"";
pub(crate) const IMAGE_START: &str = "<img data-asset=\"";

/// Where a link goes in the docspace being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTarget {
    pub href: String,
    /// Title of the target, shown when the link has no text of its own.
    pub title: String,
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
        let reference =
            suds_link::parse(&address).map_err(|error| FillError::BadAddress { address, error })?;
        let target = resolve(&reference).map_err(FillError::Unresolved)?;
        let mut link = format!("<a href=\"{}\"", escape(&target.href));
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
