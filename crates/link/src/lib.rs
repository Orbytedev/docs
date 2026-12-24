//! Internal links: reads addresses, then picks the target for the docspace
//! being read.
//!
//! [`resolve`] decides which docleaf in which docspace a link opens, and
//! [`Contents`] finds the page, anchor or symbol there.

mod address;
mod contents;
mod resolve;
mod similar;
mod site_url;

pub use address::{AddressError, decode_anchor, parse};
pub use contents::{ContentError, Contents, Place};
pub use resolve::{Catalog, Context, Reader, ResolveError, Target, VersionChoice, resolve};
pub use site_url::{is_site_url, parse_site_url};
