//! Rules for the version and the changelog of the Docbinder tool.

use semver::{Prerelease, Version};
use toml_edit::DocumentMut;

const UNRELEASED: &str = "## [Unreleased]";

/// The new contents of the files that a release changes.
#[derive(Debug)]
pub struct Prepared {
    /// Text of the root `Cargo.toml`.
    pub manifest: String,
    /// Text of `CHANGELOG.md`.
    pub changelog: String,
}

/// Reads `workspace.package.version` from the text of the root `Cargo.toml`.
pub fn workspace_version(manifest: &str) -> Result<Version, String> {
    let document = parse_manifest(manifest)?;
    let text = document
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(|version| version.as_str())
        .ok_or("Cargo.toml has no workspace.package.version")?;
    Version::parse(text).map_err(|error| format!("invalid version {text} in Cargo.toml: {error}"))
}

/// Checks that the changelog covers the version and that the tag, if given, names it.
pub fn check(version: &Version, changelog: &str, tag: Option<&str>) -> Result<(), String> {
    require_release_form(version)?;
    require_unreleased_section(changelog)?;
    if let Some(tag) = tag {
        if tag != format!("v{version}") {
            return Err(format!("tag {tag} does not match version {version} in Cargo.toml"));
        }
        if is_unreleased(version) {
            return Err("0.0.0 means nothing has been released, so it cannot be tagged".to_owned());
        }
    }
    if is_unreleased(version) {
        Ok(())
    } else if version.pre.is_empty() {
        require_released_section(changelog, version)
    } else {
        require_candidate_notes(changelog, version)
    }
}

/// Names the tag to create when `manifest` raises the version of `previous_manifest`.
pub fn new_tag(
    previous_manifest: &str,
    manifest: &str,
    changelog: &str,
) -> Result<Option<String>, String> {
    let previous = workspace_version(previous_manifest)?;
    let version = workspace_version(manifest)?;
    if version <= previous {
        return Ok(None);
    }
    let tag = format!("v{version}");
    check(&version, changelog, Some(&tag))?;
    Ok(Some(tag))
}

/// Moves the workspace to `next`. A release candidate keeps its changes under Unreleased.
pub fn prepare(
    manifest: &str,
    changelog: &str,
    next: &Version,
    date: &str,
) -> Result<Prepared, String> {
    require_release_form(next)?;
    require_unreleased_section(changelog)?;
    let current = workspace_version(manifest)?;
    if *next <= current {
        return Err(format!("{next} is not newer than {current}"));
    }
    if section(changelog, &next.to_string()).is_some() {
        return Err(format!("CHANGELOG.md already has a section for {next}"));
    }
    if !section(changelog, "Unreleased").is_some_and(|unreleased| unreleased.lists_changes) {
        return Err(format!("\"{UNRELEASED}\" in CHANGELOG.md lists no change to release"));
    }
    let mut document = parse_manifest(manifest)?;
    document["workspace"]["package"]["version"] = toml_edit::value(next.to_string());
    let changelog = if next.pre.is_empty() {
        add_release_heading(changelog, next, date)
    } else {
        changelog.to_owned()
    };
    Ok(Prepared { manifest: document.to_string(), changelog })
}

fn add_release_heading(changelog: &str, version: &Version, date: &str) -> String {
    changelog
        .split_inclusive('\n')
        .map(|line| match line.strip_prefix(UNRELEASED) {
            Some(rest) => format!("{UNRELEASED}\n\n## [{version}] - {date}{rest}"),
            None => line.to_owned(),
        })
        .collect()
}

fn parse_manifest(manifest: &str) -> Result<DocumentMut, String> {
    manifest.parse().map_err(|error| format!("invalid Cargo.toml: {error}"))
}

fn is_unreleased(version: &Version) -> bool {
    *version == Version::new(0, 0, 0)
}

fn require_release_form(version: &Version) -> Result<(), String> {
    let candidate = version
        .pre
        .as_str()
        .strip_prefix("rc.")
        .is_some_and(|number| number.parse::<u32>().is_ok());
    if version.build.is_empty() && (version.pre == Prerelease::EMPTY || candidate) {
        Ok(())
    } else {
        Err(format!("version {version} is not of the form X.Y.Z or X.Y.Z-rc.N"))
    }
}

struct Section {
    date: Option<String>,
    lists_changes: bool,
}

fn section(changelog: &str, name: &str) -> Option<Section> {
    let heading = format!("## [{name}]");
    let mut lines = changelog.lines();
    let rest = lines.find_map(|line| line.strip_prefix(&heading))?;
    Some(Section {
        date: rest
            .trim()
            .strip_prefix("- ")
            .map(|date| date.trim_end_matches("[YANKED]").trim_end().to_owned()),
        lists_changes: lines
            .take_while(|line| !line.starts_with("## "))
            .any(|line| line.starts_with("- ")),
    })
}

fn require_unreleased_section(changelog: &str) -> Result<(), String> {
    section(changelog, "Unreleased")
        .map(drop)
        .ok_or_else(|| format!("CHANGELOG.md has no \"{UNRELEASED}\" section"))
}

fn require_released_section(changelog: &str, version: &Version) -> Result<(), String> {
    let heading = format!("## [{version}] - YYYY-MM-DD");
    let found = section(changelog, &version.to_string())
        .ok_or_else(|| format!("CHANGELOG.md has no \"{heading}\" section"))?;
    if !found.date.is_some_and(|date| date.parse::<jiff::civil::Date>().is_ok()) {
        return Err(format!("the section for {version} in CHANGELOG.md has no date: {heading}"));
    }
    if !found.lists_changes {
        return Err(format!("the section for {version} in CHANGELOG.md lists no change"));
    }
    Ok(())
}

fn require_candidate_notes(changelog: &str, version: &Version) -> Result<(), String> {
    let stable = Version::new(version.major, version.minor, version.patch);
    let notes = [version.to_string(), stable.to_string(), "Unreleased".to_owned()]
        .iter()
        .find_map(|name| section(changelog, name));
    if notes.is_some_and(|notes| notes.lists_changes) {
        Ok(())
    } else {
        Err(format!("CHANGELOG.md lists no change for {version}"))
    }
}
