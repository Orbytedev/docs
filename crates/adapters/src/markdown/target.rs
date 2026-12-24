use percent_encoding::percent_decode_str;
use suds_link::AddressError;
use suds_model::{PageId, Ref};

use super::Source;
use crate::files::{self, FileError};

const EXTERNAL_SCHEMES: &[&str] = &["http", "https", "mailto", "tel"];

const IMAGE_EXTENSIONS: &[&str] = &["avif", "gif", "jpeg", "jpg", "png", "svg", "webp"];

pub(super) struct BadTarget {
    pub(super) message: String,
    pub(super) suggestion: Option<&'static str>,
}

impl BadTarget {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), suggestion: None }
    }

    fn suggest(self, suggestion: &'static str) -> Self {
        Self { suggestion: Some(suggestion), ..self }
    }
}

impl Source<'_> {
    pub(super) fn link_target(&self, file: &str, url: &str) -> Result<Ref, BadTarget> {
        if url.is_empty() {
            return Err(BadTarget::new("the link has no address"));
        }
        match suds_link::parse(url) {
            Ok(target) => return Ok(target),
            Err(AddressError::NotInternal) => {}
            Err(error) => return Err(BadTarget::new(format!("{url:?}: {error}"))),
        }
        if let Some(scheme) = scheme(url) {
            return if EXTERNAL_SCHEMES.iter().any(|s| scheme.eq_ignore_ascii_case(s)) {
                Ok(Ref::External { url: url.to_owned() })
            } else {
                Err(BadTarget::new(format!("{:?} links are not allowed", format!("{scheme}:"))))
            };
        }
        self.page_target(file, url)
    }

    fn page_target(&self, file: &str, url: &str) -> Result<Ref, BadTarget> {
        let (path, anchor) = match url.split_once('#') {
            Some((path, anchor)) => {
                let anchor = suds_link::decode_anchor(anchor)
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
        if scheme(url).is_some() {
            return Err(BadTarget::new(format!("image {url:?} is not in the docleaf"))
                .suggest("save the image next to the page and use a relative path"));
        }
        if url.contains(['#', '?']) {
            return Err(BadTarget::new(format!("image {url:?} has a # or ? after the path"))
                .suggest("remove it, or write %23 or %3F when it is part of the file name"));
        }
        let outside = || BadTarget::new(format!("{url:?} leaves the docleaf directory"));
        let path = files::join(files::parent(file), &relative(url, url)?).ok_or_else(outside)?;
        let extension = path.rsplit_once('.').map_or("", |(_, extension)| extension);
        if !IMAGE_EXTENSIONS.iter().any(|known| extension.eq_ignore_ascii_case(known)) {
            return Err(BadTarget::new(format!("{url:?} is not a supported image type"))
                .suggest("use avif, gif, jpeg, jpg, png, svg or webp"));
        }
        if !self.assets.contains_key(&path) {
            let contents =
                files::read_exact_name(self.root, &path).map_err(|error| match error {
                    FileError::Outside => outside(),
                    FileError::NotFound => BadTarget::new(format!("image {url:?} does not exist")),
                    FileError::Io(error) => {
                        BadTarget::new(format!("cannot read image {url:?}: {error}"))
                    }
                })?;
            let contents = if extension.eq_ignore_ascii_case("svg") {
                with_line_feeds(contents)
            } else {
                contents
            };
            self.files.insert(path.clone());
            self.assets.insert(path.clone(), contents);
        }
        Ok(path)
    }
}

fn with_line_feeds(mut contents: Vec<u8>) -> Vec<u8> {
    let is_utf16 = contents.contains(&0);
    if !is_utf16 {
        let mut next = contents.clone().into_iter().skip(1);
        contents.retain(|byte| (*byte, next.next()) != (b'\r', Some(b'\n')));
    }
    contents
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

fn scheme(url: &str) -> Option<&str> {
    let end = url.find([':', '/', '?', '#'])?;
    url[end..].starts_with(':').then_some(&url[..end])
}
