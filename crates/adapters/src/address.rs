use suds_link::AddressError;
use suds_model::{Ref, SourcePos};

use crate::Diagnostic;

const EXTERNAL_SCHEMES: &[&str] = &["http", "https", "mailto", "tel"];

pub(crate) struct BadTarget {
    pub(crate) message: String,
    pub(crate) suggestion: Option<&'static str>,
}

impl BadTarget {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), suggestion: None }
    }

    pub(crate) fn suggest(self, suggestion: &'static str) -> Self {
        Self { suggestion: Some(suggestion), ..self }
    }

    pub(crate) fn at(self, source: SourcePos) -> Diagnostic {
        let mut diagnostic = Diagnostic::error(source, self.message);
        diagnostic.suggestion = self.suggestion.map(str::to_owned);
        diagnostic
    }
}

pub(crate) fn read(url: &str) -> Result<Option<Ref>, BadTarget> {
    if url.is_empty() {
        return Err(BadTarget::new("the link has no address"));
    }
    match suds_link::parse(url) {
        Ok(target) => return Ok(Some(target)),
        Err(AddressError::NotInternal) => {}
        Err(error) => return Err(BadTarget::new(format!("{url:?}: {error}"))),
    }
    match scheme(url) {
        None => Ok(None),
        Some(scheme) if EXTERNAL_SCHEMES.iter().any(|s| scheme.eq_ignore_ascii_case(s)) => {
            Ok(Some(Ref::External { url: url.to_owned() }))
        }
        Some(scheme) => {
            Err(BadTarget::new(format!("{:?} links are not allowed", format!("{scheme}:"))))
        }
    }
}

pub(crate) fn scheme(url: &str) -> Option<&str> {
    let end = url.find([':', '/', '?', '#'])?;
    url[end..].starts_with(':').then_some(&url[..end])
}

pub(crate) fn site_url_warning(url: &str, source: &SourcePos) -> Option<Diagnostic> {
    suds_link::is_site_url(url).then(|| {
        let warning = Diagnostic::warning(
            source.clone(),
            "the link always opens docs.silabs.com, whatever docspace is being read",
        );
        match suds_link::parse_site_url(url) {
            Some(address) => warning.suggest(format!("use {address}")),
            None => warning,
        }
    })
}
