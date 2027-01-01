#![allow(dead_code)]

use std::fs;
use std::path::Path;

use docbinder_adapters::{Adapted, Severity, adapt};
use docbinder_model::{Docleaf, Source, SourceKind};
use serde_json::{Value, json};
use tempfile::TempDir;

pub fn docleaf(files: &[(&str, &[u8])]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, contents) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    dir
}

pub fn with_sources(id: &str, sources: &[Source]) -> Docleaf {
    let text = format!("schema: 1\nid: {id}\nversion: '1.0'\ntitle: T\nowner: t\nsources: []\n");
    Docleaf { sources: sources.to_vec(), ..Docleaf::from_yaml(&text).unwrap() }
}

pub fn read_source(root: &Path, path: &str) -> Adapted {
    let source = Source { kind: SourceKind::Markdown, path: path.into(), chip: None };
    adapt(root, &with_sources("guide", std::slice::from_ref(&source)), &source)
}

pub fn read(files: &[(&str, &[u8])]) -> Adapted {
    read_source(docleaf(files).path(), "docs/")
}

pub fn problems(adapted: &Adapted) -> Vec<String> {
    adapted
        .diagnostics
        .iter()
        .map(|d| {
            let severity = match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            format!("{severity} {}:{} {}", d.source.file, d.source.line, d.message)
        })
        .collect()
}

pub struct Body {
    pub content: Value,
    pub problems: Vec<String>,
    pub suggestions: Vec<Option<String>>,
}

pub fn body(markdown: &str) -> Body {
    let adapted = read(&[("docs/p.md", format!("# T\n{markdown}").as_bytes())]);
    let mut content = serde_json::to_value(&adapted.pages[0].content).unwrap();
    content.as_array_mut().unwrap().remove(0);
    Body {
        content,
        problems: problems(&adapted),
        suggestions: adapted.diagnostics.into_iter().map(|d| d.suggestion).collect(),
    }
}

pub fn content(markdown: &str) -> Value {
    let body = body(markdown);
    assert_eq!(body.problems, Vec::<String>::new(), "{markdown}");
    body.content
}

pub fn text(value: &str) -> Value {
    json!({ "type": "text", "value": value })
}

pub fn paragraph(children: Value) -> Value {
    json!({ "type": "paragraph", "children": children })
}

pub fn html(value: &str) -> Value {
    json!({ "type": "html", "value": value })
}
