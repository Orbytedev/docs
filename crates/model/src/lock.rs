use std::collections::BTreeMap;

use indexmap::IndexMap;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Id, NavItem, SchemaVersion, Sha256, Version};

/// Contents of `docspace.lock`: everything needed to show a published docspace.
/// The CLI writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub schema: SchemaVersion,
    pub id: Id,
    pub version: Version,
    /// Versions of other docspaces released together with this one. Links try
    /// them in the order written.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub uses: IndexMap<Id, Version>,
    /// Menu copied from `docspace.yaml`, so that a rollback restores it too.
    pub nav: Vec<NavItem>,
    /// Every docleaf in the menu.
    pub docleafs: BTreeMap<Id, LockedDocleaf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LockedDocleaf {
    pub version: Version,
    /// SHA-256 of `manifest.json`, which holds the hash of every other file in
    /// the package.
    pub package: Sha256,
}
