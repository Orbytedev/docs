use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Id, PageId, Ref, SchemaVersion};

/// Contents of `pages/<id>.json`. An unknown block type is an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub schema: SchemaVersion,
    pub id: PageId,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub content: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Block {
    Heading {
        #[schemars(range(min = 1, max = 6))]
        level: u8,
        anchor: String,
        children: Vec<Inline>,
    },
    Paragraph {
        children: Vec<Inline>,
    },
    List {
        ordered: bool,
        items: Vec<ListItem>,
    },
    Table {
        rows: Vec<Vec<Cell>>,
    },
    Code {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        language: Option<String>,
        value: String,
    },
    Image {
        /// Path under `assets/`.
        src: String,
        alt: String,
    },
    Note {
        kind: NoteKind,
        children: Vec<Block>,
    },
    Tabs {
        tabs: Vec<Tab>,
    },
    /// A function, struct, enum or macro in an API reference.
    Symbol {
        name: String,
        kind: SymbolKind,
        anchor: String,
        signature: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chip: Option<Id>,
        children: Vec<Block>,
    },
    /// Sanitized HTML.
    Html {
        value: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Inline {
    Text {
        value: String,
    },
    Emphasis {
        children: Vec<Inline>,
    },
    Strong {
        children: Vec<Inline>,
    },
    Code {
        value: String,
    },
    /// Empty `children` means the link shows the title of its target.
    Link {
        #[serde(rename = "ref")]
        target: Ref,
        children: Vec<Inline>,
        source: SourcePos,
    },
    Image {
        /// Path under `assets/`.
        src: String,
        alt: String,
    },
    Break {},
    /// Sanitized HTML.
    Html {
        value: String,
    },
}

/// The text of a heading or link without its formatting. Raw HTML is left out.
pub fn plain_text(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text { value } | Inline::Code { value } => value.clone(),
            Inline::Emphasis { children }
            | Inline::Strong { children }
            | Inline::Link { children, .. } => plain_text(children),
            Inline::Image { alt, .. } => alt.clone(),
            Inline::Break {} => " ".to_owned(),
            Inline::Html { .. } => String::new(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListItem {
    pub children: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    pub header: bool,
    #[serde(default = "one")]
    #[schemars(range(min = 1))]
    pub colspan: u32,
    #[serde(default = "one")]
    #[schemars(range(min = 1))]
    pub rowspan: u32,
    pub children: Vec<Block>,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub title: String,
    pub children: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum NoteKind {
    Note,
    Tip,
    Important,
    Warning,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SymbolKind {
    Function,
    Struct,
    Union,
    Enum,
    Macro,
    Typedef,
    Variable,
}

/// Place in the source, shown in link errors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourcePos {
    pub file: String,
    #[schemars(range(min = 1))]
    pub line: u32,
}
