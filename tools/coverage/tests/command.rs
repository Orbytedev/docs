use std::fs;
use std::process::Command;

#[test]
fn coverage_below_a_limit_fails_the_command() {
    let directory = tempfile::tempdir().unwrap();
    let root = &fs::canonicalize(directory.path()).unwrap();
    let parts = [
        "crates/link/src/a.rs",
        "crates/adapters/src/markdown/a.rs",
        "crates/adapters/src/doxygen/a.rs",
        "crates/adapters/src/dita/a.rs",
        "crates/adapters/src/a.rs",
        "crates/cli/src/build/a.rs",
    ];
    let report = |hit: u32| {
        parts
            .iter()
            .map(|path| format!("SF:{}\nDA:1,{hit}\nend_of_record\n", root.join(path).display()))
            .collect::<String>()
    };
    let run = |text: String| {
        fs::write(root.join("lcov.info"), text).unwrap();
        Command::new(env!("CARGO_BIN_EXE_docbinder-coverage"))
            .arg("--root")
            .arg(root)
            .arg("--lcov")
            .arg(root.join("lcov.info"))
            .output()
            .unwrap()
    };
    assert!(run(report(1)).status.success());
    let below = run(report(0));
    assert!(!below.status.success());
    assert!(String::from_utf8_lossy(&below.stdout).contains("FAIL total"));
}
