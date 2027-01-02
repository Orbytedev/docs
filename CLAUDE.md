# Docbinder

A new docs publishing system. The `docs` CLI (Rust) reads Markdown, Doxygen XML and DITA, builds one
package per docleaf, and publishes by docspace.

- Design: `docs/design.md`. If the code and the design differ, ask instead of choosing yourself.
- Directory layout and what is done: `README.md`.

## Commands

```sh
cargo test --workspace --locked
cargo test -p docbinder-link --test resolve        # a single test file
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo deny --all-features --locked check       # advisories, licenses, sources; needs cargo-deny
cargo about generate --frozen -m crates/cli/Cargo.toml -o THIRD-PARTY-LICENSES.md about.hbs   # after changing dependencies
cargo run --locked -p no-comments              # find comments that are not allowed
cargo llvm-cov --workspace --locked --lcov --output-path target/lcov.info   # needs cargo-llvm-cov
cargo run --locked -p docbinder-coverage -- --lcov target/lcov.info         # coverage limits
cargo run --locked -p docbinder-release -- check    # version and CHANGELOG.md agree
UPDATE_SCHEMAS=1 cargo test -p docbinder-model --test schemas schemas_match   # regenerate schemas/
UPDATE_EXPECTED=1 cargo test -p docbinder-adapters --test examples          # regenerate golden output
```

CI runs `fmt --check`, `no-comments`, `clippy`, `doc`, `test`, the coverage limits and `cargo deny`. The
limits are line coverage of 95% for the workspace, 93% for each core part and 80% for the Rust lines a PR
adds; do not lower one to get a green run. Run `fmt --check`, `no-comments`, `clippy`, `doc` and `test` before
pushing; after changing dependencies, also run `cargo deny` and `cargo about` (after `cargo fetch --locked`).

For the test step, `cargo test --workspace --locked` is enough locally. Testing with the network cut off is a
separate CI step; `CONTRIBUTING.md` shows how to run it the way CI does.

A PR that changes behavior adds a line to the `Unreleased` section of `CHANGELOG.md`. Versioning and how to
release are in `docs/release.md`.

## Concepts

- **Docspace:** the table of contents of one product, with a version (`docspace.yaml`).
- **Docleaf:** a standalone chapter with its own ID and version (`docleaf.yaml`). A docleaf can be in several
  docspaces.
- **Lock:** the exact versions and hashes of the docleafs, plus the menu, of a published docspace. The CLI
  generates it; never edit it by hand.
- **Primary docspace** (`primary_docspace`): where a docleaf has its home URL, and the fallback target of links.

## Rules to keep

- A new docleaf version must not change a published docspace. The team that owns the docspace approves first.
- Packages are immutable, and building twice must give identical results. Do not write build time or absolute
  paths into a package, and always sort file lists.
- Links in a package are stored unresolved (`Ref`), because the target depends on the docspace being read.
- An unknown content block or a broken link is an error, never skipped. An unfinished command returns a
  non-zero exit code.
- Checking docs in a PR from a fork must not need secrets.

## Internal links

All three sources share `leaf://<docleaf>/<page>#<anchor>`,
`space://<docspace>@<version>/<docleaf>/<page>` and `sym://<docleaf>/<name>?chip=<chip>`.

`leaf://` and `sym://` take the first place that has the target docleaf:

1. The docleaf being read.
2. The docspace being read.
3. The docspaces in `uses`, in the order written.
4. The primary docspace of the target docleaf, at `latest`.
5. Otherwise it is an error.

Parsing addresses and picking targets happens only in `crates/link`; other code calls that crate and does not
reimplement it.

## External tool traps

- Doxygen leaves `[x](leaf:name)` as plain text without an error, so `//` is required.
- Doxygen only warns about a wrong `@ref`, and the XML loses the link. Read the warnings and treat them as
  errors.
- Doxygen drops a docleaf's struct when a tag file has a struct with the same name. Run once without tag files
  to get the docleaf's names, then remove those names from the tag files.
- DITA-OT emits `<xref>` without `href` for a wrong `keyref` and still succeeds. Treat every `<xref>` without
  `href` as an error.
- DITA peer maps lose link targets. Use `keydef` with `href="leaf://…"`, `scope="external"`, `format="html"`.

## Writing code

- The types in `crates/model` are the source of `schemas/`. Do not edit `schemas/` by hand; change the types
  and regenerate. The API (Go) and UI (TypeScript) depend on these schemas, so changing a schema changes the
  shared contract.
- Types read from files use `deny_unknown_fields`. IDs, versions and page names use `Id`, `Version`,
  `PageId`, not `String`.
- Write tests first. A new link rule adds a row to the table in `crates/link/tests/`.
- Content in `examples/` is made up. Links in `examples/docleafs` must always work; put broken links in
  `examples/broken` and record them in the table in `examples/README.md`.

## Tests and pull requests

- A bug fix PR has a test that fails without the fix and passes with it. The PR description names the test.
- Fix a failing test. Do not delete, skip or weaken it to get a green run. A flaky test gets a GitHub issue.
- One PR does one thing. Put unrelated refactoring or cleanup in its own PR.

## No comments

The default is no comment. To explain something, choose a better name, extract a function, write a test or put
it in the PR description. Keep only these six kinds; when unsure, delete it:

1. A license header at the top of a file: `// Copyright …` or `// SPDX-License-Identifier: …`.
2. Odd behavior of an external library or platform that we cannot fix:
   `// EXTERNAL(doxygen): drops the link without an error.`
3. A link to an issue or RFC explaining a constraint the code cannot express. The comment must have an
   `https://` URL.
4. Doc comments (`///`, `//!`) for public APIs, including field descriptions that go into `schemas/` and clap
   `--help` text. Not for private items or test files. Other languages must write them on the line directly
   above:
   - Go: `//` above an exported name, or `// Package <name>` above `package`.
   - TypeScript, JavaScript: `/** */` above an `export`.
5. `// prettier-ignore`, only in `ui/`.
6. Go `//go:` directives, such as `//go:embed`, `//go:build`, `//go:generate`.

Generated Go files, with `// Code generated … DO NOT EDIT.` before `package`, are not checked.

`tools/no-comments` checks this for Rust, Go, TypeScript, JavaScript and CSS, except in `examples/`. Do not add
new exceptions without agreement.

## Language

- **PR title and description:** English or Vietnamese. The description always follows
  `.github/pull_request_template.md`: keep its headings and fill in every section.
- **GitHub issues:** English or Vietnamese, following the templates in `.github/ISSUE_TEMPLATE/`.
- **README:** `README.md` is the default, in English; `README.vi.md` is in Vietnamese. Change both together.
- **CLAUDE.md, CONTRIBUTING.md, SECURITY.md, CHANGELOG.md:** English.
- **Other project documents** (`docs/`): Vietnamese. Keep technical terms in English.
- **English only:** everything shown in the app and CLI (messages, errors, help), names in code, doc comments.

## Assumed, not yet confirmed

The team can maintain Rust; AWS is used (S3, CloudFront); 1.0 has no private docs; the DITA sets have no custom
DTD. Do not build the API or cloud parts before the local version is complete.
