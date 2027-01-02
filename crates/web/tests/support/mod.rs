#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use docbinder_model::{
    Block, Docleaf, Docspace, Lock, LockedDocleaf, LockedDocspace, Manifest, Nav, Page,
    SchemaVersion, Sha256, Xref, XrefAnchor, XrefPage, XrefSymbol, apply_aliases, plain_text,
};
use docbinder_web::{Site, Store, StoreError, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256 as Hasher};
use tower::ServiceExt;

pub const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>";

type Files = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Default)]
pub struct MemoryStore {
    pub site: Site,
    pub packages: BTreeMap<String, Files>,
    pub broken: Arc<Mutex<Vec<String>>>,
    pub fails: bool,
}

impl Store for MemoryStore {
    async fn site(&self) -> Result<Arc<Site>, StoreError> {
        if self.fails {
            return Err("the database is down".into());
        }
        Ok(Arc::new(self.site.clone()))
    }

    async fn file(&self, package: &Sha256, path: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.packages.get(package.as_str()).and_then(|files| files.get(path)).cloned())
    }

    fn broken_link(&self, page: &str, problem: &str) {
        self.broken.lock().unwrap().push(format!("{page}: {problem}"));
    }
}

pub struct Response {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(|value| value.to_str().unwrap())
    }

    pub fn part(&self, class: &str) -> &str {
        let start = self.body.find(&format!("<nav class=\"{class}\""));
        let start = start.unwrap_or_else(|| panic!("no {class} in {}", self.body));
        let end = self.body[start..].find("</nav>").unwrap();
        &self.body[start..start + end]
    }
}

impl MemoryStore {
    pub async fn get(&self, path: &str) -> Response {
        let request = Request::builder().uri(path).body(Body::empty()).unwrap();
        let response = router(self.clone()).oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        Response { status, headers, body: String::from_utf8_lossy(&body).into_owned() }
    }

    pub async fn page(&self, path: &str) -> Response {
        let response = self.get(path).await;
        assert_eq!(response.status, StatusCode::OK, "{path}: {}", response.body);
        response
    }

    pub fn add_package(&mut self, leaf: Leaf) -> Sha256 {
        let docleaf = Docleaf::from_yaml(&leaf.config).unwrap();
        let mut files = Files::new();
        let mut xref = Xref {
            schema: SchemaVersion,
            id: docleaf.id.clone(),
            version: docleaf.version.clone(),
            pages: Vec::new(),
            symbols: Vec::new(),
        };
        for page in &leaf.pages {
            let mut anchors = Vec::new();
            for block in &page.content {
                let (anchor, title) = match block {
                    Block::Heading { anchor, children, .. } => (anchor, plain_text(children)),
                    Block::Symbol { name, kind, anchor, chip, .. } => {
                        xref.symbols.push(XrefSymbol {
                            name: name.clone(),
                            kind: *kind,
                            page: page.id.clone(),
                            anchor: anchor.clone(),
                            chip: chip.clone(),
                        });
                        (anchor, name.clone())
                    }
                    _ => continue,
                };
                anchors.push(XrefAnchor { id: anchor.clone(), title, aliases: Vec::new() });
            }
            xref.pages.push(XrefPage {
                id: page.id.clone(),
                title: page.title.clone(),
                aliases: Vec::new(),
                anchors,
            });
            files.insert(format!("pages/{}.json", page.id), to_json(page));
            files.insert(
                format!("html/{}.html", page.id),
                docbinder_render::html(page).into_bytes(),
            );
        }
        apply_aliases(&docleaf.aliases, &mut xref.pages).unwrap();
        files.insert("xref.json".to_owned(), to_json(&xref));
        files.insert("nav.json".to_owned(), to_json(&leaf.nav));
        for (path, contents) in leaf.assets {
            files.insert(format!("assets/{path}"), contents);
        }
        let hashes: BTreeMap<_, _> =
            files.iter().map(|(name, contents)| (name.clone(), hash(contents))).collect();
        let manifest = json!({
            "schema": 1, "id": docleaf.id, "version": docleaf.version, "title": docleaf.title,
            "owner": docleaf.owner, "primary_docspace": docleaf.primary_docspace,
            "git": { "repository": "https://github.com/example/docs", "commit": "0" },
            "tools": {}, "files": hashes,
        });
        let manifest = to_json(&manifest);
        let package = hash(&manifest);
        files.insert("manifest.json".to_owned(), manifest);
        self.packages.insert(package.as_str().to_owned(), files);
        self.site.add_package(docleaf.id.clone(), docleaf.version.clone(), package.clone());
        if let Some(primary) = docleaf.primary_docspace {
            self.site.set_primary(docleaf.id, primary);
        }
        package
    }

    pub fn add_built(&mut self, files: Files) {
        let manifest: Manifest = serde_json::from_slice(&files["manifest.json"]).unwrap();
        let package = hash(&files["manifest.json"]);
        self.packages.insert(package.as_str().to_owned(), files);
        self.site.add_package(manifest.id.clone(), manifest.version, package);
        if let Some(primary) = manifest.primary_docspace {
            self.site.set_primary(manifest.id, primary);
        }
    }

    pub fn release(&mut self, yaml: &str) {
        let docspace = Docspace::from_yaml(yaml).unwrap();
        let docleafs = docspace
            .docleafs()
            .unwrap()
            .into_iter()
            .map(|(id, version)| {
                let package = self.site.package(&id, &version).unwrap().clone();
                (id, LockedDocleaf { version, package })
            })
            .collect();
        let uses = docspace
            .uses
            .iter()
            .map(|(id, version)| LockedDocspace { id: id.clone(), version: version.clone() })
            .collect();
        self.site.add_release(Lock {
            schema: SchemaVersion,
            id: docspace.id.clone(),
            version: docspace.version.clone(),
            uses,
            nav: docspace.nav,
            docleafs,
        });
        self.site.set_latest(&docspace.id, &docspace.version).unwrap();
    }
}

pub struct Leaf {
    pub config: String,
    pub pages: Vec<Page>,
    pub nav: Nav,
    pub assets: Vec<(String, Vec<u8>)>,
}

impl Leaf {
    pub fn new(config: &str, pages: Value) -> Self {
        let pages: Vec<Page> = serde_json::from_value(pages).unwrap();
        let items: Vec<_> =
            pages.iter().map(|page| json!({ "page": page.id, "title": page.title })).collect();
        let nav = serde_json::from_value(json!({ "schema": 1, "items": items })).unwrap();
        Self { config: config.to_owned(), pages, nav, assets: Vec::new() }
    }

    pub fn example(id: &str) -> Self {
        let root = examples().join("docleafs").join(id);
        let config = std::fs::read_to_string(root.join("docleaf.yaml")).unwrap();
        let docleaf = Docleaf::from_yaml(&config).unwrap();
        let read = docbinder_adapters::adapt(&root, &docleaf, &docleaf.sources[0]);
        assert!(read.diagnostics.is_empty(), "{:?}", read.diagnostics);
        let assets = read.assets.into_iter().map(|asset| (asset.path, asset.contents)).collect();
        Self { config, pages: read.pages, nav: read.nav, assets }
    }
}

pub fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn to_json(value: &impl serde::Serialize) -> Vec<u8> {
    serde_json::to_vec_pretty(value).unwrap()
}

pub fn hash(contents: &[u8]) -> Sha256 {
    let hex = Hasher::digest(contents).iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    });
    Sha256::new(hex).unwrap()
}

pub fn text(value: &str) -> Value {
    json!({ "type": "text", "value": value })
}

pub fn paragraph(value: &str) -> Value {
    json!({ "type": "paragraph", "children": [text(value)] })
}

pub fn heading(level: u8, anchor: &str, title: &str) -> Value {
    json!({ "type": "heading", "level": level, "anchor": anchor, "children": [text(title)] })
}

pub fn link(target: Value, label: &str) -> Value {
    let children = if label.is_empty() { Vec::new() } else { vec![text(label)] };
    json!({ "type": "paragraph", "children": [{
        "type": "link", "ref": target, "children": children,
        "source": { "file": "a.md", "line": 1 }
    }] })
}

pub fn page(id: &str, title: &str, content: Vec<Value>) -> Value {
    let mut blocks = vec![heading(1, id, title)];
    blocks.extend(content);
    json!({ "schema": 1, "id": id, "title": title, "content": blocks })
}

pub fn config(id: &str, version: &str, title: &str, rest: &str) -> String {
    format!(
        "schema: 1\nid: {id}\nversion: \"{version}\"\ntitle: {title}\nowner: team\nsources: [{{ type: markdown, path: . }}]\n{rest}"
    )
}

fn sensor_api() -> Leaf {
    Leaf::new(
        &config("sensor-api", "9.1.0", "Sensor API", "primary_docspace: sensor\n"),
        json!([page(
            "network",
            "Network",
            vec![json!({
                "type": "symbol", "name": "example_network_start", "kind": "function",
                "anchor": "example_network_start",
                "signature": "void example_network_start(void);", "children": []
            })]
        )]),
    )
}

fn network_guide() -> Leaf {
    Leaf::new(
        &config("network-guide", "12.0.0", "Gateway guide", "primary_docspace: gateway\n"),
        json!([page("networks", "Gateway networks", vec![paragraph("A gateway network.")])]),
    )
}

pub fn examples_site() -> MemoryStore {
    let mut store = MemoryStore::default();
    store.add_package(Leaf::example("bootloader-guide"));
    store.add_package(sensor_api());
    store.add_package(network_guide());
    for docspace in ["sensor", "gateway"] {
        let file = examples().join("docspaces").join(docspace).join("docspace.yaml");
        store.release(&std::fs::read_to_string(file).unwrap());
    }
    store
}
