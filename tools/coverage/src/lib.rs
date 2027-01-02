//! Line coverage limits of the Docbinder repository.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

const TOTAL_MINIMUM: usize = 95;
const PART_MINIMUM: usize = 93;
const CHANGED_MINIMUM: usize = 80;

const ADAPTERS: &str = "crates/adapters/src/";

const PARTS: [(&str, &str); 6] = [
    ("link", "crates/link/src/"),
    ("Markdown adapter", "crates/adapters/src/markdown/"),
    ("Doxygen adapter", "crates/adapters/src/doxygen/"),
    ("DITA adapter", "crates/adapters/src/dita/"),
    ("shared adapter code", ADAPTERS),
    ("package build", "crates/cli/src/build/"),
];

type Lines = BTreeMap<String, BTreeMap<u32, bool>>;

/// Coverage of one group of lines and the limit it has to reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What the lines belong to.
    pub name: &'static str,
    /// Number of lines that the tests ran.
    pub covered: usize,
    /// Number of lines that can run.
    pub lines: usize,
    /// Lowest percentage that passes.
    pub minimum: usize,
}

impl Row {
    fn new(name: &'static str, minimum: usize, hits: impl Iterator<Item = bool>) -> Self {
        let (covered, lines) =
            hits.fold((0, 0), |(covered, lines), hit| (covered + usize::from(hit), lines + 1));
        Self { name, covered, lines, minimum }
    }

    /// Whether the limit is reached. A group without lines passes.
    pub fn passes(&self) -> bool {
        self.covered * 100 >= self.minimum * self.lines
    }
}

impl fmt::Display for Row {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { name, covered, lines, minimum } = self;
        let result = if self.passes() { "ok  " } else { "FAIL" };
        write!(out, "{result} {name}: ")?;
        match lines {
            0 => write!(out, "no lines to measure"),
            _ => {
                let tenths = covered * 1000 / lines;
                write!(out, "{}.{}% ({covered}/{lines})", tenths / 10, tenths % 10)
            }
        }?;
        write!(out, ", needs {minimum}%")
    }
}

/// Measures an LCOV report of the workspace in `root`.
///
/// With `diff`, the output of `git diff --unified=0`, the lines that it adds are
/// measured too.
pub fn measure(lcov: &str, diff: Option<&str>, root: &Path) -> Result<Vec<Row>, String> {
    let report = read_report(lcov, root)?;
    if report.is_empty() {
        return Err("the coverage report has no lines".to_owned());
    }
    let every_line = report.values().flat_map(|lines| lines.values().copied());
    let mut rows = vec![Row::new("total", TOTAL_MINIMUM, every_line)];
    for (name, directory) in PARTS {
        let hits = report
            .iter()
            .filter(|(path, _)| part_of(path) == Some(directory))
            .flat_map(|(_, lines)| lines.values().copied());
        let row = Row::new(name, PART_MINIMUM, hits);
        if row.lines == 0 {
            return Err(format!("the coverage report has no lines for the {name} in {directory}"));
        }
        rows.push(row);
    }
    if let Some(diff) = diff {
        let changed = added_lines(diff)?;
        let hits = changed.iter().flat_map(|(path, numbers)| {
            let measured = report.get(path);
            numbers.iter().filter_map(move |number| measured?.get(number).copied())
        });
        rows.push(Row::new("changed lines", CHANGED_MINIMUM, hits));
    }
    Ok(rows)
}

fn part_of(path: &str) -> Option<&'static str> {
    PARTS
        .iter()
        .map(|(_, directory)| *directory)
        .filter(|directory| path.starts_with(directory))
        .max_by_key(|directory| directory.len())
}

fn read_report(lcov: &str, root: &Path) -> Result<Lines, String> {
    let mut report = Lines::new();
    let mut file = None;
    for line in lcov.lines() {
        if let Some(path) = line.strip_prefix("SF:") {
            let path = Path::new(path);
            let path = path.strip_prefix(root).unwrap_or(path);
            file = Some(path.to_string_lossy().replace('\\', "/"));
        } else if let Some(data) = line.strip_prefix("DA:") {
            let mut fields = data.split(',');
            let number = fields.next().and_then(|field| field.parse().ok());
            let count = fields.next().and_then(|field| field.parse::<u64>().ok());
            let (Some(path), Some(number), Some(count)) = (&file, number, count) else {
                return Err(format!("unreadable line in the coverage report: {line}"));
            };
            *report.entry(path.clone()).or_default().entry(number).or_insert(false) |= count > 0;
        }
    }
    Ok(report)
}

fn added_lines(diff: &str) -> Result<BTreeMap<String, BTreeSet<u32>>, String> {
    let mut added = BTreeMap::<String, BTreeSet<u32>>::new();
    let mut file = None;
    let mut in_header = false;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            in_header = true;
            file = None;
        } else if in_header && let Some(path) = line.strip_prefix("+++ ") {
            file = path.strip_prefix("b/");
        } else if line.starts_with("@@ ") {
            in_header = false;
            let (start, count) =
                new_range(line).ok_or_else(|| format!("unreadable line in the diff: {line}"))?;
            if let Some(path) = file {
                added.entry(path.to_owned()).or_default().extend(start..start + count);
            }
        }
    }
    Ok(added)
}

fn new_range(hunk: &str) -> Option<(u32, u32)> {
    let range = hunk.split(' ').find_map(|field| field.strip_prefix('+'))?;
    let (start, count) = range.split_once(',').unwrap_or((range, "1"));
    Some((start.parse().ok()?, count.parse().ok()?))
}
