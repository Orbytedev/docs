//! Data types shared by every part of SUDS.
//!
//! The JSON Schemas in `schemas/` are generated from these types, so the two
//! cannot drift apart. See `tests/schemas.rs`.

mod config;
mod id;
mod package;
mod page;
mod reference;

pub use config::{ConfigError, Docleaf, Docspace, NavItem, Source, SourceKind};
pub use id::{Id, InvalidValue, PageId, SchemaVersion, Sha256, Version};
pub use package::{Git, Manifest, Xref, XrefAnchor, XrefPage, XrefSymbol};
pub use page::{Block, Cell, Inline, ListItem, NoteKind, Page, SourcePos, SymbolKind, Tab};
pub use reference::Ref;
