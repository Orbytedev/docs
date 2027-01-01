use docbinder_model::{Id, InvalidValue, PageId, Ref, Version};
use percent_encoding::percent_decode_str;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AddressError {
    #[error("not a leaf://, space:// or sym:// address")]
    NotInternal,
    /// Doxygen leaves `[x](leaf:name)` as plain text, so this form is never allowed.
    #[error("write {0}:// with two slashes")]
    MissingSlashes(&'static str),
    #[error(transparent)]
    Invalid(#[from] InvalidValue),
    #[error("the part after # is empty, has spaces or is not UTF-8")]
    BadAnchor,
    #[error("a docleaf is needed before the anchor")]
    AnchorWithoutDocleaf,
    #[error("write a symbol as sym://<docleaf>/<name>")]
    BadSymbol,
    #[error("unknown option {0:?}: only sym:// takes one, ?chip=<chip>")]
    UnknownOption(String),
}

/// Reads a `leaf://`, `space://` or `sym://` address.
///
/// Anything else is [`AddressError::NotInternal`]; the caller decides whether
/// it is a relative path or an external URL.
pub fn parse(address: &str) -> Result<Ref, AddressError> {
    let Some((scheme, rest)) = address.split_once(':') else {
        return Err(AddressError::NotInternal);
    };
    let scheme = match scheme {
        "leaf" => "leaf",
        "space" => "space",
        "sym" => "sym",
        _ => return Err(AddressError::NotInternal),
    };
    let rest = rest.strip_prefix("//").ok_or(AddressError::MissingSlashes(scheme))?;
    match scheme {
        "leaf" => leaf(rest),
        "space" => space(rest),
        _ => sym(rest),
    }
}

fn leaf(rest: &str) -> Result<Ref, AddressError> {
    let (path, anchor) = split_anchor(rest)?;
    let (leaf, page) = split_page(path)?;
    Ok(Ref::Leaf { leaf, page, anchor })
}

fn space(rest: &str) -> Result<Ref, AddressError> {
    let (path, anchor) = split_anchor(rest)?;
    let (space, path) = path.split_once('/').unwrap_or((path, ""));
    let (space, version) = match space.split_once('@') {
        Some((space, version)) => (space, Some(Version::new(version)?)),
        None => (space, None),
    };
    let space = Id::new(space)?;
    let (leaf, page) = if path.is_empty() {
        (None, None)
    } else {
        let (leaf, page) = split_page(path)?;
        (Some(leaf), page)
    };
    if leaf.is_none() && anchor.is_some() {
        return Err(AddressError::AnchorWithoutDocleaf);
    }
    Ok(Ref::Space { space, version, leaf, page, anchor })
}

fn sym(rest: &str) -> Result<Ref, AddressError> {
    let (path, query) = match rest.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (rest, None),
    };
    let (leaf, name) = path.split_once('/').ok_or(AddressError::BadSymbol)?;
    if name.is_empty() || name.contains(|c: char| c.is_whitespace() || matches!(c, '/' | '#')) {
        return Err(AddressError::BadSymbol);
    }
    let chip = match query {
        Some(query) => {
            let chip = query
                .strip_prefix("chip=")
                .ok_or_else(|| AddressError::UnknownOption(format!("?{query}")))?;
            Some(Id::new(chip)?)
        }
        None => None,
    };
    let name = percent_decode_str(name).decode_utf8().map_err(|_| AddressError::BadSymbol)?;
    Ok(Ref::Sym { leaf: Id::new(leaf)?, name: name.into_owned(), chip })
}

fn split_anchor(rest: &str) -> Result<(&str, Option<String>), AddressError> {
    let (path, anchor) = match rest.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor)),
        None => (rest, None),
    };
    if let Some((_, query)) = path.split_once('?') {
        return Err(AddressError::UnknownOption(format!("?{query}")));
    }
    Ok((path, anchor.map(decode_anchor).transpose()?))
}

/// Reads the part of a link after `#`, where `%C3%A0` and `à` are the same. A space
/// must be written as `%20`.
pub fn decode_anchor(anchor: &str) -> Result<String, AddressError> {
    if anchor.is_empty() || anchor.contains(char::is_whitespace) {
        return Err(AddressError::BadAnchor);
    }
    let anchor = percent_decode_str(anchor).decode_utf8().map_err(|_| AddressError::BadAnchor)?;
    Ok(anchor.into_owned())
}

fn split_page(path: &str) -> Result<(Id, Option<PageId>), InvalidValue> {
    let (leaf, page) = path.split_once('/').unwrap_or((path, ""));
    let page = if page.is_empty() { None } else { Some(PageId::new(page)?) };
    Ok((Id::new(leaf)?, page))
}
