use std::path::Path;
use std::sync::LazyLock;

use docbinder_model::SourcePos;
use regex_lite::Regex;

use crate::Diagnostic;
use crate::files;

const STANDARD_PUBLIC_ID: &str = "-//OASIS//DTD ";

const STANDARD_ADDRESSES: &[&str] =
    &["http://docs.oasis-open.org/", "https://docs.oasis-open.org/", "urn:oasis:"];

pub(super) fn check(root: &Path, file: &str, bytes: &[u8]) -> Option<Diagnostic> {
    let error = |line: usize, message: String| {
        let line = u32::try_from(line).unwrap_or(u32::MAX);
        Some(Diagnostic::error(SourcePos { file: file.to_owned(), line }, message))
    };
    let text = match std::str::from_utf8(bytes) {
        Ok(text) if says_utf_8(text) => text,
        _ => {
            return error(1, "the file is not UTF-8".to_owned())
                .map(|error| error.suggest("save it as UTF-8, also in the first line of the XML"));
        }
    };
    let (start, doctype) = find(text)?;
    let line = 1 + text[..start].matches('\n').count();
    if reads_other_files(&doctype) {
        return error(line, "entities that read other files are not supported".to_owned())
            .map(|error| error.suggest("use conref to reuse content"));
    }
    let system_id = own_document_type(root, file, &doctype)?;
    error(line, format!("the document type {system_id:?} is not supported"))
        .map(|error| error.suggest("use a DTD of the DITA standard"))
}

pub(super) fn is_declared(file: &Path) -> bool {
    std::fs::read_to_string(file).is_ok_and(|text| find(&text).is_some())
}

fn says_utf_8(text: &str) -> bool {
    static ENCODING: LazyLock<Regex> =
        LazyLock::new(|| pattern(r#"^\s*<\?xml[^>]*?\sencoding\s*=\s*["']([^"']*)["']"#));
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    ENCODING.captures(text).is_none_or(|found| {
        ["utf-8", "utf8", "us-ascii"].iter().any(|known| found[1].eq_ignore_ascii_case(known))
    })
}

fn reads_other_files(doctype: &str) -> bool {
    static READS: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"<!ENTITY\s+(%|\S+\s+(SYSTEM|PUBLIC))"));
    READS.is_match(doctype)
}

fn own_document_type(root: &Path, file: &str, doctype: &str) -> Option<String> {
    static IDS: LazyLock<Regex> = LazyLock::new(|| {
        let literal = r#"("[^"]*"|'[^']*')"#;
        pattern(&format!(
            r"^<!DOCTYPE\s+[^\s\[>]+\s+(?:PUBLIC\s+{literal}(?:\s*{literal})?|SYSTEM\s+{literal})"
        ))
    });
    let ids = IDS.captures(doctype)?;
    let id = |index: usize| ids.get(index).map(|id| id.as_str().trim_matches(['"', '\'']));
    let public = id(1).unwrap_or_default().split_ascii_whitespace().collect::<Vec<_>>().join(" ");
    let system = id(2).or(id(3)).unwrap_or_default();
    let is_standard_address = STANDARD_ADDRESSES.iter().any(|start| system.starts_with(start));
    let is_file = files::join(files::parent(file), system)
        .is_none_or(|path| !system.is_empty() && root.join(path).exists());
    let is_own = !public.starts_with(STANDARD_PUBLIC_ID)
        || is_file
        || (system.contains([':', '%']) && !is_standard_address)
        || system.starts_with('/');
    is_own.then(|| system.to_owned())
}

fn find(text: &str) -> Option<(usize, String)> {
    let mut rest = text;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        rest = if rest.starts_with("<!--") {
            rest.split_once("-->")?.1
        } else if rest.starts_with("<?") {
            rest.split_once("?>")?.1
        } else {
            break;
        };
    }
    rest.starts_with("<!DOCTYPE").then(|| (text.len() - rest.len(), without_comments(rest)))
}

fn without_comments(text: &str) -> String {
    let mut found = String::new();
    let mut rest = text;
    let mut in_subset = false;
    while let Some(c) = rest.chars().next() {
        let skipped = [("<!--", "-->"), ("<?", "?>")]
            .iter()
            .find(|(start, _)| rest.starts_with(start))
            .map(|(_, end)| rest.split_once(end).map_or("", |(_, after)| after));
        if let Some(after) = skipped {
            rest = after;
            continue;
        }
        let length = match c {
            '"' | '\'' => rest[1..].find(c).map_or(rest.len(), |end| end + 2),
            _ => c.len_utf8(),
        };
        found.push_str(&rest[..length]);
        rest = &rest[length..];
        match c {
            '[' => in_subset = true,
            ']' => in_subset = false,
            '>' if !in_subset => break,
            _ => {}
        }
    }
    found
}

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("pattern is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(text: &str) -> Option<String> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("own.dtd"), "").unwrap();
        check(dir.path(), "a.dita", text.as_bytes()).map(|error| error.message)
    }

    #[test]
    fn standard_document_types_are_allowed() {
        for text in [
            "<topic/>",
            "\u{feff}<?xml version='1.0' encoding=\"UTF-8\"?>\n<!-- <!DOCTYPE x SYSTEM 'own.dtd'> --><topic/>",
            "<!DOCTYPE topic PUBLIC \"-//OASIS//DTD DITA Topic//EN\" \"topic.dtd\"><topic/>",
            "<!DOCTYPE topic PUBLIC '-//OASIS//DTD\n DITA 1.3 Topic//EN' 'http://docs.oasis-open.org/dita/topic.dtd'><topic/>",
            "<!DOCTYPE topic PUBLIC \"-//OASIS//DTD DITA Topic//EN\" \"topic.dtd\" [<!ENTITY a \"x > ]\">]><p>\"</p>",
            "<!DOCTYPE topic PUBLIC \"-//OASIS//DTD DITA Topic//EN\" \"topic.dtd\"><p><![CDATA[<!ENTITY e SYSTEM 'f'>]]></p>",
        ] {
            assert_eq!(message(text), None, "{text}");
        }
    }

    #[test]
    fn document_types_that_can_read_files_are_refused() {
        let standard = "PUBLIC \"-//OASIS//DTD DITA Topic//EN\"";
        for text in [
            "<!DOCTYPE topic SYSTEM \"topic.dtd\">".to_owned(),
            "<!DOCTYPE topic PUBLIC \"-//Other//EN\" \"topic.dtd\">".to_owned(),
            format!("<!DOCTYPE topic {standard} \"own.dtd\">"),
            format!("<!DOCTYPE topic {standard} \"../own.dtd\">"),
            format!("<!DOCTYPE topic {standard} \"/own.dtd\">"),
            format!("<!DOCTYPE topic {standard} \"file:///own.dtd\">"),
            format!("<!DOCTYPE topic {standard} \"https://example.com/own.dtd\">"),
            format!("<!DOCTYPE topic {standard} \"%6fwn.dtd\">"),
        ] {
            let found = message(&text).unwrap_or_default();
            assert!(found.starts_with("the document type"), "{text}: {found}");
        }
        for subset in [
            "<!ENTITY e SYSTEM 'f'>",
            "<!ENTITY\n e\n PUBLIC 'p' 'f'>",
            "<!ENTITY % e 'x'>",
            "<!-- ]> --><!ENTITY a ']>'><?x ' ?><!ENTITY e SYSTEM 'f'>",
        ] {
            let text = format!("<!DOCTYPE topic {standard} \"topic.dtd\" [{subset}]><topic/>");
            assert_eq!(
                message(&text).as_deref(),
                Some("entities that read other files are not supported"),
                "{text}"
            );
        }
    }
}
