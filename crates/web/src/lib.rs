//! Web server for the website and `docs serve`.
//!
//! [`router`] puts the HTML of a docleaf inside the menu of a docspace. What is
//! published comes from a [`Store`], so the website and a local preview share
//! everything else.

mod assets;
mod docs;
mod failure;
mod frame;
mod links;
mod package;
mod router;
mod site;
mod store;

pub use router::router;
pub use site::Site;
pub use store::{Store, StoreError};
