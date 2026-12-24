use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs, io};

use no_comments::check_rust;

const SKIPPED_DIRS: [&str; 5] = [".git", "dist", "examples", "node_modules", "target"];
const UNSUPPORTED: [&str; 7] = ["go", "ts", "tsx", "js", "jsx", "mjs", "css"];

fn main() -> io::Result<ExitCode> {
    let root = env::args_os().nth(1).map_or_else(|| PathBuf::from("."), PathBuf::from);
    let mut problems = Vec::new();
    for path in files(&root)? {
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
        let shown = path.strip_prefix(&root).unwrap_or(&path).display();
        if extension == "rs" {
            for violation in check_rust(&path, &fs::read_to_string(&path)?) {
                problems.push(format!("{shown}:{}: {}", violation.line, violation.text));
            }
        } else if UNSUPPORTED.contains(&extension) {
            problems.push(format!("{shown}: no-comments cannot check .{extension} files yet"));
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
