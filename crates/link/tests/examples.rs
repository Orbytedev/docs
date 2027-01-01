use std::fs;
use std::path::{Path, PathBuf};

use docbinder_link::{Catalog, Context, Reader, parse, resolve};
use docbinder_model::{Docleaf, Docspace, Id};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let path = entry.path();
        if path.is_dir() { found.extend(files(&path)) } else { found.push(path) }
    }
    found.sort();
    found
}

fn addresses(text: &str) -> Vec<&str> {
    text.split(['(', '"'])
        .filter(|part| ["leaf://", "space://", "sym://"].iter().any(|s| part.starts_with(s)))
        .map(|part| part.split([')', '"']).next().unwrap())
        .collect()
}

struct Examples {
    catalog: Catalog,
    docspaces: Vec<Docspace>,
}

fn load() -> Examples {
    let mut catalog = Catalog::default();
    let mut docspaces = Vec::new();
    for path in files(&examples().join("docspaces")) {
        let docspace = Docspace::from_yaml(&fs::read_to_string(path).unwrap()).unwrap();
        catalog.add_docspace(&docspace).unwrap();
        catalog.set_latest(&docspace.id, &docspace.version).unwrap();
        docspaces.push(docspace);
    }
    for path in files(&examples().join("docleafs")) {
        if path.ends_with("docleaf.yaml") {
            let docleaf = Docleaf::from_yaml(&fs::read_to_string(path).unwrap()).unwrap();
            catalog.set_primary(docleaf.id, docleaf.primary_docspace.unwrap());
        }
    }
    Examples { catalog, docspaces }
}

#[test]
fn every_link_has_a_target_in_every_docspace() {
    let Examples { catalog, docspaces } = load();
    let mut checked = 0;
    for docspace in &docspaces {
        for docleaf in docspace.docleafs().unwrap().into_keys() {
            let dir = examples().join("docleafs").join(docleaf.as_str());
            let reader = Reader {
                context: Context::Docspace {
                    id: docspace.id.clone(),
                    version: docspace.version.clone(),
                },
                docleaf,
            };
            for path in files(&dir) {
                let text = fs::read_to_string(&path).unwrap();
                for address in addresses(&text) {
                    let reference = parse(address).unwrap();
                    if let Err(error) = resolve(&catalog, &reader, &reference) {
                        panic!("{}: {address}: {error}", path.display());
                    }
                    checked += 1;
                }
            }
        }
    }
    assert!(checked >= 10, "found only {checked} links");
}

#[test]
fn the_shared_docleaf_stays_in_the_docspace_being_read() {
    let Examples { catalog, docspaces } = load();
    let bootloader = parse("leaf://bootloader-guide").unwrap();
    let mut urls = Vec::new();
    for (docspace, docleaf) in docspaces.iter().zip(["network-guide", "sensor-api"]) {
        let reader = Reader {
            context: Context::Docspace {
                id: docspace.id.clone(),
                version: docspace.version.clone(),
            },
            docleaf: Id::new(docleaf).unwrap(),
        };
        let target = resolve(&catalog, &reader, &bootloader).unwrap().unwrap();
        urls.push(target.url(None, None));
    }
    assert_eq!(urls, ["/gateway/12.0.0/bootloader-guide/", "/sensor/9.1.0/bootloader-guide/"]);
}
