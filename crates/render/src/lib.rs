//! Turns pages into HTML and Markdown when a package is built, so that nothing
//! is rendered while a reader waits.

mod escape;
mod fill;
mod highlight;
mod html;
mod markdown;

pub use fill::{FillError, LinkTarget, add_anchor_aliases, fill_assets, fill_links};
pub use html::html;
pub use markdown::markdown;
