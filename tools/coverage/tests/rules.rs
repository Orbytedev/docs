use std::path::Path;

use docbinder_coverage::{Row, measure};

const PARTS: [&str; 6] = [
    "crates/link/src/lib.rs",
    "crates/adapters/src/markdown/mod.rs",
    "crates/adapters/src/doxygen/mod.rs",
    "crates/adapters/src/dita/mod.rs",
    "crates/adapters/src/flow.rs",
    "crates/cli/src/build/mod.rs",
];

fn record(path: &str, covered: u32, missed: u32) -> String {
    let lines: String = (1..=covered + missed)
        .map(|line| format!("DA:{line},{}\n", u32::from(line <= covered)))
        .collect();
    format!("SF:/work/{path}\n{lines}end_of_record\n")
}

fn report(extra: &str) -> String {
    PARTS.iter().map(|path| record(path, 100, 0)).collect::<String>() + extra
}

fn rows(lcov: &str, diff: Option<&str>) -> Vec<Row> {
    measure(lcov, diff, Path::new("/work")).unwrap()
}

fn row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    rows.iter().find(|row| row.name == name).unwrap()
}

fn diff(path: &str, hunk: &str) -> String {
    format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n{hunk}\n+x\n")
}

#[test]
fn a_fully_covered_report_passes() {
    let rows = rows(&report(""), None);
    assert!(rows.iter().all(Row::passes), "{rows:?}");
    assert!(rows.iter().all(|row| row.name != "changed lines"));
}

#[test]
fn the_whole_workspace_needs_95_percent() {
    let passing = rows(&report(&record("crates/web/src/lib.rs", 369, 31)), None);
    assert!(row(&passing, "total").passes(), "{passing:?}");
    let failing = rows(&report(&record("crates/web/src/lib.rs", 60, 40)), None);
    assert!(!row(&failing, "total").passes());
    assert!(row(&failing, "link").passes());
}

#[test]
fn every_core_part_needs_93_percent_on_its_own() {
    let lcov = record("crates/link/src/lib.rs", 93, 7)
        + &record("crates/cli/src/build/mod.rs", 929, 71)
        + &PARTS[1..5].iter().map(|path| record(path, 100, 0)).collect::<String>();
    let rows = rows(&lcov, None);
    assert!(row(&rows, "link").passes());
    assert!(!row(&rows, "package build").passes());
}

#[test]
fn a_core_part_without_lines_is_an_error() {
    let lcov = record("crates/link/src/lib.rs", 1, 0);
    let error = measure(&lcov, None, Path::new("/work")).unwrap_err();
    assert!(error.contains("Markdown adapter"), "{error}");
}

#[test]
fn changed_lines_need_80_percent() {
    let lcov = report(&record("crates/web/src/lib.rs", 8, 2));
    let passing = rows(&lcov, Some(&diff("crates/web/src/lib.rs", "@@ -0,0 +1,10 @@")));
    assert_eq!(
        (row(&passing, "changed lines").covered, row(&passing, "changed lines").lines),
        (8, 10)
    );
    assert!(row(&passing, "changed lines").passes());
    let failing = rows(&lcov, Some(&diff("crates/web/src/lib.rs", "@@ -1 +9,2 @@")));
    assert!(!row(&failing, "changed lines").passes());
}

#[test]
fn a_hunk_without_a_count_is_one_line_and_a_deletion_is_none() {
    let lcov = report(&record("crates/web/src/lib.rs", 1, 9));
    let one = rows(&lcov, Some(&diff("crates/web/src/lib.rs", "@@ -1 +1 @@")));
    assert_eq!(row(&one, "changed lines").lines, 1);
    let none = rows(&lcov, Some(&diff("crates/web/src/lib.rs", "@@ -1,3 +0,0 @@")));
    assert_eq!(row(&none, "changed lines").lines, 0);
    assert!(row(&none, "changed lines").passes());
}

#[test]
fn changed_lines_that_are_not_measured_do_not_count() {
    let rows = rows(&report(""), Some(&diff("README.md", "@@ -0,0 +1,50 @@")));
    assert_eq!(row(&rows, "changed lines").lines, 0);
}

#[test]
fn an_added_line_that_looks_like_a_file_header_does_not_change_the_file() {
    let lcov = report(&record("crates/web/src/lib.rs", 10, 0));
    let patch = diff("crates/web/src/lib.rs", "@@ -0,0 +1 @@") + "+++ b/other.rs\n@@ -0,0 +5 @@\n";
    assert_eq!(row(&rows(&lcov, Some(&patch)), "changed lines").lines, 2);
}

#[test]
fn a_report_without_lines_is_an_error() {
    assert!(measure("", None, Path::new("/work")).is_err());
}
