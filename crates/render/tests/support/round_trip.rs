use std::fs;
use std::path::Path;

use docbinder_adapters::{Severity, adapt};
use docbinder_model::{Docleaf, Page};
use docbinder_render::markdown;
use serde_json::{Value, json};

pub struct Read {
    pub markdown: String,
    pub page: Page,
    pub errors: Vec<String>,
}

pub fn docleaf(id: &str, kind: &str, path: &str) -> Docleaf {
    let docleaf = json!({
        "schema": 1, "id": id, "version": "1.0", "title": "Guide", "owner": "team-docs",
        "sources": [{ "type": kind, "path": path }]
    });
    serde_json::from_value(docleaf).unwrap()
}

pub fn read_again(page: &Page, assets: &[&str]) -> Read {
    let package = tempfile::tempdir().unwrap();
    let write = |path: &Path, contents: &str| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    };
    let markdown = markdown(page);
    write(&package.path().join(format!("md/{}.md", page.id)), &markdown);
    for asset in assets {
        write(&package.path().join("assets").join(asset), "image");
    }
    let docleaf = docleaf("guide", "markdown", "md");
    let mut adapted = adapt(package.path(), &docleaf, &docleaf.sources[0]);
    let errors = adapted
        .diagnostics
        .iter()
        .filter(|problem| problem.severity == Severity::Error)
        .map(|problem| format!("{} {}", problem.source.line, problem.message))
        .collect();
    let mut page = serde_json::to_value(adapted.pages.remove(0)).unwrap();
    use_paths_of_the_docleaf(&mut page);
    Read { markdown, page: serde_json::from_value(page).unwrap(), errors }
}

fn use_paths_of_the_docleaf(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            if let Some(Value::String(src)) = fields.get_mut("src") {
                *src = src.strip_prefix("assets/").unwrap().to_owned();
            }
            fields.values_mut().for_each(use_paths_of_the_docleaf);
        }
        Value::Array(items) => items.iter_mut().for_each(use_paths_of_the_docleaf),
        _ => {}
    }
}
