use std::path::Path;

use no_comments::{Language, check};

fn lines(source: &str) -> Vec<usize> {
    lines_in("crates/a/src/lib.rs", source)
}

fn lines_in(path: &str, source: &str) -> Vec<usize> {
    let path = Path::new(path);
    let language = Language::of(path).unwrap();
    check(language, path, source).into_iter().map(|violation| violation.line).collect()
}

#[test]
fn rejects_ordinary_comments() {
    for (source, expected) in [
        ("fn f() {\n    // Add one.\n    g();\n}\n", vec![2]),
        ("fn f() {\n    g(); // Add one.\n}\n", vec![2]),
        ("fn f() {\n    /* Add one. */\n    g();\n}\n", vec![2]),
        ("// One.\n// Two.\nfn f() {}\n", vec![1]),
        ("// TODO: fix\nfn f() {}\n", vec![1]),
        ("fn f() {\n    // One.\n    g();\n    // Two.\n    g();\n}\n", vec![2, 4]),
        ("macro_rules! m {\n    () => {\n        // One.\n    };\n}\n", vec![3]),
    ] {
        assert_eq!(lines(source), expected, "{source}");
    }
}

#[test]
fn ignores_slashes_inside_strings() {
    assert_eq!(lines("const A: &str = \"leaf://a // b\";\n"), []);
    assert_eq!(lines("const A: &str = r#\"/* \" // */\"#;\n"), []);
}

#[test]
fn allows_the_listed_exceptions() {
    for source in [
        "// Copyright 2026 Example\n// SPDX-License-Identifier: MIT\n\nfn f() {}\n",
        "fn f() {\n    // EXTERNAL(doxygen): drops the link without an error.\n    g();\n}\n",
        "fn f() {\n    // Order is fixed by\n    // https://www.rfc-editor.org/rfc/rfc3986\n    g();\n}\n",
    ] {
        assert_eq!(lines(source), [], "{source}");
    }
}

#[test]
fn exceptions_do_not_cover_neighbours() {
    for (source, expected) in [
        ("fn f() {}\n// Copyright 2026 Example\n", vec![2]),
        ("// See https://example.com/issues/1\nfn f() {}\n\n// Other.\nfn g() {}\n", vec![4]),
        ("// EXTERNAL: no tool named\nfn f() {}\n", vec![1]),
    ] {
        assert_eq!(lines(source), expected, "{source}");
    }
}

#[test]
fn allows_docs_on_the_public_api() {
    for source in [
        "//! Crate docs.\n\npub fn f() {}\n",
        "/// Docs.\n/// More docs.\npub fn f() {}\n",
        "/// Docs.\n#[derive(Debug)]\npub struct A;\n",
        "#[derive(Debug)]\n/// Docs.\npub struct A;\n",
        "pub struct A {\n    /// Docs.\n    pub a: u8,\n}\n",
        "pub enum A {\n    /// Docs.\n    B {\n        /// Docs.\n        c: u8,\n    },\n}\n",
        "pub trait A {\n    /// Docs.\n    fn f();\n}\n",
        "impl A {\n    /// Docs.\n    pub fn f() {}\n}\n",
        "string_type!(\n    /// Docs.\n    Id\n);\n",
    ] {
        assert_eq!(lines(source), [], "{source}");
    }
}

#[test]
fn rejects_docs_on_private_items() {
    for (source, expected) in [
        ("/// Docs.\nfn f() {}\n", vec![1]),
        ("/// Docs.\npub(crate) fn f() {}\n", vec![1]),
        ("pub struct A {\n    /// Docs.\n    a: u8,\n}\n", vec![2]),
        ("enum A {\n    /// Docs.\n    B,\n}\n", vec![2]),
        ("impl A {\n    /// Docs.\n    fn f() {}\n}\n", vec![2]),
        ("/// Docs.\nmacro_rules! m {\n    () => {};\n}\n", vec![1]),
        ("mod a {\n    //! Docs.\n}\n", vec![2]),
    ] {
        assert_eq!(lines(source), expected, "{source}");
    }
}

#[test]
fn allows_docs_that_clap_prints_as_help() {
    let source = "/// Help.\n#[derive(Parser)]\nstruct Cli {\n    /// Help.\n    a: u8,\n}\n\n\
                  #[derive(Debug, clap::Subcommand)]\nenum Command {\n    /// Help.\n    Build,\n}\n";
    assert_eq!(lines(source), []);
    assert_eq!(lines("/// Docs.\n#[derive(Debug)]\nstruct Parser;\n"), [1]);
}

#[test]
fn test_files_have_no_public_api() {
    assert_eq!(lines_in("crates/a/tests/b.rs", "//! Docs.\n\nfn f() {}\n"), [1]);
    assert_eq!(lines_in("crates/a/tests/b.rs", "/// Docs.\npub fn f() {}\n"), [1]);
}
