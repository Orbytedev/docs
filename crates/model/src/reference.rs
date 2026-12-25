use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Id, PageId, Version};

/// Where a link points, before a target is picked for the docspace being read.
///
/// `Display` writes the address form used in `data-ref`, such as
/// `leaf://bootloader-guide/02-format#header`. In anchors and symbol names, spaces
/// and characters that end the name are written as `%20`, `%2F` and so on.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Ref {
    /// `leaf://<docleaf>/<page>#<anchor>`
    Leaf {
        leaf: Id,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<PageId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        anchor: Option<String>,
    },
    /// `space://<docspace>@<version>/<docleaf>/<page>#<anchor>`
    Space {
        space: Id,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<Version>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        leaf: Option<Id>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<PageId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        anchor: Option<String>,
    },
    /// `sym://<docleaf>/<name>?chip=<chip>`
    Sym {
        leaf: Id,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chip: Option<Id>,
    },
    /// A link out of the docs, kept as written.
    External { url: String },
}

impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (page, anchor) = match self {
            Self::Leaf { leaf, page, anchor } => {
                write!(f, "leaf://{leaf}")?;
                (page, anchor)
            }
            Self::Space { space, version, leaf, page, anchor } => {
                write!(f, "space://{space}")?;
                if let Some(version) = version {
                    write!(f, "@{version}")?;
                }
                if let Some(leaf) = leaf {
                    write!(f, "/{leaf}")?;
                }
                (page, anchor)
            }
            Self::Sym { leaf, name, chip } => {
                write!(f, "sym://{leaf}/{}", percent_encode(name, "%/?#"))?;
                return match chip {
                    Some(chip) => write!(f, "?chip={chip}"),
                    None => Ok(()),
                };
            }
            Self::External { url } => return f.write_str(url),
        };
        if let Some(page) = page {
            write!(f, "/{page}")?;
        }
        if let Some(anchor) = anchor {
            write!(f, "#{}", percent_encode(anchor, "%"))?;
        }
        Ok(())
    }
}

fn percent_encode(name: &str, special: &str) -> String {
    let mut encoded = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_whitespace() || c.is_control() || special.contains(c) {
            encoded.extend(c.to_string().bytes().map(|byte| format!("%{byte:02X}")));
        } else {
            encoded.push(c);
        }
    }
    encoded
}
