mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use docbinder_model::{Docspace, Links, Manifest, Nav, Page, Symbols, Xref};
use serde::de::DeserializeOwned;
use support::{MemoryStore, hash};

type Files = BTreeMap<String, Vec<u8>>;

fn releases() -> Vec<PathBuf> {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/packages");
    let releases = directories(&packages);
    assert!(!releases.is_empty(), "no packages in {}", packages.display());
    releases
}

fn directories(path: &Path) -> Vec<PathBuf> {
    let mut found: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    found.sort();
    found
}

fn packages(release: &Path) -> Vec<Files> {
    let versions = directories(release).into_iter().flat_map(|docleaf| directories(&docleaf));
    versions.map(|version| files(&version, "")).collect()
}

fn docspaces(release: &Path) -> Vec<String> {
    let mut found: Vec<_> = fs::read_dir(release)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "yaml"))
        .collect();
    found.sort();
    assert!(!found.is_empty(), "no docspaces in {}", release.display());
    found.iter().map(|path| fs::read_to_string(path).unwrap()).collect()
}

fn files(directory: &Path, prefix: &str) -> Files {
    let mut found = Files::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let name = format!("{prefix}{}", path.file_name().unwrap().to_str().unwrap());
        if path.is_dir() {
            found.extend(files(&path, &format!("{name}/")));
        } else {
            found.insert(name, fs::read(path).unwrap());
        }
    }
    found
}

fn read<T: DeserializeOwned>(release: &Path, files: &Files, name: &str) -> T {
    serde_json::from_slice(&files[name])
        .unwrap_or_else(|error| panic!("{}: {name}: {error}", release.display()))
}

#[test]
fn packages_of_earlier_releases_are_unchanged() {
    for release in releases() {
        for files in packages(&release) {
            let manifest: Manifest = read(&release, &files, "manifest.json");
            let named: BTreeSet<_> = manifest.files.keys().map(String::as_str).collect();
            let present: BTreeSet<_> =
                files.keys().map(String::as_str).filter(|name| *name != "manifest.json").collect();
            assert_eq!(present, named, "{}", manifest.id);
            for (name, expected) in &manifest.files {
                assert_eq!(&hash(&files[name]), expected, "{} {name}", manifest.id);
            }
        }
    }
}

#[test]
fn every_file_of_an_earlier_release_can_still_be_read() {
    for release in releases() {
        for files in packages(&release) {
            read::<Manifest>(&release, &files, "manifest.json");
            read::<Nav>(&release, &files, "nav.json");
            read::<Xref>(&release, &files, "xref.json");
            read::<Links>(&release, &files, "links.json");
            read::<Symbols>(&release, &files, "symbols.json");
            for name in files.keys().filter(|name| name.starts_with("pages/")) {
                read::<Page>(&release, &files, name);
            }
        }
    }
}

#[tokio::test]
async fn the_web_server_shows_every_page_of_an_earlier_release() {
    for release in releases() {
        let mut store = MemoryStore::default();
        let mut pages = BTreeSet::new();
        for files in packages(&release) {
            let manifest: Manifest = read(&release, &files, "manifest.json");
            for name in files.keys().filter(|name| name.starts_with("pages/")) {
                let page: Page = read(&release, &files, name);
                pages.insert(format!("{}/{}", manifest.id, page.id));
            }
            store.add_built(files);
        }
        let mut waiting = Vec::new();
        for docspace in docspaces(&release) {
            store.release(&docspace);
            let id = Docspace::from_yaml(&docspace).unwrap().id;
            waiting.push(format!("/{id}/latest/"));
        }
        let mut seen = BTreeSet::new();
        while let Some(path) = waiting.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            let response = store.page(&path).await;
            if !response.header("content-type").unwrap().starts_with("text/html") {
                continue;
            }
            assert!(!response.body.contains("broken-link"), "{path}: {}", response.body);
            for attribute in [" href=\"", " src=\""] {
                let links = response.body.split(attribute).skip(1);
                let targets = links.filter_map(|rest| rest.split(['"', '#']).next());
                waiting.extend(targets.filter(|link| link.starts_with('/')).map(str::to_owned));
            }
        }

        for page in &pages {
            assert!(seen.iter().any(|path| path.ends_with(page)), "{page} was not shown: {seen:?}");
        }
        assert_eq!(*store.broken.lock().unwrap(), Vec::<String>::new());
    }
}
