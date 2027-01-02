# Changelog

Notable changes to Docbinder. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
versions follow [SemVer](https://semver.org/). The CLI, API and web share one version; see
[docs/release.md](docs/release.md) for how to release.

## [Unreleased]

## [0.1.0] - 2027-01-02

### Added

- `docs build`: builds the package of a docleaf from Markdown, Doxygen or DITA.
- `docs check`: checks the content and links of docleafs and docspaces without using the network.
- `docs serve`: previews docs locally, with tabs and a menu.
- Internal links `leaf://`, `space://` and `sym://`, with targets picked for the docspace being read.
- JSON Schemas for `docleaf.yaml`, `docspace.yaml`, `docspace.lock` and the JSON files in a package.
- `docs` binaries for macOS, Linux and Windows with SHA-256 checksums, published when a release pull request is merged or a `vX.Y.Z` tag is pushed.
- Release archives include the license notices of third-party libraries (`THIRD-PARTY-LICENSES.md`).

### Changed

- The project is now named Docbinder. Release files are named `docbinder-cli-<target>`.

### Removed

- The warning for hardcoded URLs of an external docs website. Names in `examples/` are now neutral made-up names.
