use suds_model::Ref;

use crate::parse;

const SITE_HOST: &str = "docs.silabs.com";

/// Whether `url` is a full URL of the docs website, which always opens the same
/// docspace.
pub fn is_site_url(url: &str) -> bool {
    path_on_site(url).is_some()
}

/// The address to write in place of a full URL of the docs website, when the
/// URL has the form `/<docspace>/<version>/<docleaf>/<page>`.
pub fn parse_site_url(url: &str) -> Option<Ref> {
    let (path, anchor) = split_at_any(path_on_site(url)?, "#");
    let segments: Vec<_> =
        split_at_any(path, "?").0.split('/').filter(|part| !part.is_empty()).collect();
    let address = match segments.as_slice() {
        [] | ["d"] => return None,
        ["d", docleaf] => format!("leaf://{docleaf}{anchor}"),
        ["d", docleaf, _, page @ ..] | [_, _, docleaf, page @ ..] => {
            format!("leaf://{}{anchor}", [&[*docleaf], page].concat().join("/"))
        }
        [docspace] | [docspace, "latest"] => format!("space://{docspace}"),
        [docspace, version] => format!("space://{docspace}@{version}"),
    };
    parse(&address).ok()
}

fn path_on_site(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    let (host, path) = split_at_any(rest, "/?#");
    let is_site = ["http", "https"].iter().any(|s| scheme.eq_ignore_ascii_case(s))
        && host.eq_ignore_ascii_case(SITE_HOST);
    is_site.then_some(path)
}

fn split_at_any<'a>(text: &'a str, separators: &str) -> (&'a str, &'a str) {
    text.split_at(text.find(|c| separators.contains(c)).unwrap_or(text.len()))
}
