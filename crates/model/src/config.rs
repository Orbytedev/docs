use std::collections::BTreeMap;

use indexmap::IndexMap;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Id, PageAddress, SchemaVersion, Version};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error(transparent)]
    Yaml(#[from] serde_saphyr::Error),
    #[error("docspace id \"{0}\" is used by the website, choose another one")]
    ReservedId(Id),
    #[error("docleaf {docleaf} appears in the menu with two versions: {first} and {second}")]
    ConflictingVersions { docleaf: Id, first: Version, second: Version },
}

/// Contents of `docleaf.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Docleaf {
    pub schema: SchemaVersion,
    pub id: Id,
    pub version: Version,
    pub title: String,
    /// Team that owns this docleaf.
    pub owner: Id,
    /// Docspace that holds the canonical URL, and the fallback target of links.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_docspace: Option<Id>,
    #[schemars(length(min = 1))]
    pub sources: Vec<Source>,
    /// Former names of pages and anchors, each with its new name, so that old
    /// links keep working. A page becomes a page, such as `old-format: 02-format`.
    /// An anchor stays on its page, such as
    /// `"02-format#head": "02-format#header"`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub aliases: BTreeMap<PageAddress, PageAddress>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Source {
    #[serde(rename = "type")]
    pub kind: SourceKind,
    /// Relative to `docleaf.yaml`. A directory for Markdown, a Doxyfile for
    /// Doxygen, a ditamap for DITA.
    pub path: String,
    /// Chip that this source documents. Links pick it with
    /// `sym://<docleaf>/<name>?chip=<chip>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chip: Option<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Markdown,
    Doxygen,
    Dita,
}

const RESERVED_DOCSPACE_IDS: [&str; 2] = ["assets", "d"];

/// Contents of `docspace.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Docspace {
    pub schema: SchemaVersion,
    /// Other than `assets` and `d`, which the website uses in URLs.
    #[schemars(extend("not" = { "enum": RESERVED_DOCSPACE_IDS }))]
    pub id: Id,
    pub version: Version,
    /// Team that approves upgrades of this docspace.
    pub owner: Id,
    /// Versions of other docspaces released together with this one. Links try
    /// them in the order written.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub uses: IndexMap<Id, Version>,
    pub nav: Vec<NavItem>,
}

/// An entry in the menu: a group of entries or a docleaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum NavItem {
    Group { title: String, items: Vec<NavItem> },
    Leaf { leaf: Id, version: Version },
}

/// The `id` in the text of `docleaf.yaml` or `docspace.yaml`, even when other
/// fields are wrong, so that a problem can name the file it is in.
pub fn id_in_yaml(text: &str) -> Option<Id> {
    #[derive(Deserialize)]
    struct OnlyId {
        id: Id,
    }
    serde_saphyr::from_str::<OnlyId>(text).ok().map(|found| found.id)
}

impl Docleaf {
    pub fn from_yaml(text: &str) -> Result<Self, ConfigError> {
        Ok(serde_saphyr::from_str(text)?)
    }

    /// The chip of the whole docleaf: `None` unless every source has the same one.
    pub fn chip(&self) -> Option<&Id> {
        let (first, rest) = self.sources.split_first()?;
        let chip = first.chip.as_ref()?;
        rest.iter().all(|source| source.chip.as_ref() == Some(chip)).then_some(chip)
    }

    /// Whether another Doxygen source may have a symbol that a `sym://` link to
    /// this source also finds.
    pub fn shares_symbols(&self, source: &Source) -> bool {
        let found = self.sources.iter().filter(|other| {
            other.kind == SourceKind::Doxygen
                && (source.chip.is_none() || other.chip == source.chip)
        });
        found.count() > 1
    }

    /// What goes before the page IDs of a source: its chip when the docleaf has
    /// at least two different chips, so that pages of the same name stay apart.
    pub fn page_prefix<'a>(&self, source: &'a Source) -> Option<&'a Id> {
        let mut chips = self.sources.iter().filter_map(|source| source.chip.as_ref());
        let first = chips.next()?;
        if chips.any(|chip| chip != first) { source.chip.as_ref() } else { None }
    }
}

impl Docspace {
    /// Reads `docspace.yaml` and checks that each docleaf has a single version.
    pub fn from_yaml(text: &str) -> Result<Self, ConfigError> {
        let docspace: Self = serde_saphyr::from_str(text)?;
        if RESERVED_DOCSPACE_IDS.contains(&docspace.id.as_str()) {
            return Err(ConfigError::ReservedId(docspace.id));
        }
        docspace.docleafs()?;
        Ok(docspace)
    }

    /// Every docleaf in the menu, at any depth, with its version.
    pub fn docleafs(&self) -> Result<BTreeMap<Id, Version>, ConfigError> {
        docleafs_in(&self.nav)
    }
}

pub(crate) fn docleafs_in(nav: &[NavItem]) -> Result<BTreeMap<Id, Version>, ConfigError> {
    fn collect(items: &[NavItem], found: &mut BTreeMap<Id, Version>) -> Result<(), ConfigError> {
        for item in items {
            match item {
                NavItem::Group { items, .. } => collect(items, found)?,
                NavItem::Leaf { leaf, version } => {
                    let first = found.entry(leaf.clone()).or_insert_with(|| version.clone());
                    if first != version {
                        return Err(ConfigError::ConflictingVersions {
                            docleaf: leaf.clone(),
                            first: first.clone(),
                            second: version.clone(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    let mut found = BTreeMap::new();
    collect(nav, &mut found)?;
    Ok(found)
}
