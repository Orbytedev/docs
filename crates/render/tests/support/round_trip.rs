use std::fs;
use std::path::Path;

use serde_json::Value;
use suds_adapters::{Severity, adapt};
use suds_model::{Id, Page, Source, SourceKind};
use suds_render::markdown;

pub struct Read {
    pub markdown: String,
    pub page: Page,
    pub errors: Vec<String>,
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
    let source = Source { kind: SourceKind::Markdown, path: "md".into(), chip: None };
    let mut adapted = adapt(package.path(), &Id::new("guide").unwrap(), &source, None);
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
