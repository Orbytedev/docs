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
    #[error("aliases {first} and {second} are the same anchor but point to different ones")]
    Conflict { first: PageAddress, second: PageAddress },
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
/// An alias may point to another alias, and an anchor alias may use an old name
/// of its page. On error, every bad alias is returned and `pages` is left
/// unchanged.
pub fn apply_aliases(
    aliases: &BTreeMap<PageAddress, PageAddress>,
    pages: &mut [XrefPage],
) -> Result<(), Vec<AliasError>> {
    let mut errors = Vec::new();
    let page_names = current_page_names(aliases, pages, &mut errors);
    let anchor_names = current_anchor_names(aliases, pages, &page_names, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }
    for (old, current) in page_names.iter().chain(&anchor_names) {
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

type Names = BTreeMap<PageAddress, PageAddress>;

fn current_page_names(aliases: &Names, pages: &[XrefPage], errors: &mut Vec<AliasError>) -> Names {
    let mut names = Names::new();
    for (old, new) in aliases.iter().filter(|(old, _)| old.anchor().is_none()) {
        let current = if new.anchor().is_some() {
            Err(AliasError::KindChanged { old: old.clone(), new: new.clone() })
        } else {
            follow(aliases, pages, old, new, old)
        };
        match current {
            Ok(current) => {
                names.insert(old.clone(), current);
            }
            Err(error) => errors.push(error),
        }
    }
    names
}

fn current_anchor_names(
    aliases: &Names,
    pages: &[XrefPage],
    page_names: &Names,
    errors: &mut Vec<AliasError>,
) -> Names {
    let on_current_page = |address: &PageAddress| {
        page_names
            .get(&address.without_anchor())
            .map_or_else(|| address.clone(), |page| address.on_page(page))
    };
    let mut anchors = Names::new();
    let mut written: BTreeMap<PageAddress, &PageAddress> = BTreeMap::new();
    for (old, new) in aliases.iter().filter(|(old, _)| old.anchor().is_some()) {
        let (current_old, current_new) = (on_current_page(old), on_current_page(new));
        if new.anchor().is_none() {
            errors.push(AliasError::KindChanged { old: old.clone(), new: new.clone() });
        } else if current_old.page() != current_new.page() {
            errors.push(AliasError::PageChanged { old: old.clone(), new: new.clone() });
        } else if let Some(first) = written.get(&current_old) {
            if anchors.get(&current_old) != Some(&current_new) {
                errors.push(AliasError::Conflict { first: (*first).clone(), second: old.clone() });
            }
        } else {
            anchors.insert(current_old.clone(), current_new);
            written.insert(current_old, old);
        }
    }

    let mut names = Names::new();
    for (old, new) in &anchors {
        match follow(&anchors, pages, old, new, written[old]) {
            Ok(current) => {
                names.insert(old.clone(), current);
            }
            Err(error) => errors.push(error),
        }
    }
    names
}

fn follow(
    aliases: &Names,
    pages: &[XrefPage],
    old: &PageAddress,
    new: &PageAddress,
    written: &PageAddress,
) -> Result<PageAddress, AliasError> {
    if exists(pages, old) {
        return Err(AliasError::NameInUse { old: written.clone() });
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
            old: written.clone(),
            missing: name.clone(),
        })?;
    }
    Ok(name.clone())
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
