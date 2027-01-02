# Contributing to Docbinder

Report bugs or propose changes with a [GitHub issue](https://github.com/Orbytedev/docs/issues), using one of
the templates. Report security problems as described in [SECURITY.md](SECURITY.md), not in an issue.

Issues and pull requests can be written in English or Vietnamese.

## Setup

You need [rustup](https://rustup.rs), Doxygen and DITA-OT, see [Installation](README.md#installation). Changes
to `ui/` also need Node 26, see [ui/README.md](ui/README.md). While developing, use
`cargo run -p docbinder-cli --` in place of `docs`.

## Before you push

```sh
cargo fmt --all
cargo run --locked -p no-comments
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo test --workspace --locked
```

CI also fails when line coverage is below these minimums: 95% of the workspace, 93% of each core part and 80%
of the Rust lines a pull request adds. To measure it, install [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov):

```sh
cargo llvm-cov --workspace --locked --lcov --output-path target/lcov.info
cargo run --locked -p docbinder-coverage -- --lcov target/lcov.info
```

Set `ANT_OPTS=-XX:TieredStopAtLevel=1` to speed up the DITA tests. CI runs the tests with the network cut off.
To do the same on Linux, build the tests first:

```sh
cargo test --workspace --locked --no-run
sudo --preserve-env tools/offline.sh env "PATH=$PATH" cargo test --workspace --locked --offline
```

Do not edit files in `schemas/` by hand. Change the types in `crates/model`, then run:

```sh
UPDATE_SCHEMAS=1 cargo test -p docbinder-model --test schemas schemas_match
```

The adapters compare their output for `examples/docleafs` with `crates/adapters/tests/expected`. After an
intended change, or a change to the examples, regenerate it with the Doxygen and DITA-OT versions of CI, and
read the diff:

```sh
UPDATE_EXPECTED=1 cargo test -p docbinder-adapters --test examples
```

`crates/web/tests/packages` holds packages built by released versions. Do not edit them.

After changing dependencies, also run `cargo deny` and `cargo about`, see [docs/release.md](docs/release.md).

## Conventions

- Write tests first.
- A bug fix comes with a test that fails without the fix and passes with it. Name the test in the pull request.
- Fix a failing test; do not delete, skip or weaken it. Open an issue for a flaky test.
- Keep a pull request to one change. Put unrelated refactoring or cleanup in its own pull request.
- Do not add comments to code, except the ones listed in [CLAUDE.md](CLAUDE.md#no-comments).
- Pull request descriptions follow the [template](.github/pull_request_template.md): keep its headings and fill
  in every section. Messages, errors and help of the CLI, names in code and doc comments are in English.
- A PR that changes behavior adds a line to the `Unreleased` section of [CHANGELOG.md](CHANGELOG.md).
- When you change `README.md`, change `README.vi.md` too.
