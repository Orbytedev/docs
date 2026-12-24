use std::process::Command;

fn docs(args: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_docs")).args(args).output().unwrap();
    let text = [output.stdout, output.stderr].concat();
    (output.status.code(), String::from_utf8(text).unwrap())
}

#[test]
fn prints_its_version() {
    let expected = format!("docs {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(docs(&["--version"]), (Some(0), expected));
}

/// A stub that succeeded would make a CI job look green without checking anything.
#[test]
fn commands_fail_until_they_are_implemented() {
    for command in ["build", "check", "serve"] {
        let expected = format!("docs {command} is not implemented yet\n");
        assert_eq!(docs(&[command]), (Some(1), expected));
    }
}
