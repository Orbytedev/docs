use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(name: &str, files: &[(&str, &str)]) -> (Option<i32>, String) {
    let root: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if root.exists() {
        fs::remove_dir_all(&root).unwrap();
    }
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_no-comments")).arg(&root).output().unwrap();
    (output.status.code(), String::from_utf8(output.stderr).unwrap())
}

#[test]
fn passes_clean_code_and_skips_examples_and_build_output() {
    let bad = "// Bad.\n";
    let files = [
        ("src/a.rs", "fn f() {}\n"),
        ("examples/a.rs", bad),
        ("target/a.rs", bad),
        ("ui/node_modules/a.js", bad),
        (".git/a.rs", bad),
    ];
    assert_eq!(run("clean", &files), (Some(0), String::new()));
}

#[test]
fn reports_the_file_and_line() {
    let (code, text) = run("dirty", &[("src/a.rs", "fn f() {}\n// Bad.\n")]);
    assert_eq!(code, Some(1));
    assert!(text.contains("src/a.rs:2: // Bad."), "{text}");
}

#[test]
fn checks_every_supported_extension() {
    for path in [
        "a.rs", "a.go", "a.ts", "a.mts", "a.cts", "a.tsx", "a.js", "a.mjs", "a.cjs", "a.jsx",
        "a.css",
    ] {
        let (code, text) = run("extensions", &[(path, "/* Bad. */\n")]);
        assert_eq!(code, Some(1), "{path}");
        assert!(text.contains(&format!("{path}:1: /* Bad. */")), "{text}");
    }
}

#[test]
fn ignores_files_that_are_not_code() {
    let files = [("README.md", "// Text.\n"), ("Makefile", "// Text.\n")];
    assert_eq!(run("other", &files), (Some(0), String::new()));
}

#[test]
fn reads_paths_from_the_given_root() {
    let ignore = "// prettier-ignore\nf( 1 );\n";
    let (code, text) = run("ui/nested", &[("ui/a.ts", ignore), ("site/a.ts", ignore)]);
    assert_eq!(code, Some(1));
    assert!(text.contains("site/a.ts:1"), "{text}");
    assert!(!text.contains("ui/a.ts"), "{text}");
}

#[test]
fn names_the_file_it_cannot_read() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("encoding");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.css"), b"\xff").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_no-comments")).arg(&root).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("a.css"), "{text}");
}
