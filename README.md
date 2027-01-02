# Docbinder

[![CI](https://github.com/Orbytedev/docs/actions/workflows/ci.yml/badge.svg)](https://github.com/Orbytedev/docs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

English | [Tiếng Việt](README.vi.md)

A unified docs tool: it compiles several source formats into one format that you can preview in a browser.
The `docs` CLI reads Markdown, Doxygen and DITA, builds a package for each chapter and assembles the
chapters into the docs of each product.

> [!NOTE]
> The project is under development and has no stable release yet. Everything runs locally today: build, check and
> preview. Publishing to a server or your own domain is not built yet, see [Roadmap](#roadmap).

![A docs page shown by docs serve](docs/images/serve.png)

## Contents

- [Features](#features)
- [Concepts](#concepts)
- [Installation](#installation)
- [Quick start](#quick-start)
- [Usage](#usage)
- [Roadmap](#roadmap)
- [Development](#development)
- [Contributing](#contributing)
- [License](#license)

## Features

- Markdown, [Doxygen](docs/doxygen.md) and [DITA](docs/dita.md) sources share one package format.
- One chapter can serve several products. Links open the right copy for the docs being read.
- `docs check` reports broken links, anchors and symbols without using the network.
- Building the same source twice gives identical packages.
- Every page comes as JSON, HTML and Markdown.
- [`docs serve`](docs/serve.md) previews docs locally, with tabs and a menu, readable without JavaScript.

## Concepts

| Concept | Meaning | File |
| --- | --- | --- |
| Docleaf | A standalone chapter with its own ID and version. It can be in several docspaces. | `docleaf.yaml` |
| Docspace | The table of contents of one product, with a version. | `docspace.yaml` |
| Lock | The exact versions and hashes of the docleafs, plus the menu, of a published docspace. | `docspace.lock` |
| Primary docspace | Where a docleaf has its home URL, and the fallback target of links. | `primary_docspace` |

## Installation

Only prereleases are on the [Releases](https://github.com/Orbytedev/docs/releases) page so far.

### From a release

Archives exist for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `aarch64-unknown-linux-musl`,
`x86_64-unknown-linux-musl` (`.tar.xz`) and `x86_64-pc-windows-msvc` (`.zip`). On Linux or macOS, set the
version and your target, then:

```sh
VERSION=0.1.0-rc.4
TARGET=x86_64-unknown-linux-musl
FILE=docbinder-cli-$TARGET.tar.xz
URL=https://github.com/Orbytedev/docs/releases/download/v$VERSION
curl -fLO "$URL/$FILE" -fLO "$URL/$FILE.sha256"
shasum -a 256 -c "$FILE.sha256" &&
  tar -xf "$FILE" &&
  mkdir -p ~/.local/bin &&
  cp "docbinder-cli-$TARGET/docs" ~/.local/bin/ &&
  docs --version
```

`shasum` may warn about one improperly formatted line; the `OK` line is what counts. `~/.local/bin` must be on
`PATH`. If `docs --version` shows another version, `which -a docs` lists every copy on `PATH`. On Windows, download the `.zip`, compare `Get-FileHash` with the `.sha256`
file, extract it and put `docs.exe` in a folder on `PATH`. The binaries are not signed, so a file downloaded
with a browser can be blocked by macOS or Windows.

### From source

You need:

- [rustup](https://rustup.rs). The Rust version is set in `rust-toolchain.toml` and installed automatically.
- A recent Git, because this repository uses the SHA-256 object format.

```sh
git clone https://github.com/Orbytedev/docs.git docbinder
cd docbinder
cargo install --locked --path crates/cli
```

This installs `docs` into `~/.cargo/bin`.

External tools are needed only for the matching source type, and must be on `PATH`:

| Source | Needs | Used in CI |
| --- | --- | --- |
| `markdown` | Nothing else | |
| `doxygen` | [Doxygen](https://www.doxygen.nl/download.html) 1.9.8 or newer. 1.18.0 currently gives wrong results ([#53](https://github.com/Orbytedev/docs/issues/53)). | 1.17.0 |
| `dita` | [DITA-OT](https://www.dita-ot.org/download) 4.4 or newer and Java 17 or newer. Not tried on Windows. | 4.4 |

## Quick start

Preview a sample Markdown docleaf, which needs neither Doxygen nor DITA-OT:

```sh
docs serve examples/docleafs/bootloader-guide
```

Open `http://127.0.0.1:4000/` and stop with Ctrl+C. Links to other docleafs are marked as broken, because
the command only reads the directory you give it.

With Doxygen and DITA-OT installed, preview both sample docspaces, `sensor` and `gateway`:

```sh
docs serve examples
```

This also builds `examples/broken`, so it prints the errors planted there. See
[examples/README.md](examples/README.md).

## Usage

### Write a docleaf

Create a directory with `docleaf.yaml` and the sources:

```text
my-guide/
├── docleaf.yaml
└── docs/
    └── 01-overview.md
```

```yaml
schema: 1
id: my-guide
version: "1.0"
title: My guide
owner: my-team
sources:
  - type: markdown
    path: docs/
```

For a `doxygen` source, `path` is the `Doxyfile`; for `dita`, it is the `.ditamap` file. All fields are in
[schemas/docleaf.schema.json](schemas/docleaf.schema.json).

### Assemble a docspace

```yaml
schema: 1
id: sensor
version: 9.1.0
owner: team-sensor
uses:
  gateway: 12.0.0
nav:
  - title: Bootloading
    items:
      - leaf: bootloader-guide
        version: "0.2"
```

`nav` is the menu. `uses` lists the other docspaces that links may open. See
[schemas/docspace.schema.json](schemas/docspace.schema.json).

### Internal links

| Form | Opens |
| --- | --- |
| `leaf://<docleaf>/<page>#<anchor>` | A page of a docleaf |
| `space://<docspace>@<version>/<docleaf>/<page>` | A page in a specific docspace |
| `sym://<docleaf>/<name>?chip=<chip>` | A symbol in API docs |

`leaf://` and `sym://` take the first place that has the target docleaf: the docleaf being read, the
docspace being read, the docspaces in `uses`, then `latest` of the primary docspace. Otherwise it is an error.

In Markdown, write them as normal links: `[File format](leaf://bootloader-guide/02-format)`. Doxygen and
DITA have their own syntax, see [docs/doxygen.md](docs/doxygen.md) and [docs/dita.md](docs/dita.md)
(Vietnamese).

### Commands

| Command | What it does |
| --- | --- |
| `docs check [PATH] [--root DIR]` | Checks content and links. Exit code 0 without errors, 1 with errors, 2 for bad arguments. |
| `docs build <DOCLEAF> [--out DIR]` | Writes a package to `DIR/<id>/<version>/`, `dist/` by default. The docleaf must be in git with an `origin` remote. |
| `docs serve [ROOT] [--port PORT]` | Previews docs locally, port 4000 by default. See [docs/serve.md](docs/serve.md). |

`--root` is where `check` looks for the docleafs and docspaces that links can open, the current directory by
default.

## Roadmap

| Stage | Content | Status |
| --- | --- | --- |
| [Prototype](https://github.com/Orbytedev/docs/issues/3) | `docs build`, `check`, `serve`; three source types; two sample docspaces sharing a docleaf | Done |
| [MVP](https://github.com/Orbytedev/docs/issues/4): releases | Versions, changelog, binaries built from a tag | Prereleases out, `v0.1.0` pending ([#22](https://github.com/Orbytedev/docs/issues/22)) |
| MVP: PR checks | A GitHub Action running `docs check`, also for fork PRs; links to published docs | Not started |
| MVP: publishing | Go API, publishing, upgrade approval by PR, rollback, a website reading published docs | Not started |
| After MVP | Search, PDF, migrating real docs, deploying to AWS and a CDN, admin pages, PR previews, `docs diff`, private docs, binary signing | Not scheduled |

The full design is in [docs/design.md](docs/design.md) (Vietnamese). Work items are in
[issues](https://github.com/Orbytedev/docs/issues), and changes between versions in [CHANGELOG.md](CHANGELOG.md).

## Development

| Directory | Content |
| --- | --- |
| `crates/model` | Shared data types, the source of `schemas/` |
| `crates/link` | Reads `leaf://`, `space://`, `sym://` and picks targets |
| `crates/adapters` | Markdown, Doxygen, DITA |
| `crates/render` | JSON to HTML and Markdown |
| `crates/web` | Web server used by `docs serve`, later by the website |
| `crates/cli` | The `docs` command |
| `schemas/` | Generated JSON Schemas |
| `ui` | TypeScript for tabs and menu, see [ui/README.md](ui/README.md) |
| `services/api` | Go API and worker, not started |
| `examples` | Sample docspaces and planted broken links |
| `tools` | `no-comments`, release tooling and `offline.sh` |

Tests need Doxygen and DITA-OT on `PATH`:

```sh
cargo test --workspace --locked
```

[CONTRIBUTING.md](CONTRIBUTING.md) lists the other checks.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems as described in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). Licenses of third-party libraries are in
[THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md).
