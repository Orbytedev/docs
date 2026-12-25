use std::collections::BTreeMap;
use std::path::Path;

use crate::Asset;
use crate::address::BadTarget;
use crate::files::{self, FileError};

const IMAGE_EXTENSIONS: &[&str] = &["avif", "gif", "jpeg", "jpg", "png", "svg", "webp"];

#[derive(Default)]
pub(crate) struct Assets(BTreeMap<String, Vec<u8>>);

impl Assets {
    pub(crate) fn add_image(
        &mut self,
        root: &Path,
        path: &str,
        url: &str,
    ) -> Result<(), BadTarget> {
        let extension = path.rsplit_once('.').map_or("", |(_, extension)| extension);
        if !IMAGE_EXTENSIONS.iter().any(|known| extension.eq_ignore_ascii_case(known)) {
            return Err(BadTarget::new(format!("{url:?} is not a supported image type"))
                .suggest("use avif, gif, jpeg, jpg, png, svg or webp"));
        }
        if self.0.contains_key(path) {
            return Ok(());
        }
        let contents = files::read_exact_name(root, path).map_err(|error| match error {
            FileError::Outside => outside(url),
            FileError::NotFound => BadTarget::new(format!("image {url:?} does not exist")),
            FileError::Io(error) => BadTarget::new(format!("cannot read image {url:?}: {error}")),
        })?;
        let is_svg = extension.eq_ignore_ascii_case("svg");
        let contents = if is_svg { with_line_feeds(contents) } else { contents };
        self.0.insert(path.to_owned(), contents);
        Ok(())
    }

    pub(crate) fn paths(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }

    pub(crate) fn finish(self) -> Vec<Asset> {
        self.0.into_iter().map(|(path, contents)| Asset { path, contents }).collect()
    }
}

pub(crate) fn outside(url: &str) -> BadTarget {
    BadTarget::new(format!("{url:?} leaves the docleaf directory"))
}

fn with_line_feeds(mut contents: Vec<u8>) -> Vec<u8> {
    let is_utf16 = contents.contains(&0);
    if !is_utf16 {
        let mut next = contents.clone().into_iter().skip(1);
        contents.retain(|byte| (*byte, next.next()) != (b'\r', Some(b'\n')));
    }
    contents
}
