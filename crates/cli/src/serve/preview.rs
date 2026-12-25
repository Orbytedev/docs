use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use suds_adapters::Adapted;
use suds_model::{
    Docleaf, Git, Id, Lock, LockedDocleaf, LockedDocspace, NavItem, SchemaVersion, Sha256,
    SourceKind, Version,
};
use suds_web::{Site, Store, StoreError};

use crate::build::{self, Package};
use crate::check::{LocalDocspace, Workspace};
use crate::content;
use crate::problem::Problem;

pub(super) struct Built {
    pub(super) preview: Option<Preview>,
    pub(super) problems: Vec<Problem>,
    pub(super) not_shown: Vec<String>,
}

pub(super) struct Preview {
    pub(super) store: LocalStore,
    pub(super) addresses: Vec<String>,
    pub(super) home: Option<String>,
}

pub(super) struct LocalStore {
    site: Arc<Site>,
    packages: BTreeMap<Sha256, Package>,
}

impl Store for LocalStore {
    async fn site(&self) -> Result<Arc<Site>, StoreError> {
        Ok(Arc::clone(&self.site))
    }

    async fn file(&self, package: &Sha256, path: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let file = self.packages.get(package).and_then(|package| package.file(path));
        Ok(file.map(<[u8]>::to_vec))
    }
}

pub(super) fn build(workspace: &Workspace, stop: &AtomicBool) -> Built {
    let mut problems = workspace.problems.clone();
    let mut not_shown: Vec<_> =
        workspace.unread_docleafs.iter().map(|file| format!("the docleaf in {file}")).collect();
    let mut site = Site::default();
    let mut packages = BTreeMap::new();
    let mut shown: BTreeMap<Id, LockedDocleaf> = BTreeMap::new();
    for (index, docleaf) in workspace.docleafs.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let config = &docleaf.config;
        if workspace.docleaf(&config.id) != Some(index) {
            continue;
        }
        let mut found = Vec::new();
        let content = content::read_sources(docleaf.dir(), config, &mut found);
        let package = can_be_shown(config, &content).then(|| package(config, content, &mut found));
        found.extend(workspace.check_primary_docspace(docleaf));
        Problem::sort_by_place(&mut found);
        found.dedup();
        problems.extend(found.into_iter().map(|problem| problem.in_directory(&docleaf.shown_dir)));
        let Some(package) = package else {
            not_shown.push(format!("docleaf \"{}\" in {}", config.id, docleaf.shown_file()));
            continue;
        };
        let hash = package.hash_of("manifest.json").expect("the manifest was added");
        site.add_package(config.id.clone(), config.version.clone(), hash.clone());
        if let Some(primary) = &config.primary_docspace {
            site.set_primary(config.id.clone(), primary.clone());
        }
        let locked = LockedDocleaf { version: config.version.clone(), package: hash.clone() };
        shown.insert(config.id.clone(), locked);
        packages.insert(hash, package);
    }

    let mut addresses = Vec::new();
    let mut in_docspaces = BTreeSet::new();
    for docspace in &workspace.docspaces {
        let lock = lock(workspace, docspace, &shown);
        in_docspaces.extend(lock.docleafs.keys().cloned());
        let (id, version) = (lock.id.clone(), lock.version.clone());
        addresses.push(format!("/{id}/latest/"));
        site.add_release(lock);
        site.set_latest(&id, &version).expect("the release was just added");
    }
    let alone: Vec<_> = shown
        .iter()
        .filter(|(id, _)| !in_docspaces.contains(*id))
        .map(|(id, locked)| standalone(id, &locked.version))
        .collect();
    let home = match alone.as_slice() {
        [only] if workspace.docspaces.is_empty() => Some(only.clone()),
        _ => None,
    };
    addresses.extend(alone);

    let preview = (!shown.is_empty()).then(|| Preview {
        store: LocalStore { site: Arc::new(site), packages },
        addresses,
        home,
    });
    Built { preview, problems, not_shown }
}

fn can_be_shown(docleaf: &Docleaf, content: &Adapted) -> bool {
    let has_its_tools = docleaf.sources.iter().all(|source| match source.kind {
        SourceKind::Markdown => true,
        SourceKind::Doxygen => content.tools.contains_key("doxygen"),
        SourceKind::Dita => content.tools.contains_key("dita-ot"),
    });
    has_its_tools && !content.pages.is_empty()
}

fn package(docleaf: &Docleaf, content: Adapted, problems: &mut Vec<Problem>) -> Package {
    let tools = content.tools.clone();
    let mut package = build::assemble(docleaf, content, problems);
    let git = Git { repository: String::new(), commit: String::new() };
    package.add_json("manifest.json", &build::manifest(docleaf, git, tools, &package));
    package
}

fn lock(
    workspace: &Workspace,
    docspace: &LocalDocspace,
    shown: &BTreeMap<Id, LockedDocleaf>,
) -> Lock {
    let config = &docspace.config;
    let mut docleafs = BTreeMap::new();
    let nav = menu(&config.nav, shown, &mut docleafs);
    let uses = config
        .uses
        .keys()
        .filter_map(|id| workspace.docspace(id))
        .map(|used| LockedDocspace {
            id: used.config.id.clone(),
            version: used.config.version.clone(),
        })
        .collect();
    Lock {
        schema: SchemaVersion,
        id: config.id.clone(),
        version: config.version.clone(),
        uses,
        nav,
        docleafs,
    }
}

fn menu(
    items: &[NavItem],
    shown: &BTreeMap<Id, LockedDocleaf>,
    docleafs: &mut BTreeMap<Id, LockedDocleaf>,
) -> Vec<NavItem> {
    items
        .iter()
        .filter_map(|item| match item {
            NavItem::Group { title, items } => {
                let items = menu(items, shown, docleafs);
                (!items.is_empty()).then(|| NavItem::Group { title: title.clone(), items })
            }
            NavItem::Leaf { leaf, .. } => {
                let locked = shown.get(leaf)?;
                docleafs.insert(leaf.clone(), locked.clone());
                Some(NavItem::Leaf { leaf: leaf.clone(), version: locked.version.clone() })
            }
        })
        .collect()
}

fn standalone(docleaf: &Id, version: &Version) -> String {
    format!("/d/{docleaf}/{version}/")
}
