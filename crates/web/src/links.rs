use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::convert::Infallible;

use suds_link::{Contents, Reader, Target, VersionChoice, resolve};
use suds_model::{Id, Ref, Sha256, Version, Xref};
use suds_render::{FillError, LinkTarget, fill_links};

use crate::failure::Failure;
use crate::package::Package;
use crate::{Site, Store};

pub(crate) struct Links<'a, S> {
    pub(crate) store: &'a S,
    pub(crate) site: &'a Site,
    pub(crate) reader: &'a Reader,
    pub(crate) reads_latest: bool,
}

struct Docleaf {
    title: String,
    contents: Contents,
    xref: Xref,
}

impl<S: Store> Links<'_, S> {
    pub(crate) async fn fill(&self, html: &str, page: &str) -> Result<String, Failure> {
        let mut references = Vec::new();
        fill_links(html, |reference| {
            references.push(reference.clone());
            Ok::<_, Infallible>(broken(reference, String::new()))
        })
        .map_err(failure)?;

        let mut targets = HashMap::new();
        let mut opened = HashMap::new();
        for reference in references {
            if let Entry::Vacant(empty) = targets.entry(reference) {
                let target = match self.target(empty.key(), &mut opened).await? {
                    Ok(target) => target,
                    Err(problem) => {
                        self.store.broken_link(page, &problem);
                        broken(empty.key(), problem)
                    }
                };
                empty.insert(target);
            }
        }
        fill_links(html, |reference| {
            Ok::<_, Infallible>(
                targets
                    .get(reference)
                    .cloned()
                    .unwrap_or_else(|| broken(reference, format!("{reference} was not looked up"))),
            )
        })
        .map_err(failure)
    }

    async fn target(
        &self,
        reference: &Ref,
        opened: &mut HashMap<Sha256, Docleaf>,
    ) -> Result<Result<LinkTarget, String>, Failure> {
        let target = match resolve(&self.site.catalog, self.reader, reference) {
            Ok(Some(target)) => target,
            Ok(None) => return Ok(Err(format!("{reference} is not an internal address"))),
            Err(error) => return Ok(Err(error.to_string())),
        };
        let shown = self.kept_on_latest(reference, target.clone());
        let package = match &target {
            Target::Standalone { docleaf, version } => self.standalone(docleaf, version)?,
            Target::Docspace { id, docleaf: None, .. } => {
                let title = id.to_string();
                return Ok(Ok(link(shown.url(None, None), title)));
            }
            Target::Docspace { id, version, docleaf: Some(docleaf) } => {
                self.released(id, version, docleaf)?
            }
        };
        let docleaf = match opened.entry(package) {
            Entry::Occupied(found) => found.into_mut(),
            Entry::Vacant(empty) => {
                let docleaf = self.open(empty.key().clone()).await?;
                empty.insert(docleaf)
            }
        };
        let place = match docleaf.contents.find(reference) {
            Ok(Some(place)) => place,
            Ok(None) => return Ok(Err(format!("{reference} opens no page"))),
            Err(error) => return Ok(Err(error.to_string())),
        };
        let page = docleaf.xref.pages.iter().find(|page| page.id == place.page);
        let title = match (reference, &place.anchor) {
            (Ref::Sym { name, .. }, _) => Some(name.clone()),
            (_, Some(anchor)) => page.and_then(|page| {
                page.anchors.iter().find(|a| a.id == *anchor).map(|a| a.title.clone())
            }),
            (Ref::Leaf { page: None, .. } | Ref::Space { page: None, .. }, None) => {
                Some(docleaf.title.clone())
            }
            _ => page.map(|page| page.title.clone()),
        };
        let url = shown.url(Some(&place.page), place.anchor.as_deref());
        Ok(Ok(link(url, title.unwrap_or_else(|| reference.to_string()))))
    }

    async fn open(&self, package: Sha256) -> Result<Docleaf, Failure> {
        let package = Package::new(self.store, package);
        let xref = package.xref().await?;
        Ok(Docleaf {
            title: package.manifest().await?.title,
            contents: Contents::new(xref.clone(), &package.nav().await?),
            xref,
        })
    }

    fn standalone(&self, docleaf: &Id, version: &Version) -> Result<Sha256, Failure> {
        let package = self.site.package(docleaf, version).cloned();
        package.ok_or_else(|| Failure::Broken(format!("no package for {docleaf} {version}")))
    }

    fn released(&self, id: &Id, version: &VersionChoice, docleaf: &Id) -> Result<Sha256, Failure> {
        let lock = match version {
            VersionChoice::Exact(version) => self.site.release(id, version),
            VersionChoice::Latest => self.site.latest(id),
        };
        let docleaf = lock.and_then(|lock| lock.docleafs.get(docleaf));
        docleaf
            .map(|docleaf| docleaf.package.clone())
            .ok_or_else(|| Failure::Broken(format!("the lock of {id} {version} is incomplete")))
    }

    fn kept_on_latest(&self, reference: &Ref, mut target: Target) -> Target {
        let pinned = matches!(reference, Ref::Space { version: Some(_), .. });
        if self.reads_latest
            && !pinned
            && let suds_link::Context::Docspace { id: read, version: read_version } =
                &self.reader.context
            && let Target::Docspace { id, version, .. } = &mut target
            && id == read
            && *version == VersionChoice::Exact(read_version.clone())
        {
            *version = VersionChoice::Latest;
        }
        target
    }
}

fn link(href: String, title: String) -> LinkTarget {
    LinkTarget { href, title, broken: None }
}

fn broken(reference: &Ref, problem: String) -> LinkTarget {
    LinkTarget { href: String::new(), title: reference.to_string(), broken: Some(problem) }
}

fn failure(error: FillError<Infallible>) -> Failure {
    Failure::Broken(error.to_string())
}
