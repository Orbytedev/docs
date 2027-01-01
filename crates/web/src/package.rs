use docbinder_model::{Manifest, Nav, NavPage, Page, PageId, Sha256, Xref};
use serde::de::DeserializeOwned;

use crate::Store;
use crate::failure::Failure;

pub(crate) struct Package<'a, S> {
    store: &'a S,
    pub(crate) hash: Sha256,
}

impl<'a, S: Store> Package<'a, S> {
    pub(crate) fn new(store: &'a S, hash: Sha256) -> Self {
        Self { store, hash }
    }

    async fn read(&self, path: &str) -> Result<Vec<u8>, Failure> {
        let file = self.store.file(&self.hash, path).await?;
        file.ok_or_else(|| Failure::Broken(format!("package {} has no {path}", self.hash)))
    }

    async fn json<T: DeserializeOwned>(&self, path: &str) -> Result<T, Failure> {
        serde_json::from_slice(&self.read(path).await?).map_err(|error| {
            Failure::Broken(format!("cannot read {path} of package {}: {error}", self.hash))
        })
    }

    pub(crate) async fn manifest(&self) -> Result<Manifest, Failure> {
        self.json("manifest.json").await
    }

    pub(crate) async fn nav(&self) -> Result<Nav, Failure> {
        self.json("nav.json").await
    }

    pub(crate) async fn xref(&self) -> Result<Xref, Failure> {
        self.json("xref.json").await
    }

    pub(crate) async fn page(&self, id: &PageId) -> Result<Page, Failure> {
        self.json(&format!("pages/{id}.json")).await
    }

    pub(crate) async fn html(&self, id: &PageId) -> Result<String, Failure> {
        let path = format!("html/{id}.html");
        String::from_utf8(self.read(&path).await?)
            .map_err(|_| Failure::Broken(format!("{path} of package {} is not UTF-8", self.hash)))
    }
}

pub(crate) fn in_order(items: &[NavPage]) -> Vec<&NavPage> {
    items.iter().flat_map(|item| [vec![item], in_order(&item.children)].concat()).collect()
}
