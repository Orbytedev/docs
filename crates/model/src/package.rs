use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Id, PageId, Ref, SchemaVersion, Sha256, SourcePos, SymbolKind, Version};

/// Contents of `manifest.json`. It holds no build time, so that building the
/// same source twice gives identical packages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: SchemaVersion,
    pub id: Id,
    pub version: Version,
    pub title: String,
    pub owner: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_docspace: Option<Id>,
    /// Present only when every source is for this chip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chip: Option<Id>,
    pub git: Git,
    /// Tool versions, such as `docs` and `doxygen`.
    pub tools: BTreeMap<String, String>,
    /// Hash of every other file in the package, by path.
    pub files: BTreeMap<String, Sha256>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Git {
    pub repository: String,
    pub commit: String,
}

/// Contents of `nav.json`: the menu inside a docleaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nav {
    pub schema: SchemaVersion,
    pub items: Vec<NavPage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NavPage {
    pub page: PageId,
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<NavPage>,
}

/// Contents of `symbols.json`: the API reference of a docleaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Symbols {
    pub schema: SchemaVersion,
    pub symbols: Vec<Symbol>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub signature: String,
    pub page: PageId,
    pub anchor: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chip: Option<Id>,
}

/// Contents of `links.json`: every link in the pages of a docleaf, used to find
/// what links to a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Links {
    pub schema: SchemaVersion,
    pub links: Vec<PageLink>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageLink {
    /// Page that contains the link.
    pub page: PageId,
    #[serde(rename = "ref")]
    pub target: Ref,
    pub source: SourcePos,
}

/// Contents of `xref.json`: everything other docleafs can link to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Xref {
    pub schema: SchemaVersion,
    pub id: Id,
    pub version: Version,
    pub pages: Vec<XrefPage>,
    pub symbols: Vec<XrefSymbol>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct XrefPage {
    pub id: PageId,
    pub title: String,
    /// Former IDs of this page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<PageId>,
    pub anchors: Vec<XrefAnchor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct XrefAnchor {
    pub id: String,
    pub title: String,
    /// Former IDs of this anchor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct XrefSymbol {
    pub name: String,
    pub kind: SymbolKind,
    pub page: PageId,
    pub anchor: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chip: Option<Id>,
}
