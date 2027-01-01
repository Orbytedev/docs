use docbinder_release::{check, new_tag, prepare};
use semver::Version;

const EMPTY: &str = "# Changelog\n\n## [Unreleased]\n";
const PENDING: &str = "# Changelog\n\n## [Unreleased]\n\n### Added\n\n- A thing.\n";
const RELEASED: &str =
    "# Changelog\n\n## [Unreleased]\n\n## [0.1.0] - 2026-12-26\n\n### Added\n\n- A thing.\n";

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn manifest(version: &str) -> String {
    format!(
        "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"{version}\"\nedition = \"2024\"\n"
    )
}

#[test]
fn accepted_states() {
    let cases = [
        ("0.0.0", EMPTY, None),
        ("0.0.0", PENDING, None),
        ("0.1.0", RELEASED, None),
        ("0.1.0", RELEASED, Some("v0.1.0")),
        ("0.1.0-rc.1", PENDING, Some("v0.1.0-rc.1")),
        ("0.1.0-rc.2", RELEASED, Some("v0.1.0-rc.2")),
    ];
    for (current, changelog, tag) in cases {
        assert_eq!(check(&version(current), changelog, tag), Ok(()), "{current} {tag:?}");
    }
}

#[test]
fn rejected_states() {
    let cases = [
        ("0.1.0-beta.1", PENDING, None, "X.Y.Z or X.Y.Z-rc.N"),
        ("0.1.0+build", PENDING, None, "X.Y.Z or X.Y.Z-rc.N"),
        ("0.1.0", "# Changelog\n", None, "no \"## [Unreleased]\" section"),
        ("0.1.0", PENDING, None, "no \"## [0.1.0] - YYYY-MM-DD\" section"),
        ("0.1.0", "## [Unreleased]\n## [0.1.0]\n- a\n", None, "no date"),
        ("0.1.0", "## [Unreleased]\n## [0.1.0] - soon\n- a\n", None, "no date"),
        ("0.1.0", "## [Unreleased]\n## [0.1.0] - 2026-12-26\n", None, "lists no change"),
        ("0.1.0-rc.1", EMPTY, None, "lists no change"),
        ("0.1.0", RELEASED, Some("v0.2.0"), "tag v0.2.0 does not match version 0.1.0"),
        ("0.1.0", RELEASED, Some("0.1.0"), "tag 0.1.0 does not match version 0.1.0"),
        ("0.0.0", PENDING, Some("v0.0.0"), "0.0.0 means nothing has been released"),
    ];
    for (current, changelog, tag, expected) in cases {
        let error = check(&version(current), changelog, tag).unwrap_err();
        assert!(error.contains(expected), "{current} {tag:?}: {error}");
    }
}

#[test]
fn a_release_moves_unreleased_changes_under_the_new_version() {
    let prepared = prepare(&manifest("0.0.0"), PENDING, &version("0.1.0"), "2026-12-26").unwrap();
    assert_eq!(prepared.manifest, manifest("0.1.0"));
    assert_eq!(
        prepared.changelog,
        "# Changelog\n\n## [Unreleased]\n\n## [0.1.0] - 2026-12-26\n\n### Added\n\n- A thing.\n"
    );
}

#[test]
fn a_release_candidate_leaves_the_changelog_unchanged() {
    let prepared =
        prepare(&manifest("0.0.0"), PENDING, &version("0.1.0-rc.1"), "2026-12-26").unwrap();
    assert_eq!(prepared.manifest, manifest("0.1.0-rc.1"));
    assert_eq!(prepared.changelog, PENDING);
}

#[test]
fn a_release_follows_its_release_candidates() {
    let prepared =
        prepare(&manifest("0.1.0-rc.2"), PENDING, &version("0.1.0"), "2026-12-26").unwrap();
    assert_eq!(prepared.manifest, manifest("0.1.0"));
}

#[test]
fn releases_that_cannot_be_prepared() {
    let cases = [
        ("0.1.0", PENDING, "0.1.0", "not newer than 0.1.0"),
        ("0.2.0", PENDING, "0.1.1", "not newer than 0.2.0"),
        ("0.1.0", PENDING, "0.1.0-rc.1", "not newer than 0.1.0"),
        ("0.0.0", EMPTY, "0.1.0", "lists no change"),
        ("0.0.0", EMPTY, "0.1.0-rc.1", "lists no change"),
        ("0.0.0", PENDING, "0.1.0-beta", "X.Y.Z or X.Y.Z-rc.N"),
        ("0.0.0", RELEASED, "0.1.0", "already has a section for 0.1.0"),
    ];
    for (current, changelog, next, expected) in cases {
        let error =
            prepare(&manifest(current), changelog, &version(next), "2026-12-26").unwrap_err();
        assert!(error.contains(expected), "{current} -> {next}: {error}");
    }
}

#[test]
fn a_release_splits_the_unreleased_heading_not_text_that_mentions_it() {
    let changelog = "Add changes to `## [Unreleased]`.\n\n## [Unreleased]\n\n- A thing.\n";
    let prepared = prepare(&manifest("0.0.0"), changelog, &version("0.1.0"), "2026-12-26").unwrap();
    assert_eq!(
        prepared.changelog,
        "Add changes to `## [Unreleased]`.\n\n## [Unreleased]\n\n## [0.1.0] - 2026-12-26\n\n- A thing.\n"
    );
}

#[test]
fn a_yanked_release_keeps_its_date() {
    let changelog = "## [Unreleased]\n## [0.1.0] - 2026-12-26 [YANKED]\n- A thing.\n";
    assert_eq!(check(&version("0.1.0"), changelog, None), Ok(()));
}

#[test]
fn a_higher_version_gets_a_tag() {
    let cases = [
        ("0.0.0", "0.1.0", RELEASED, "v0.1.0"),
        ("0.1.0-rc.2", "0.1.0", RELEASED, "v0.1.0"),
        ("0.1.0", "0.2.0-rc.1", PENDING, "v0.2.0-rc.1"),
    ];
    for (before, after, changelog, tag) in cases {
        let found = new_tag(&manifest(before), &manifest(after), changelog);
        assert_eq!(found, Ok(Some(tag.to_owned())), "{before} -> {after}");
    }
}

#[test]
fn a_version_that_did_not_go_up_gets_no_tag() {
    for (before, after) in [("0.1.0", "0.1.0"), ("0.2.0", "0.1.0"), ("0.0.0", "0.0.0")] {
        let found = new_tag(&manifest(before), &manifest(after), RELEASED);
        assert_eq!(found, Ok(None), "{before} -> {after}");
    }
}

#[test]
fn a_higher_version_without_its_notes_is_refused() {
    let error = new_tag(&manifest("0.1.0"), &manifest("0.2.0"), RELEASED).unwrap_err();
    assert!(error.contains("no \"## [0.2.0] - YYYY-MM-DD\" section"), "{error}");
}
