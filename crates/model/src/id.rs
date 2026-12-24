use std::borrow::Cow;
use std::fmt;
use std::sync::LazyLock;

use regex_lite::Regex;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{value:?} is not a valid {kind}: expected {expected}")]
pub struct InvalidValue {
    pub kind: &'static str,
    pub value: String,
    pub expected: &'static str,
}

macro_rules! string_type {
    ($(#[$doc:meta])* $name:ident, $kind:literal, $pattern:literal, $expected:literal $(, not $reserved:literal)? $(, only if $valid:path)?) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String")]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, InvalidValue> {
                static PATTERN: LazyLock<Regex> =
                    LazyLock::new(|| Regex::new($pattern).expect("pattern is valid"));
                let value = value.into();
                if PATTERN.is_match(&value) $(&& value != $reserved)? $(&& $valid(&value))? {
                    Ok(Self(value))
                } else {
                    Err(InvalidValue { kind: $kind, value, expected: $expected })
                }
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = InvalidValue;
            fn try_from(value: String) -> Result<Self, InvalidValue> {
                Self::new(value)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl JsonSchema for $name {
            fn schema_name() -> Cow<'static, str> {
                stringify!($name).into()
            }
            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({
                    "type": "string",
                    "description": concat!("Expected ", $expected, "."),
                    "pattern": $pattern
                    $(, "not": { "const": $reserved })?
                })
            }
        }
    };
}

string_type!(
    /// ID of a docleaf or docspace. It appears in URLs.
    Id, "id", "^[a-z0-9]+(-[a-z0-9]+)*$",
    "lowercase letters, digits and single hyphens"
);

string_type!(
    /// Version of a docleaf or docspace. `latest` is reserved for the URL alias.
    Version, "version", "^[A-Za-z0-9][A-Za-z0-9._-]*$",
    "letters, digits, dots, hyphens and underscores, other than \"latest\"", not "latest"
);

string_type!(
    /// ID of a page inside a docleaf, such as `02-format` or `api/clock`.
    PageId, "page", "^[A-Za-z0-9_-][A-Za-z0-9._-]*(/[A-Za-z0-9_-][A-Za-z0-9._-]*)*$",
    "a relative path of letters, digits, dots, hyphens and underscores"
);

string_type!(
    /// A page inside a docleaf, or an anchor on it: `02-format` or
    /// `02-format#header`.
    PageAddress, "page address",
    "^[A-Za-z0-9_-][A-Za-z0-9._-]*(/[A-Za-z0-9_-][A-Za-z0-9._-]*)*(#\\S+)?$",
    "a page ID, optionally followed by # and an anchor without spaces", only if has_no_whitespace
);

fn has_no_whitespace(value: &str) -> bool {
    !value.contains(char::is_whitespace)
}

impl PageAddress {
    pub fn page(&self) -> PageId {
        PageId(self.split().0.to_owned())
    }

    pub fn anchor(&self) -> Option<&str> {
        self.split().1
    }

    pub(crate) fn without_anchor(&self) -> Self {
        Self(self.split().0.to_owned())
    }

    pub(crate) fn on_page(&self, page: &Self) -> Self {
        let page = page.split().0;
        Self(self.anchor().map_or_else(|| page.to_owned(), |anchor| format!("{page}#{anchor}")))
    }

    fn split(&self) -> (&str, Option<&str>) {
        match self.0.split_once('#') {
            Some((page, anchor)) => (page, Some(anchor)),
            None => (&self.0, None),
        }
    }
}

string_type!(
    /// SHA-256 of a file.
    Sha256, "sha256", "^[0-9a-f]{64}$", "64 lowercase hex digits"
);

/// Format version of a file. Only version 1 exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct SchemaVersion;

impl TryFrom<u32> for SchemaVersion {
    type Error = InvalidValue;
    fn try_from(value: u32) -> Result<Self, InvalidValue> {
        if value == 1 {
            Ok(Self)
        } else {
            Err(InvalidValue { kind: "schema", value: value.to_string(), expected: "1" })
        }
    }
}

impl From<SchemaVersion> for u32 {
    fn from(_: SchemaVersion) -> u32 {
        1
    }
}

impl JsonSchema for SchemaVersion {
    fn schema_name() -> Cow<'static, str> {
        "SchemaVersion".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "description": "Format version of this file.", "const": 1 })
    }
}
