use std::collections::HashMap;
use std::sync::LazyLock;

use docbinder_model::SourcePos;
use regex_lite::Regex;

use super::problems::missing_key;
use super::sources::Sources;
use crate::{Diagnostic, Severity};

const MISSING_KEY: &str = "DOTJ047I";

const CHECKED_BY_THE_READER: &[&str] = &["DOTJ036W", "DOTJ075W", "DOTX031E"];

pub(super) type TemporaryNames = HashMap<String, String>;

pub(super) struct Entry {
    pub(super) diagnostic: Diagnostic,
    pub(super) missing_key: Option<String>,
}

pub(super) fn read(
    text: &str,
    sources: &Sources,
    names: &TemporaryNames,
    map: &SourcePos,
) -> Vec<Entry> {
    let mut found: Vec<Entry> = Vec::new();
    for line in text.lines() {
        let Some(entry) = entry(line, sources, map, names) else { continue };
        if found.iter().all(|other| other.diagnostic != entry.diagnostic) {
            found.push(entry);
        }
    }
    found
}

fn entry(line: &str, sources: &Sources, map: &SourcePos, names: &TemporaryNames) -> Option<Entry> {
    static CODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\[([A-Z]+[0-9]+[A-Z])\]:? *"));
    static PLACE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(file:\S+?):(\d+):(\d+): *"));
    static KEY: LazyLock<Regex> = LazyLock::new(|| pattern("key reference '([^']*)'"));

    let code = CODE.captures(line).and_then(|found| found.get(1)).map(|code| code.as_str());
    let severity = match line.split_once(": ").map(|(label, _)| label) {
        Some("Error" | "Fatal") => Some(Severity::Error),
        Some("Warning") => Some(Severity::Warning),
        _ => None,
    };
    let place = PLACE.captures_iter(line).last();
    let source = place
        .as_ref()
        .and_then(|place| {
            let number = |index: usize| place[index].parse().ok();
            sources.position(&place[1], number(2)?, number(3)?)
        })
        .unwrap_or_else(|| map.clone());
    if code == Some(MISSING_KEY) {
        let key = KEY.captures(line)?[1].to_owned();
        return Some(Entry { diagnostic: missing_key(source, &key), missing_key: Some(key) });
    }
    if code.is_some_and(|code| CHECKED_BY_THE_READER.contains(&code)) {
        return None;
    }
    let severity = severity?;
    let start = place.and_then(|place| place.get(0)).map_or(0, |place| place.end());
    let message = CODE.replace(&line[start..], "");
    let message = message.trim_start_matches("Error: ").trim_start_matches("Warning: ");
    let message = message.trim_start_matches("XML parsing error: ").trim();
    let message = without_content_model(&sources.without_directories(message));
    let message = names.iter().fold(message, |text, (name, file)| text.replace(name, file));
    let diagnostic = Diagnostic { severity, ..Diagnostic::error(source, message) };
    Some(Entry { diagnostic: without_paths(diagnostic, sources), missing_key: None })
}

fn without_paths(diagnostic: Diagnostic, sources: &Sources) -> Diagnostic {
    Diagnostic { message: sources.without_directories(&diagnostic.message), ..diagnostic }
}

fn without_content_model(message: &str) -> String {
    match message.split_once(" must match \"") {
        Some((start, _)) => format!("{start} is not what the document type allows"),
        None => message.to_owned(),
    }
}

pub(super) fn temporary_names(text: &str) -> TemporaryNames {
    static PROCESSING: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"Processing (file:\S+) to file:\S+/([0-9a-f]{40}\.\w+)"));
    PROCESSING.captures_iter(text).map(|found| (found[2].to_owned(), found[1].to_owned())).collect()
}

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("pattern is valid")
}
