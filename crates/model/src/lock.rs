use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config::docleafs_in;
use crate::{ConfigError, Id, NavItem, SchemaVersion, Sha256, Version};

#[derive(Debug, thiserror::Error)]
pub enum LockError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Nav(#[from] ConfigError),
    #[error("docleaf {docleaf} has version {nav} in `nav` but {docleafs} in `docleafs`")]
    VersionMismatch { docleaf: Id, nav: Version, docleafs: Version },
    #[error("docleaf {0} is not in `nav`")]
    NotInNav(Id),
    #[error("docleaf {0} is not in `docleafs`")]
    NotInDocleafs(Id),
    #[error("docspace {0} appears twice in `uses`")]
    DuplicateUse(Id),
}

/// Contents of `docspace.lock`: everything needed to show a published docspace.
/// The CLI writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    pub schema: SchemaVersion,
    pub id: Id,
    pub version: Version,
    /// Versions of other docspaces released together with this one. Links try
    /// them in this order, so it is a list: many JSON readers lose the order of
    /// keys in an object.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<LockedDocspace>,
    /// Menu copied from `docspace.yaml`, so that a rollback restores it too.
    pub nav: Vec<NavItem>,
    /// Every docleaf in the menu.
    pub docleafs: BTreeMap<Id, LockedDocleaf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LockedDocspace {
    pub id: Id,
    pub version: Version,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LockedDocleaf {
    pub version: Version,
    /// SHA-256 of `manifest.json`, which holds the hash of every other file in
    /// the package.
    pub package: Sha256,
}

impl Lock {
    /// Reads `docspace.lock` and checks that `nav` and `docleafs` hold the same
    /// docleafs in the same versions.
    pub fn from_json(text: &str) -> Result<Self, LockError> {
        let lock: Self = serde_json::from_str(text)?;
        let mut used = BTreeSet::new();
        for docspace in &lock.uses {
            if !used.insert(&docspace.id) {
                return Err(LockError::DuplicateUse(docspace.id.clone()));
            }
        }
        let in_nav = docleafs_in(&lock.nav)?;
        for (docleaf, version) in &in_nav {
            let locked = lock
                .docleafs
                .get(docleaf)
                .ok_or_else(|| LockError::NotInDocleafs(docleaf.clone()))?;
            if locked.version != *version {
                return Err(LockError::VersionMismatch {
                    docleaf: docleaf.clone(),
                    nav: version.clone(),
                    docleafs: locked.version.clone(),
                });
            }
        }
        match lock.docleafs.keys().find(|docleaf| !in_nav.contains_key(docleaf)) {
            Some(docleaf) => Err(LockError::NotInNav(docleaf.clone())),
            None => Ok(lock),
        }
    }
}
