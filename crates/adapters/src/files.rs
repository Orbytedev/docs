use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) enum FileError {
    Outside,
    NotFound,
    Io(io::Error),
}

impl From<io::Error> for FileError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::NotFound { Self::NotFound } else { Self::Io(error) }
    }
}

pub(crate) fn join(base: &str, relative: &str) -> Option<String> {
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

pub(crate) fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

pub(crate) fn locate(root: &Path, path: &str) -> Result<PathBuf, FileError> {
    let found = fs::canonicalize(root.join(path))?;
    if found.starts_with(fs::canonicalize(root)?) { Ok(found) } else { Err(FileError::Outside) }
}

pub(crate) fn read(root: &Path, path: &str) -> Result<Vec<u8>, FileError> {
    Ok(fs::read(locate(root, path)?)?)
}
