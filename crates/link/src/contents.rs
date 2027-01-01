use std::collections::{BTreeMap, BTreeSet};

use docbinder_model::{Id, Nav, PageId, Ref, Xref, XrefPage, XrefSymbol};

use crate::similar::{closest, did_you_mean, join};

/// What links can open inside a docleaf, read from its `xref.json` and `nav.json`.
#[derive(Debug, Clone)]
pub struct Contents {
    xref: Xref,
    first_page: Option<PageId>,
    page_names: BTreeMap<PageId, usize>,
    symbol_names: BTreeMap<String, Vec<usize>>,
}

/// The page that a link opens, and the anchor on it, under their current names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub page: PageId,
    pub anchor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContentError {
    #[error("leaf://{docleaf} has no pages")]
    NoPages { docleaf: Id },
    #[error("page \"{page}\" does not exist in leaf://{docleaf}")]
    PageNotFound { docleaf: Id, page: PageId, similar: Vec<PageId> },
    #[error("anchor \"{anchor}\" does not exist in leaf://{docleaf}/{page}")]
    AnchorNotFound { docleaf: Id, page: PageId, anchor: String, similar: Option<String> },
    #[error("symbol \"{name}\" does not exist in leaf://{docleaf}")]
    SymbolNotFound { docleaf: Id, name: String, similar: Option<String> },
    #[error("symbol \"{name}\" of leaf://{docleaf} does not exist for chip \"{chip}\"")]
    ChipNotFound { docleaf: Id, name: String, chip: Id, chips: BTreeSet<Id> },
    #[error("symbol \"{name}\" is in leaf://{docleaf} {} times", .choices.len())]
    AmbiguousSymbol { docleaf: Id, name: String, choices: Vec<Ref> },
}

impl Contents {
    pub fn new(xref: Xref, nav: &Nav) -> Self {
        let mut page_names = BTreeMap::new();
        for (index, page) in xref.pages.iter().enumerate() {
            for name in page.aliases.iter().chain([&page.id]) {
                page_names.insert(name.clone(), index);
            }
        }
        let mut symbol_names: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, symbol) in xref.symbols.iter().enumerate() {
            symbol_names.entry(symbol.name.clone()).or_default().push(index);
        }
        let first_page = nav.items.first().map(|item| item.page.clone());
        Self { xref, first_page, page_names, symbol_names }
    }

    /// Finds what `reference`, which must point to this docleaf, opens in it.
    /// `None` means the home page of a docspace or an external URL.
    pub fn find(&self, reference: &Ref) -> Result<Option<Place>, ContentError> {
        match reference {
            Ref::Leaf { page, anchor, .. } | Ref::Space { leaf: Some(_), page, anchor, .. } => {
                self.page(page.as_ref(), anchor.as_deref()).map(Some)
            }
            Ref::Sym { name, chip, .. } => self.symbol(name, chip.as_ref()).map(Some),
            Ref::Space { leaf: None, .. } | Ref::External { .. } => Ok(None),
        }
    }

    fn page(&self, page: Option<&PageId>, anchor: Option<&str>) -> Result<Place, ContentError> {
        let name = page
            .or(self.first_page.as_ref())
            .ok_or_else(|| ContentError::NoPages { docleaf: self.xref.id.clone() })?;
        let page =
            self.page_names.get(name).map(|index| &self.xref.pages[*index]).ok_or_else(|| {
                ContentError::PageNotFound {
                    docleaf: self.xref.id.clone(),
                    page: name.clone(),
                    similar: self.similar_pages(name),
                }
            })?;
        let anchor = anchor.map(|anchor| self.anchor(page, anchor)).transpose()?;
        Ok(Place { page: page.id.clone(), anchor })
    }

    fn similar_pages(&self, written: &PageId) -> Vec<PageId> {
        let ids = || self.xref.pages.iter().map(|page| &page.id);
        let end = format!("/{written}");
        let in_directories: Vec<_> =
            ids().filter(|id| id.as_str().ends_with(&end)).cloned().collect();
        if !in_directories.is_empty() {
            return in_directories;
        }
        let similar = closest(written.as_str(), ids().map(PageId::as_str));
        ids().filter(|id| Some(id.as_str()) == similar).take(1).cloned().collect()
    }

    fn anchor(&self, page: &XrefPage, name: &str) -> Result<String, ContentError> {
        let current = page.anchors.iter().find(|anchor| anchor.id == name);
        let found = current.or_else(|| {
            page.anchors.iter().find(|anchor| anchor.aliases.iter().any(|alias| alias == name))
        });
        found.map(|anchor| anchor.id.clone()).ok_or_else(|| ContentError::AnchorNotFound {
            docleaf: self.xref.id.clone(),
            page: page.id.clone(),
            anchor: name.to_owned(),
            similar: closest(name, page.anchors.iter().map(|anchor| anchor.id.as_str()))
                .map(str::to_owned),
        })
    }

    fn symbol(&self, name: &str, chip: Option<&Id>) -> Result<Place, ContentError> {
        let docleaf = self.xref.id.clone();
        let Some(named) = self.symbol_names.get(name) else {
            return Err(ContentError::SymbolNotFound {
                docleaf,
                name: name.to_owned(),
                similar: closest(name, self.symbol_names.keys().map(String::as_str))
                    .map(str::to_owned),
            });
        };
        let named: Vec<_> = named.iter().map(|index| &self.xref.symbols[*index]).collect();
        let matching: Vec<_> = named
            .iter()
            .copied()
            .filter(|symbol| chip.is_none() || symbol.chip.as_ref() == chip)
            .collect();
        match (matching.as_slice(), chip) {
            ([symbol], _) => {
                Ok(Place { page: symbol.page.clone(), anchor: Some(symbol.anchor.clone()) })
            }
            ([], Some(chip)) => Err(ContentError::ChipNotFound {
                docleaf,
                name: name.to_owned(),
                chip: chip.clone(),
                chips: named.iter().filter_map(|symbol| symbol.chip.clone()).collect(),
            }),
            (several, _) => Err(ContentError::AmbiguousSymbol {
                docleaf,
                name: name.to_owned(),
                choices: several.iter().map(|symbol| self.exact_address(symbol, &named)).collect(),
            }),
        }
    }

    fn exact_address(&self, symbol: &XrefSymbol, same_name: &[&XrefSymbol]) -> Ref {
        let leaf = self.xref.id.clone();
        let is_only_one_for_its_chip =
            same_name.iter().filter(|other| other.chip == symbol.chip).count() == 1;
        if symbol.chip.is_some() && is_only_one_for_its_chip {
            Ref::Sym { leaf, name: symbol.name.clone(), chip: symbol.chip.clone() }
        } else {
            Ref::Leaf { leaf, page: Some(symbol.page.clone()), anchor: Some(symbol.anchor.clone()) }
        }
    }
}

impl ContentError {
    /// What to write instead, as a sentence for the author of the link.
    pub fn suggestion(&self) -> Option<String> {
        match self {
            Self::NoPages { .. } => None,
            Self::PageNotFound { similar, .. } => {
                did_you_mean(&similar.iter().map(PageId::as_str).collect::<Vec<_>>())
            }
            Self::AnchorNotFound { similar, .. } | Self::SymbolNotFound { similar, .. } => {
                did_you_mean(&similar.iter().map(String::as_str).collect::<Vec<_>>())
            }
            Self::ChipNotFound { chip, chips, .. } if chips.is_empty() => {
                Some(format!("remove ?chip={chip}, this symbol is not for a specific chip"))
            }
            Self::ChipNotFound { chips, .. } => {
                let chips: Vec<_> = chips.iter().map(|chip| format!("\"{chip}\"")).collect();
                Some(format!("it exists for {}", join(&chips, "and")))
            }
            Self::AmbiguousSymbol { choices, .. } => {
                let choices: Vec<_> = choices.iter().map(ToString::to_string).collect();
                Some(format!("use {}", join(&choices, "or")))
            }
        }
    }
}
