use std::fmt;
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

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Outside => f.write_str("the path leaves the docleaf directory"),
            Self::NotFound => f.write_str("the file does not exist"),
            Self::Io(error) => write!(f, "cannot read the file: {error}"),
        }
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

pub(crate) fn locate_exact_name(root: &Path, path: &str) -> Result<PathBuf, FileError> {
    let found = locate(root, path)?;
    if has_exact_name(root, path)? { Ok(found) } else { Err(FileError::NotFound) }
}

pub(crate) fn read_exact_name(root: &Path, path: &str) -> Result<Vec<u8>, FileError> {
    Ok(fs::read(locate_exact_name(root, path)?)?)
}

fn has_exact_name(root: &Path, path: &str) -> io::Result<bool> {
    let mut dir = root.to_owned();
    for part in path.split('/').filter(|part| !part.is_empty()) {
        let mut names = fs::read_dir(&dir)?.filter_map(Result::ok).map(|entry| entry.file_name());
        if !names.any(|name| name == part) {
            return Ok(false);
        }
        dir.push(part);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_must_match_the_case_on_every_system() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("img")).unwrap();
        fs::write(dir.path().join("img/a.png"), b"").unwrap();
        for (path, matches) in [
            ("img/a.png", true),
            ("img/A.png", false),
            ("Img/a.png", false),
            ("img", true),
            ("Img", false),
            ("", true),
        ] {
            assert_eq!(has_exact_name(dir.path(), path).unwrap(), matches, "{path}");
        }
    }
}
