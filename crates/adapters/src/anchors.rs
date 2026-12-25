use std::collections::BTreeSet;

use comrak::Anchorizer;

#[derive(Default)]
pub(crate) struct Used(BTreeSet<String>);

impl Used {
    pub(crate) fn heading(&mut self, title: &str) -> String {
        let slug = Anchorizer::new().anchorize(title);
        self.unique(if slug.contains(char::is_alphanumeric) { &slug } else { "section" })
    }

    pub(crate) fn unique(&mut self, name: &str) -> String {
        let numbered = (1..).map(|number| format!("{name}-{number}"));
        let mut names = std::iter::once(name.to_owned()).chain(numbered);
        let free = names.find(|name| !self.0.contains(name)).unwrap_or_default();
        self.0.insert(free.clone());
        free
    }
}
