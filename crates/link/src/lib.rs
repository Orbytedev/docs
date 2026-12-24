//! Internal links: reads addresses, then picks the target for the docspace
//! being read.
//!
//! This crate decides which docleaf in which docspace a link opens. Whether the
//! page, anchor or symbol exists there is checked against `xref.json` later.

mod address;
mod resolve;
mod site_url;

pub use address::{AddressError, decode_anchor, parse};
pub use resolve::{Catalog, Reader, ResolveError, Target, VersionChoice, resolve};
pub use site_url::{is_site_url, parse_site_url};
