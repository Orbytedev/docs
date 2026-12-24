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
fn fails_on_languages_it_cannot_check() {
    for path in ["services/api/main.go", "ui/a.ts", "ui/a.tsx", "ui/a.js"] {
        let (code, text) = run("language", &[(path, "x\n")]);
        assert_eq!(code, Some(1), "{path}");
        assert!(text.contains(path), "{text}");
    }
}
