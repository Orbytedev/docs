use docbinder_model::{PageId, Ref};
use percent_encoding::percent_decode_str;

use super::Source;
use crate::address::{self, BadTarget};
use crate::files;

impl Source<'_> {
    pub(super) fn link_target(&self, file: &str, url: &str) -> Result<Ref, BadTarget> {
        match address::read(url)? {
            Some(target) => Ok(target),
            None => self.page_target(file, url),
        }
    }

    fn page_target(&self, file: &str, url: &str) -> Result<Ref, BadTarget> {
        let (path, anchor) = match url.split_once('#') {
            Some((path, anchor)) => {
                let anchor = docbinder_link::decode_anchor(anchor)
                    .map_err(|error| BadTarget::new(format!("{url:?}: {error}")))?;
                (path, Some(anchor))
            }
            None => (url, None),
        };
        let path = if path.is_empty() { file.to_owned() } else { page_path(file, url, path)? };
        let name = self.page_name(&path).ok_or_else(|| leaves_source(url))?;
        let page = PageId::new(name).map_err(|error| BadTarget::new(error.to_string()))?;
        Ok(Ref::Leaf { leaf: self.docleaf.clone(), page: Some(page), anchor })
    }

    pub(super) fn copy_image(&mut self, file: &str, url: &str) -> Result<String, BadTarget> {
        if address::scheme(url).is_some() {
            return Err(BadTarget::new(format!("image {url:?} is not in the docleaf"))
                .suggest("save the image next to the page and use a relative path"));
        }
        if url.contains(['#', '?']) {
            return Err(BadTarget::new(format!("image {url:?} has a # or ? after the path"))
                .suggest("remove it, or write %23 or %3F when it is part of the file name"));
        }
        let outside = || BadTarget::new(format!("{url:?} leaves the docleaf directory"));
        let path = files::join(files::parent(file), &relative(url, url)?).ok_or_else(outside)?;
        self.assets.add_image(self.root, &path, url)?;
        Ok(path)
    }
}

fn page_path(file: &str, url: &str, path: &str) -> Result<String, BadTarget> {
    let path = relative(url, path)?;
    if !path.ends_with(".md") {
        return Err(BadTarget::new(format!("{url:?} is not a Markdown page"))
            .suggest("link to a .md file, leaf://, space://, sym:// or a full URL"));
    }
    files::join(files::parent(file), &path).ok_or_else(|| leaves_source(url))
}

fn leaves_source(url: &str) -> BadTarget {
    BadTarget::new(format!("{url:?} leaves the source directory"))
        .suggest("use leaf://<docleaf>/<page> to link to another docleaf")
}

fn relative(url: &str, path: &str) -> Result<String, BadTarget> {
    let path = decode(path)?;
    if path.starts_with('/') {
        return Err(BadTarget::new(format!("{url:?} must be a relative path")));
    }
    Ok(path)
}

fn decode(text: &str) -> Result<String, BadTarget> {
    percent_decode_str(text)
        .decode_utf8()
        .map(Into::into)
        .map_err(|_| BadTarget::new(format!("{text:?} is not UTF-8 after decoding %")))
}
