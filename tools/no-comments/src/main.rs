use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs, io};

use no_comments::{Language, check};

const SKIPPED_DIRS: [&str; 5] = [".git", "dist", "examples", "node_modules", "target"];

fn main() -> io::Result<ExitCode> {
    let root = env::args_os().nth(1).map_or_else(|| PathBuf::from("."), PathBuf::from);
    let mut problems = Vec::new();
    for path in files(&root)? {
        let Some(language) = Language::of(&path) else { continue };
        let shown = path.strip_prefix(&root).unwrap_or(&path);
        let source = fs::read_to_string(&path).map_err(|error| {
            io::Error::new(error.kind(), format!("cannot read {}: {error}", shown.display()))
        })?;
        for violation in check(language, shown, &source) {
            problems.push(format!("{}:{}: {}", shown.display(), violation.line, violation.text));
        }
    }
    if problems.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    eprintln!("{}", problems.join("\n"));
    eprintln!("\nRemove these comments. CLAUDE.md lists the exceptions.");
    Ok(ExitCode::FAILURE)
}

fn files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_dir() {
            found.push(path);
        } else if !SKIPPED_DIRS.iter().any(|name| entry.file_name() == *name) {
            found.extend(files(&path)?);
        }
    }
    found.sort();
    Ok(found)
}
