//! Data types shared by every part of Docbinder.
//!
//! The JSON Schemas in `schemas/` are generated from these types, so the two
//! cannot drift apart. See `tests/schemas.rs`.

mod aliases;
mod config;
mod id;
mod lock;
mod package;
mod page;
mod reference;

pub use aliases::{AliasError, apply_aliases};
pub use config::{ConfigError, Docleaf, Docspace, NavItem, Source, SourceKind, id_in_yaml};
pub use id::{Id, InvalidValue, PageAddress, PageId, SchemaVersion, Sha256, Version};
pub use lock::{Lock, LockError, LockedDocleaf, LockedDocspace};
pub use package::{
    Git, Links, Manifest, Nav, NavPage, PageLink, Symbol, Symbols, Xref, XrefAnchor, XrefPage,
    XrefSymbol,
};
pub use page::{
    Block, Cell, Inline, ListItem, NoteKind, Page, SourcePos, SymbolKind, Tab, plain_text,
};
pub use reference::Ref;
