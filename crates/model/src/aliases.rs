use std::collections::BTreeMap;

use crate::{PageAddress, XrefAnchor, XrefPage};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AliasError {
    #[error("alias {old} is the name of an existing {}", kind(.old))]
    NameInUse { old: PageAddress },
    #[error("alias {old} points to {missing}, which does not exist")]
    TargetNotFound { old: PageAddress, missing: PageAddress },
    #[error("alias {} never reaches {}: {}", .chain[0], kind_with_article(&.chain[0]), join(.chain))]
    Loop { chain: Vec<PageAddress> },
    #[error("alias {old} points to {new}: a page can only become a page, and an anchor an anchor")]
    KindChanged { old: PageAddress, new: PageAddress },
    #[error("alias {old} points to {new}: an anchor cannot move to another page")]
    PageChanged { old: PageAddress, new: PageAddress },
}

fn kind(address: &PageAddress) -> &'static str {
    if address.anchor().is_some() { "anchor" } else { "page" }
}

fn kind_with_article(address: &PageAddress) -> &'static str {
    if address.anchor().is_some() { "an anchor" } else { "a page" }
}

fn join(chain: &[PageAddress]) -> String {
    chain.iter().map(PageAddress::as_str).collect::<Vec<_>>().join(" -> ")
}

/// Records each old name from `docleaf.yaml` on the page or anchor it became.
///
/// An alias may point to another alias. On error, every bad alias is returned
/// and `pages` is left unchanged.
pub fn apply_aliases(
    aliases: &BTreeMap<PageAddress, PageAddress>,
    pages: &mut [XrefPage],
) -> Result<(), Vec<AliasError>> {
    let mut current_names = Vec::new();
    let mut errors = Vec::new();
    for (old, new) in aliases {
        match current_name(aliases, pages, old, new) {
            Ok(current) => current_names.push((old, current)),
            Err(error) => errors.push(error),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    for (old, current) in current_names {
        let Some(page) = find_page(pages, current) else { continue };
        let page = &mut pages[page];
        match (old.anchor(), current.anchor()) {
            (Some(old), Some(current)) => {
                for anchor in page.anchors.iter_mut().filter(|anchor| anchor.id == current) {
                    anchor.aliases.push(old.to_owned());
                }
            }
            _ => page.aliases.push(old.page()),
        }
    }
    Ok(())
}

fn current_name<'a>(
    aliases: &'a BTreeMap<PageAddress, PageAddress>,
    pages: &[XrefPage],
    old: &'a PageAddress,
    new: &'a PageAddress,
) -> Result<&'a PageAddress, AliasError> {
    if old.anchor().is_some() != new.anchor().is_some() {
        return Err(AliasError::KindChanged { old: old.clone(), new: new.clone() });
    }
    if old.anchor().is_some() && old.page() != new.page() {
        return Err(AliasError::PageChanged { old: old.clone(), new: new.clone() });
    }
    if exists(pages, old) {
        return Err(AliasError::NameInUse { old: old.clone() });
    }
    let mut chain = vec![old];
    let mut name = new;
    while !exists(pages, name) {
        let looped = chain.contains(&name);
        chain.push(name);
        if looped {
            return Err(AliasError::Loop { chain: chain.into_iter().cloned().collect() });
        }
        name = aliases.get(name).ok_or_else(|| AliasError::TargetNotFound {
            old: old.clone(),
            missing: name.clone(),
        })?;
    }
    Ok(name)
}

fn find_page(pages: &[XrefPage], address: &PageAddress) -> Option<usize> {
    let id = address.page();
    pages.iter().position(|page| page.id == id)
}

fn exists(pages: &[XrefPage], address: &PageAddress) -> bool {
    find_page(pages, address).is_some_and(|page| {
        let has = |id| pages[page].anchors.iter().any(|anchor: &XrefAnchor| anchor.id == id);
        address.anchor().is_none_or(has)
    })
}
