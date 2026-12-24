use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Id, PageId, SchemaVersion, Sha256, SymbolKind, Version};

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
