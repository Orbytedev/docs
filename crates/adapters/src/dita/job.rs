use std::collections::BTreeMap;
use std::path::Path;

use super::Failure;
use super::xml;

const FILE: &str = ".job.xml";

const FORMATS_THAT_ARE_PARSED: &[&str] = &["dita", "ditamap", "ditaval"];

pub(super) struct Job {
    pub(super) map: String,
    files: BTreeMap<String, File>,
}

pub(super) struct File {
    pub(super) source: String,
    pub(super) result: String,
    pub(super) format: Option<String>,
}

impl File {
    pub(super) fn is_parsed(&self) -> bool {
        self.format.as_deref().is_some_and(|format| FORMATS_THAT_ARE_PARSED.contains(&format))
    }

    pub(super) fn is_code(&self) -> bool {
        self.format.as_deref() == Some("coderef")
    }
}

impl Job {
    pub(super) fn read(directory: &Path) -> Result<Self, Failure> {
        let text = xml::load(directory, FILE)?;
        let document = xml::parse(&text)?;
        let mut job = Self { map: String::new(), files: BTreeMap::new() };
        for node in document.descendants().filter(|node| node.has_tag_name("file")) {
            let attribute = |name| node.attribute(name).map(str::to_owned);
            let (Some(uri), Some(source)) = (attribute("uri"), attribute("src")) else { continue };
            if node.attribute("input") == Some("true") {
                job.map.clone_from(&uri);
            }
            let result = attribute("result").unwrap_or_else(|| source.clone());
            job.files.insert(uri, File { source, result, format: attribute("format") });
        }
        Ok(job)
    }

    pub(super) fn get(&self, uri: &str) -> Option<&File> {
        self.files.get(uri)
    }

    pub(super) fn uris(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub(super) fn files(&self) -> impl Iterator<Item = &File> {
        self.files.values()
    }
}
