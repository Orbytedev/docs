use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};
use semver::Version;

/// Prepares a release of the Docbinder tool and checks its version and changelog.
#[derive(Parser)]
#[command(name = "docbinder-release")]
struct Cli {
    /// Root of the workspace
    #[arg(long, default_value = ".")]
    root: PathBuf,
    #[command(subcommand)]
    command: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Set a new version in Cargo.toml, Cargo.lock and CHANGELOG.md, without committing
    Prepare {
        /// New version, as X.Y.Z or X.Y.Z-rc.N
        version: Version,
    },
    /// Check that the changelog covers the version in Cargo.toml
    Check {
        /// Tag that must name that version, as vX.Y.Z
        #[arg(long)]
        tag: Option<String>,
    },
    /// Print the tag to create if the version is higher than in an earlier Cargo.toml
    Tag {
        /// Root Cargo.toml as it was before the change
        #[arg(long)]
        previous: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let done = match cli.command {
        Task::Prepare { version } => prepare(&cli.root, &version).map(Some),
        Task::Check { tag } => check(&cli.root, tag.as_deref()).map(Some),
        Task::Tag { previous } => tag(&cli.root, &previous),
    };
    match done {
        Ok(message) => {
            if let Some(message) = message {
                println!("{message}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn prepare(root: &Path, version: &Version) -> Result<String, String> {
    let manifest = root.join("Cargo.toml");
    let changelog = root.join("CHANGELOG.md");
    let today = jiff::Zoned::now().date().to_string();
    let old_manifest = read(&manifest)?;
    let old_changelog = read(&changelog)?;
    let prepared = docbinder_release::prepare(&old_manifest, &old_changelog, version, &today)?;
    let lock = root.join("Cargo.lock");
    let old_lock = read(&lock)?;
    let written = write(&manifest, &prepared.manifest)
        .and_then(|()| write(&changelog, &prepared.changelog))
        .and_then(|()| update_lock_file(root));
    if let Err(error) = written {
        return Err(restore(
            error,
            &[(&manifest, &old_manifest), (&changelog, &old_changelog), (&lock, &old_lock)],
        ));
    }
    Ok(format!(
        "Prepared {version}. Review the diff, then open a pull request named \"Release v{version}\"."
    ))
}

fn restore(cause: String, files: &[(&Path, &str)]) -> String {
    let failures: Vec<String> =
        files.iter().filter_map(|(path, text)| write(path, text).err()).collect();
    if failures.is_empty() {
        format!("{cause}; nothing was changed")
    } else {
        format!("{cause}; could not restore every file: {}", failures.join("; "))
    }
}

fn check(root: &Path, tag: Option<&str>) -> Result<String, String> {
    let version = docbinder_release::workspace_version(&read(&root.join("Cargo.toml"))?)?;
    docbinder_release::check(&version, &read(&root.join("CHANGELOG.md"))?, tag)?;
    Ok(format!("Version {version} and the changelog agree."))
}

fn tag(root: &Path, previous: &Path) -> Result<Option<String>, String> {
    docbinder_release::new_tag(
        &read(previous)?,
        &read(&root.join("Cargo.toml"))?,
        &read(&root.join("CHANGELOG.md"))?,
    )
}

fn update_lock_file(root: &Path) -> Result<(), String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .args(["update", "--workspace"])
        .current_dir(root)
        .status()
        .map_err(|error| format!("cannot run cargo: {error}"))?;
    if status.success() { Ok(()) } else { Err("`cargo update --workspace` failed".to_owned()) }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}
