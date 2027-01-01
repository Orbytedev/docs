use std::fmt;

use axum::http::StatusCode;
use axum::response::Response;
use docbinder_link::{Context, Reader, Target};
use docbinder_model::{Block, Id, Lock, NavItem, NavPage, Page, PageId, Version, plain_text};
use docbinder_render::{add_anchor_aliases, fill_assets};

use crate::failure::Failure;
use crate::frame::{Entry, Frame, Section, escaped};
use crate::links::Links;
use crate::package::{Package, in_order};
use crate::router::redirect;
use crate::{Site, Store, assets};

pub(crate) enum Shown {
    Latest,
    Exact(Version),
}

impl fmt::Display for Shown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Latest => f.write_str("latest"),
            Self::Exact(version) => version.fmt(f),
        }
    }
}

pub(crate) enum Place {
    Docspace { id: Id, shown: Shown, docleaf: Id },
    Standalone { docleaf: Id, version: Version },
}

pub(crate) fn home(site: &Site) -> Result<Response, Failure> {
    let mut content = "<h1>Documentation</h1>\n".to_owned();
    let mut rows = String::new();
    for (id, latest, versions) in site.docspaces() {
        let name = latest.map_or_else(|| id.to_string(), |version| {
            format!("<a href=\"/{id}/latest/\">{id}</a> <span class=\"version\">latest is {version}</span>")
        });
        let versions: String = versions
            .into_iter()
            .map(|version| format!("<li><a href=\"/{id}/{version}/\">{version}</a></li>"))
            .collect();
        rows += &format!("<li>{name}\n<ul class=\"versions\">{versions}</ul></li>\n");
    }
    for (id, version, title) in &site.on_home {
        let url = Target::Standalone { docleaf: id.clone(), version: version.clone() };
        let (url, title) = (url.url(None, None), escaped(title));
        rows += &format!(
            "<li><a href=\"{url}\">{title}</a> <span class=\"version\">{version}</span></li>\n"
        );
    }
    if rows.is_empty() {
        content += "<p>No docspace is published yet.</p>\n";
    } else {
        content += &format!("<ul class=\"docspaces\">\n{rows}</ul>\n");
    }
    let frame = Frame { title: "Documentation".to_owned(), content, ..Frame::default() };
    Ok(frame.respond(StatusCode::OK))
}

fn release<'a>(site: &'a Site, id: &Id, shown: &Shown) -> Result<&'a Lock, Failure> {
    match shown {
        Shown::Latest => site.latest(id),
        Shown::Exact(version) => site.release(id, version),
    }
    .ok_or(Failure::NotFound)
}

pub(crate) async fn docspace<S: Store>(
    store: &S,
    id: &Id,
    shown: &Shown,
) -> Result<Response, Failure> {
    let site = store.site().await?;
    let lock = release(&site, id, shown)?;
    let base = format!("/{id}/{shown}/");
    let menu = menu(store, lock, &base, &Open::All).await?;
    let title = format!("{id} {}", lock.version);
    let content = format!("<h1>{title}</h1>\n<p>Choose a page from the menu.</p>\n");
    let frame = Frame {
        breadcrumb: vec![Entry::link("Home", "/"), Entry::text(id.as_str())],
        docspace: Some(Entry::link(title.clone(), base)),
        title,
        menu,
        content,
        ..Frame::default()
    };
    Ok(frame.respond(StatusCode::OK))
}

pub(crate) async fn docspace_menu<S: Store>(
    store: &S,
    id: &Id,
    shown: &Shown,
) -> Result<(Entry, Vec<Entry>), Failure> {
    let site = store.site().await?;
    let lock = release(&site, id, shown)?;
    let base = format!("/{id}/{shown}/");
    let menu = menu(store, lock, &base, &Open::Nothing).await?;
    Ok((Entry::link(format!("{id} {}", lock.version), base), menu))
}

enum Open<'a> {
    Nothing,
    All,
    Page { docleaf: &'a Id, page: &'a PageId },
}

async fn menu<S: Store>(
    store: &S,
    lock: &Lock,
    base: &str,
    open: &Open<'_>,
) -> Result<Vec<Entry>, Failure> {
    let mut entries = Vec::new();
    for item in &lock.nav {
        entries.push(Box::pin(menu_entry(store, lock, base, open, item)).await?);
    }
    Ok(entries)
}

async fn menu_entry<S: Store>(
    store: &S,
    lock: &Lock,
    base: &str,
    open: &Open<'_>,
    item: &NavItem,
) -> Result<Entry, Failure> {
    match item {
        NavItem::Group { title, items } => {
            let mut group = Entry::text(title);
            for item in items {
                group.children.push(Box::pin(menu_entry(store, lock, base, open, item)).await?);
            }
            Ok(group)
        }
        NavItem::Leaf { leaf, .. } => {
            let package = package(store, lock, leaf)?;
            let base = format!("{base}{leaf}/");
            let mut entry = Entry::link(package.manifest().await?.title, base.clone());
            let current = match open {
                Open::All => None,
                Open::Page { docleaf, page } if *docleaf == leaf => Some(*page),
                _ => return Ok(entry),
            };
            entry.children = page_entries(&package.nav().await?.items, &base, current);
            Ok(entry)
        }
    }
}

fn page_entries(items: &[NavPage], base: &str, current: Option<&PageId>) -> Vec<Entry> {
    items
        .iter()
        .map(|item| Entry {
            current: current == Some(&item.page),
            children: page_entries(&item.children, base, current),
            ..Entry::link(&item.title, format!("{base}{}", item.page))
        })
        .collect()
}

fn package<'a, S: Store>(
    store: &'a S,
    lock: &Lock,
    docleaf: &Id,
) -> Result<Package<'a, S>, Failure> {
    let locked = lock.docleafs.get(docleaf).ok_or(Failure::NotFound)?;
    Ok(Package::new(store, locked.package.clone()))
}

pub(crate) async fn docleaf<S: Store>(
    store: &S,
    place: Place,
    written: &str,
    path: &str,
) -> Result<Response, Failure> {
    let site = store.site().await?;
    let (package_of_page, reader, reads_latest, base) = match &place {
        Place::Docspace { id, shown, docleaf } => {
            let lock = release(&site, id, shown)?;
            let context = Context::Docspace { id: id.clone(), version: lock.version.clone() };
            let reader = Reader { context, docleaf: docleaf.clone() };
            let base = format!("/{id}/{shown}/{docleaf}/");
            (package(store, lock, docleaf)?, reader, matches!(shown, Shown::Latest), base)
        }
        Place::Standalone { docleaf, version } => {
            let hash = site.package(docleaf, version).ok_or(Failure::NotFound)?;
            let context = Context::Standalone { version: version.clone() };
            let reader = Reader { context, docleaf: docleaf.clone() };
            let target = Target::Standalone { docleaf: docleaf.clone(), version: version.clone() };
            (Package::new(store, hash.clone()), reader, false, target.url(None, None))
        }
    };

    let nav = package_of_page.nav().await?;
    let xref = package_of_page.xref().await?;
    let id = match written {
        "" => nav.items.first().map(|item| item.page.clone()).ok_or(Failure::NotFound)?,
        written => PageId::new(written).map_err(|_| Failure::NotFound)?,
    };
    let Some(listed) = xref.pages.iter().find(|page| page.id == id) else {
        let renamed = xref.pages.iter().find(|page| page.aliases.contains(&id));
        let status = if reads_latest {
            StatusCode::TEMPORARY_REDIRECT
        } else {
            StatusCode::PERMANENT_REDIRECT
        };
        return renamed
            .map(|page| redirect(status, &format!("{base}{}", page.id)))
            .ok_or(Failure::NotFound);
    };

    let page = package_of_page.page(&id).await?;
    let html = add_anchor_aliases(&package_of_page.html(&id).await?, &listed.anchors);
    let links = Links { store, site: &site, reader: &reader, reads_latest };
    let html = links.fill(&html, path).await?;
    let content = fill_assets(&html, |file| assets::url(&package_of_page.hash, file));

    let manifest = package_of_page.manifest().await?;
    let mut frame = Frame {
        description: page.description.clone(),
        toc: sections(&page),
        content,
        breadcrumb: vec![Entry::link("Home", "/")],
        ..Frame::default()
    };
    let pages = in_order(&nav.items);
    let position = pages.iter().position(|item| item.page == id);
    let neighbour = |step: isize| {
        let item = pages.get(position?.checked_add_signed(step)?)?;
        Some(Entry::link(&item.title, format!("{base}{}", item.page)))
    };
    frame.previous = neighbour(-1);
    frame.next = neighbour(1);

    let docleaf_crumb = Entry::link(&manifest.title, base.clone());
    match &place {
        Place::Docspace { id: space, shown, docleaf } => {
            let lock = release(&site, space, shown)?;
            let space_base = format!("/{space}/{shown}/");
            let title = format!("{space} {}", lock.version);
            frame.title = format!("{} · {} · {title}", page.title, manifest.title);
            frame.docspace = Some(Entry::link(title, space_base.clone()));
            frame.breadcrumb.push(Entry::link(space.as_str(), space_base.clone()));
            let groups = groups_of(&lock.nav, docleaf).unwrap_or_default();
            frame.breadcrumb.extend(groups.into_iter().map(Entry::text));
            frame.menu = menu(store, lock, &space_base, &Open::Page { docleaf, page: &id }).await?;
            let docleafs = docleafs_in_order(&lock.nav);
            let here = position.and(docleafs.iter().position(|leaf| *leaf == docleaf));
            if frame.previous.is_none()
                && let Some(before) = here.and_then(|here| here.checked_sub(1))
            {
                frame.previous =
                    edge(store, lock, &space_base, docleafs[before], Edge::Last).await?;
            }
            if frame.next.is_none()
                && let Some(after) = here.and_then(|here| docleafs.get(here + 1))
            {
                frame.next = edge(store, lock, &space_base, after, Edge::First).await?;
            }
        }
        Place::Standalone { docleaf: _, version } => {
            frame.title = format!("{} · {} {version}", page.title, manifest.title);
            frame.menu = vec![Entry {
                children: page_entries(&nav.items, &base, Some(&id)),
                ..docleaf_crumb.clone()
            }];
        }
    }
    frame.breadcrumb.push(docleaf_crumb);
    frame.breadcrumb.push(Entry { current: true, ..Entry::text(&page.title) });
    Ok(frame.respond(StatusCode::OK))
}

enum Edge {
    First,
    Last,
}

async fn edge<S: Store>(
    store: &S,
    lock: &Lock,
    base: &str,
    docleaf: &Id,
    edge: Edge,
) -> Result<Option<Entry>, Failure> {
    let nav = package(store, lock, docleaf)?.nav().await?;
    let pages = in_order(&nav.items);
    let item = match edge {
        Edge::First => pages.first(),
        Edge::Last => pages.last(),
    };
    Ok(item.map(|item| Entry::link(&item.title, format!("{base}{docleaf}/{}", item.page))))
}

fn docleafs_in_order(items: &[NavItem]) -> Vec<&Id> {
    items
        .iter()
        .flat_map(|item| match item {
            NavItem::Group { items, .. } => docleafs_in_order(items),
            NavItem::Leaf { leaf, .. } => vec![leaf],
        })
        .collect()
}

fn groups_of<'a>(items: &'a [NavItem], docleaf: &Id) -> Option<Vec<&'a str>> {
    items.iter().find_map(|item| match item {
        NavItem::Leaf { leaf, .. } => (leaf == docleaf).then(Vec::new),
        NavItem::Group { title, items } => {
            let mut groups = groups_of(items, docleaf)?;
            groups.insert(0, title);
            Some(groups)
        }
    })
}

fn sections(page: &Page) -> Vec<Section> {
    let section = |block: &Block| match block {
        Block::Heading { level: level @ 2..=3, anchor, children } => {
            Some(Section { level: *level, anchor: anchor.clone(), title: plain_text(children) })
        }
        Block::Symbol { name, anchor, .. } => {
            Some(Section { level: 3, anchor: anchor.clone(), title: name.clone() })
        }
        _ => None,
    };
    page.content.iter().filter_map(section).collect()
}
