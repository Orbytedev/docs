use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use indexmap::IndexMap;
use suds_model::{ConfigError, Docspace, Id, PageId, Ref, Version};

/// Published docspaces and docleafs, as known to the web server or the CLI.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    docspaces: BTreeMap<Id, Releases>,
    /// Primary docspace of each docleaf.
    primary: BTreeMap<Id, Id>,
}

#[derive(Debug, Clone, Default)]
struct Releases {
    latest: Option<Version>,
    by_version: BTreeMap<Version, Release>,
}

#[derive(Debug, Clone)]
struct Release {
    docleafs: BTreeSet<Id>,
    uses: IndexMap<Id, Version>,
}

/// The page the reader is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reader {
    pub docspace: Id,
    pub version: Version,
    pub docleaf: Id,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionChoice {
    Exact(Version),
    Latest,
}

/// The docspace, and the docleaf in it, that a link opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub docspace: Id,
    pub version: VersionChoice,
    /// `None` is the home page of the docspace.
    pub docleaf: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    #[error("docleaf {0} is not in this docspace, in `uses` or in a primary docspace")]
    DocleafNotFound(Id),
    #[error("docspace {0} has no published version")]
    DocspaceNotFound(Id),
    #[error("docspace {docspace} has no version {version}")]
    VersionNotFound { docspace: Id, version: Version },
    #[error("docspace {docspace} does not contain docleaf {docleaf}")]
    DocleafNotInDocspace { docspace: Id, docleaf: Id },
}

impl Catalog {
    /// Adds a docspace version. Call [`Catalog::set_latest`] to make it the latest.
    pub fn add_docspace(&mut self, docspace: &Docspace) -> Result<(), ConfigError> {
        let release = Release {
            docleafs: docspace.docleafs()?.into_keys().collect(),
            uses: docspace.uses.clone(),
        };
        let releases = self.docspaces.entry(docspace.id.clone()).or_default();
        releases.by_version.insert(docspace.version.clone(), release);
        Ok(())
    }

    pub fn set_latest(&mut self, docspace: &Id, version: &Version) -> Result<(), ResolveError> {
        self.release(docspace, version)?;
        if let Some(releases) = self.docspaces.get_mut(docspace) {
            releases.latest = Some(version.clone());
        }
        Ok(())
    }

    pub fn set_primary(&mut self, docleaf: Id, docspace: Id) {
        self.primary.insert(docleaf, docspace);
    }

    fn release(&self, docspace: &Id, version: &Version) -> Result<&Release, ResolveError> {
        self.docspaces.get(docspace).and_then(|r| r.by_version.get(version)).ok_or_else(|| {
            ResolveError::VersionNotFound { docspace: docspace.clone(), version: version.clone() }
        })
    }

    fn latest(&self, docspace: &Id) -> Result<&Release, ResolveError> {
        self.docspaces
            .get(docspace)
            .and_then(|r| r.by_version.get(r.latest.as_ref()?))
            .ok_or_else(|| ResolveError::DocspaceNotFound(docspace.clone()))
    }
}

/// Picks what `reference` opens for `reader`. `None` means an external URL.
pub fn resolve(
    catalog: &Catalog,
    reader: &Reader,
    reference: &Ref,
) -> Result<Option<Target>, ResolveError> {
    match reference {
        Ref::Leaf { leaf, .. } | Ref::Sym { leaf, .. } => {
            resolve_docleaf(catalog, reader, leaf).map(Some)
        }
        Ref::Space { space, version, leaf, .. } => {
            resolve_docspace(catalog, reader, space, version.as_ref(), leaf.as_ref()).map(Some)
        }
        Ref::External { .. } => Ok(None),
    }
}

fn resolve_docleaf(
    catalog: &Catalog,
    reader: &Reader,
    docleaf: &Id,
) -> Result<Target, ResolveError> {
    let target = |docspace: &Id, version| Target {
        docspace: docspace.clone(),
        version,
        docleaf: Some(docleaf.clone()),
    };
    let exact = |version: &Version| VersionChoice::Exact(version.clone());

    // 1. The docleaf being read.
    if *docleaf == reader.docleaf {
        return Ok(target(&reader.docspace, exact(&reader.version)));
    }
    // 2. The docspace being read.
    let current = catalog.release(&reader.docspace, &reader.version)?;
    if current.docleafs.contains(docleaf) {
        return Ok(target(&reader.docspace, exact(&reader.version)));
    }
    // 3. The docspaces it was released with, in the order written.
    for (docspace, version) in &current.uses {
        if catalog.release(docspace, version)?.docleafs.contains(docleaf) {
            return Ok(target(docspace, exact(version)));
        }
    }
    // 4. The latest version of the docleaf's primary docspace.
    if let Some(primary) = catalog.primary.get(docleaf)
        && catalog.latest(primary)?.docleafs.contains(docleaf)
    {
        return Ok(target(primary, VersionChoice::Latest));
    }
    // 5. Nowhere.
    Err(ResolveError::DocleafNotFound(docleaf.clone()))
}

/// The version comes from the address, then the docspace being read, then its
/// `uses`, then `latest`.
fn resolve_docspace(
    catalog: &Catalog,
    reader: &Reader,
    docspace: &Id,
    version: Option<&Version>,
    docleaf: Option<&Id>,
) -> Result<Target, ResolveError> {
    let version = match version {
        Some(version) => Some(version),
        None if *docspace == reader.docspace => Some(&reader.version),
        None => catalog.release(&reader.docspace, &reader.version)?.uses.get(docspace),
    };
    let (release, version) = match version {
        Some(version) => {
            (catalog.release(docspace, version)?, VersionChoice::Exact(version.clone()))
        }
        None => (catalog.latest(docspace)?, VersionChoice::Latest),
    };
    if let Some(docleaf) = docleaf
        && !release.docleafs.contains(docleaf)
    {
        return Err(ResolveError::DocleafNotInDocspace {
            docspace: docspace.clone(),
            docleaf: docleaf.clone(),
        });
    }
    Ok(Target { docspace: docspace.clone(), version, docleaf: docleaf.cloned() })
}

impl fmt::Display for VersionChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exact(version) => version.fmt(f),
            Self::Latest => f.write_str("latest"),
        }
    }
}

impl Target {
    /// Site path of the target, such as `/zigbee/9.1.0/bootloader-guide/02-format#header`.
    pub fn url(&self, page: Option<&PageId>, anchor: Option<&str>) -> String {
        let mut url = format!("/{}/{}/", self.docspace, self.version);
        if let Some(docleaf) = &self.docleaf {
            url += &format!("{docleaf}/");
        }
        if let Some(page) = page {
            url += page.as_str();
        }
        if let Some(anchor) = anchor {
            url += &format!("#{anchor}");
        }
        url
    }
}
