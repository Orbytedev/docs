use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use docbinder_model::{ConfigError, Docspace, Id, Lock, PageId, Ref, Version};
use indexmap::IndexMap;

use crate::similar::{closest, did_you_mean, join};

/// Published docspaces and docleafs, as known to the web server or the CLI.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    docspaces: BTreeMap<Id, Releases>,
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
    pub context: Context,
    pub docleaf: Id,
}

/// Where the docleaf being read is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Context {
    Docspace {
        id: Id,
        version: Version,
    },
    /// On its own, because no docspace contains it.
    Standalone {
        /// Version of the docleaf.
        version: Version,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionChoice {
    Exact(Version),
    Latest,
}

/// The docspace or docleaf that a link opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Docspace {
        id: Id,
        version: VersionChoice,
        /// `None` is the home page of the docspace.
        docleaf: Option<Id>,
    },
    /// The docleaf being read, when no docspace contains it.
    Standalone { docleaf: Id, version: Version },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    #[error(
        "docleaf \"{0}\" is not in the docspace being read, in its uses or in a primary docspace"
    )]
    DocleafNotFound(Id),
    #[error("docspace \"{0}\" does not exist")]
    DocspaceNotFound(Id),
    #[error("docspace \"{docspace}\" has no version {version}")]
    VersionNotFound { docspace: Id, version: Version },
    #[error("docspace \"{docspace}\" does not contain docleaf \"{docleaf}\"")]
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

    /// Adds a published docspace version from its lock.
    pub fn add_lock(&mut self, lock: &Lock) {
        let uses = lock.uses.iter().map(|used| (used.id.clone(), used.version.clone()));
        let release =
            Release { docleafs: lock.docleafs.keys().cloned().collect(), uses: uses.collect() };
        let releases = self.docspaces.entry(lock.id.clone()).or_default();
        releases.by_version.insert(lock.version.clone(), release);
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
        let releases = self
            .docspaces
            .get(docspace)
            .ok_or_else(|| ResolveError::DocspaceNotFound(docspace.clone()))?;
        releases.by_version.get(version).ok_or_else(|| ResolveError::VersionNotFound {
            docspace: docspace.clone(),
            version: version.clone(),
        })
    }

    fn release_being_read(&self, reader: &Reader) -> Result<Option<&Release>, ResolveError> {
        match &reader.context {
            Context::Docspace { id, version } => self.release(id, version).map(Some),
            Context::Standalone { .. } => Ok(None),
        }
    }

    fn latest(&self, docspace: &Id) -> Result<&Release, ResolveError> {
        self.docspaces
            .get(docspace)
            .and_then(|r| r.by_version.get(r.latest.as_ref()?))
            .ok_or_else(|| ResolveError::DocspaceNotFound(docspace.clone()))
    }

    /// What to write instead of the address that gave `error`, as a sentence for
    /// the author of the link. Only names that `reader` can open are suggested.
    pub fn suggest(&self, reader: &Reader, error: &ResolveError) -> Option<String> {
        let similar = |written: &Id, names: &mut dyn Iterator<Item = &Id>| {
            did_you_mean(closest(written.as_str(), names.map(Id::as_str)).as_slice())
        };
        match error {
            ResolveError::DocleafNotFound(docleaf) => {
                let in_docspaces = self
                    .docspaces
                    .values()
                    .flat_map(|releases| releases.by_version.values())
                    .flat_map(|release| &release.docleafs);
                let mut can_open = in_docspaces
                    .chain([&reader.docleaf])
                    .filter(|docleaf| resolve_docleaf(self, reader, docleaf).is_ok());
                similar(docleaf, &mut can_open)
            }
            ResolveError::DocspaceNotFound(docspace) => {
                similar(docspace, &mut self.docspaces.keys())
            }
            ResolveError::VersionNotFound { docspace, .. } => {
                let versions = self.docspaces.get(docspace)?.by_version.keys();
                let versions: Vec<_> = versions.map(ToString::to_string).collect();
                Some(format!("it has {}", join(&versions, "and")))
            }
            ResolveError::DocleafNotInDocspace { docspace, docleaf } => {
                let releases = self.docspaces.get(docspace)?.by_version.values();
                similar(docleaf, &mut releases.flat_map(|release| &release.docleafs))
            }
        }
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
    let target = |docspace: &Id, version| Target::Docspace {
        id: docspace.clone(),
        version,
        docleaf: Some(docleaf.clone()),
    };
    let exact = |version: &Version| VersionChoice::Exact(version.clone());

    let is_same_docleaf = *docleaf == reader.docleaf;
    match &reader.context {
        Context::Standalone { version } if is_same_docleaf => {
            return Ok(Target::Standalone { docleaf: docleaf.clone(), version: version.clone() });
        }
        Context::Standalone { .. } => {}
        Context::Docspace { id, version } => {
            if is_same_docleaf || catalog.release(id, version)?.docleafs.contains(docleaf) {
                return Ok(target(id, exact(version)));
            }
        }
    }
    let uses = catalog.release_being_read(reader)?.map(|release| &release.uses);
    for (docspace, version) in uses.into_iter().flatten() {
        if catalog.release(docspace, version)?.docleafs.contains(docleaf) {
            return Ok(target(docspace, exact(version)));
        }
    }
    if let Some(primary) = catalog.primary.get(docleaf)
        && catalog.latest(primary)?.docleafs.contains(docleaf)
    {
        return Ok(target(primary, VersionChoice::Latest));
    }
    Err(ResolveError::DocleafNotFound(docleaf.clone()))
}

fn resolve_docspace(
    catalog: &Catalog,
    reader: &Reader,
    docspace: &Id,
    version: Option<&Version>,
    docleaf: Option<&Id>,
) -> Result<Target, ResolveError> {
    let version = match (version, &reader.context) {
        (Some(version), _) => Some(version),
        (None, Context::Docspace { id, version }) if id == docspace => Some(version),
        (None, _) => {
            catalog.release_being_read(reader)?.and_then(|release| release.uses.get(docspace))
        }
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
    Ok(Target::Docspace { id: docspace.clone(), version, docleaf: docleaf.cloned() })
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
    /// For a reader whose URL says `latest`: a link inside the docspace being
    /// read keeps saying `latest`, unless `reference` has a version.
    pub fn kept_on_latest(mut self, reader: &Reader, reference: &Ref) -> Self {
        let pinned = matches!(reference, Ref::Space { version: Some(_), .. });
        if !pinned
            && let Context::Docspace { id: read, version: read_version } = &reader.context
            && let Self::Docspace { id, version, .. } = &mut self
            && id == read
            && *version == VersionChoice::Exact(read_version.clone())
        {
            *version = VersionChoice::Latest;
        }
        self
    }

    pub fn docleaf(&self) -> Option<&Id> {
        match self {
            Self::Docspace { docleaf, .. } => docleaf.as_ref(),
            Self::Standalone { docleaf, .. } => Some(docleaf),
        }
    }

    /// Site path of the target, such as `/sensor/9.1.0/bootloader-guide/02-format#header`.
    pub fn url(&self, page: Option<&PageId>, anchor: Option<&str>) -> String {
        let mut url = match self {
            Self::Docspace { id, version, docleaf: Some(docleaf) } => {
                format!("/{id}/{version}/{docleaf}/")
            }
            Self::Docspace { id, version, docleaf: None } => format!("/{id}/{version}/"),
            Self::Standalone { docleaf, version } => format!("/d/{docleaf}/{version}/"),
        };
        if let Some(page) = page {
            url += page.as_str();
        }
        if let Some(anchor) = anchor {
            url += &format!("#{anchor}");
        }
        url
    }
}
