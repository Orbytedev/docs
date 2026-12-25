use std::collections::BTreeMap;

use suds_link::{Catalog, ResolveError};
use suds_model::{Id, Lock, Sha256, Version};

/// The published docspaces and docleafs, without their content.
#[derive(Debug, Clone, Default)]
pub struct Site {
    pub(crate) catalog: Catalog,
    releases: BTreeMap<Id, BTreeMap<Version, Lock>>,
    latest: BTreeMap<Id, Version>,
    packages: BTreeMap<(Id, Version), Sha256>,
}

impl Site {
    /// Adds a docspace version. Call [`Site::set_latest`] to make it the latest.
    pub fn add_release(&mut self, lock: Lock) {
        self.catalog.add_lock(&lock);
        self.releases.entry(lock.id.clone()).or_default().insert(lock.version.clone(), lock);
    }

    pub fn set_latest(&mut self, docspace: &Id, version: &Version) -> Result<(), ResolveError> {
        self.catalog.set_latest(docspace, version)?;
        self.latest.insert(docspace.clone(), version.clone());
        Ok(())
    }

    /// Adds a docleaf version, which can then be read without a docspace.
    pub fn add_package(&mut self, docleaf: Id, version: Version, package: Sha256) {
        self.packages.insert((docleaf, version), package);
    }

    pub fn set_primary(&mut self, docleaf: Id, docspace: Id) {
        self.catalog.set_primary(docleaf, docspace);
    }

    pub fn package(&self, docleaf: &Id, version: &Version) -> Option<&Sha256> {
        self.packages.get(&(docleaf.clone(), version.clone()))
    }

    pub(crate) fn release(&self, docspace: &Id, version: &Version) -> Option<&Lock> {
        self.releases.get(docspace)?.get(version)
    }

    pub(crate) fn latest(&self, docspace: &Id) -> Option<&Lock> {
        self.release(docspace, self.latest.get(docspace)?)
    }

    pub(crate) fn docspaces(
        &self,
    ) -> impl Iterator<Item = (&Id, Option<&Version>, impl Iterator<Item = &Version>)> {
        self.releases.iter().map(|(id, versions)| (id, self.latest.get(id), versions.keys().rev()))
    }
}
