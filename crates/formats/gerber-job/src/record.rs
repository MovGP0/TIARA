//! External records of a Ucamco Gerber job file (format 2020.08), as written.
//!
//! Only the fields the mapper reads are typed. `Header`, `GeneralSpecs`,
//! `DesignRules`, `MaterialStackup` and any other member stay as JSON values in
//! `other`, so a record serializes back with nothing dropped.

use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::fmt;

/// The top-level job object.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct JobDocument {
    /// `FilesAttributes`, in the order the job lists them.
    #[serde(rename = "FilesAttributes")]
    pub files_attributes: Vec<JobFile>,
    /// Every other top-level member.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// One `FilesAttributes` entry, with its text kept exactly as written.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct JobFile {
    /// `Path`, relative to the job file. Required.
    #[serde(rename = "Path")]
    pub path: String,
    /// `FileFunction`, such as `Copper,L1,Top`.
    #[serde(
        rename = "FileFunction",
        default,
        deserialize_with = "present_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub file_function: Option<String>,
    /// `FileFormat`, such as `Gerber` or `XNC`. `KiCad` leaves it out.
    #[serde(
        rename = "FileFormat",
        default,
        deserialize_with = "present_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub file_format: Option<String>,
    /// `FilePolarity`, `Positive` or `Negative`.
    #[serde(
        rename = "FilePolarity",
        default,
        deserialize_with = "present_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub file_polarity: Option<String>,
    /// Every other member of the entry.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// An absent member is `None`; a present one must be a string, never `null`.
fn present_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    String::deserialize(deserializer).map(Some)
}

/// Decodes job text. Duplicate object keys anywhere are refused, because a
/// JSON map would otherwise keep one of them silently.
///
/// # Errors
/// Reports invalid JSON, duplicate keys, a missing `FilesAttributes` or `Path`,
/// and members of the wrong type.
pub fn parse(text: &str) -> Result<JobDocument, serde_json::Error> {
    serde_json::from_str::<UniqueKeys>(text)?;
    serde_json::from_str(text)
}

/// Walks any JSON value and fails on the first repeated key of an object.
struct UniqueKeys;

impl<'de> Deserialize<'de> for UniqueKeys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueKeysVisitor)
    }
}

struct UniqueKeysVisitor;

impl<'de> Visitor<'de> for UniqueKeysVisitor {
    type Value = UniqueKeys;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<UniqueKeys, E> {
        Ok(UniqueKeys)
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<UniqueKeys, E> {
        Ok(UniqueKeys)
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<UniqueKeys, E> {
        Ok(UniqueKeys)
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<UniqueKeys, E> {
        Ok(UniqueKeys)
    }

    fn visit_str<E: de::Error>(self, _: &str) -> Result<UniqueKeys, E> {
        Ok(UniqueKeys)
    }

    fn visit_unit<E: de::Error>(self) -> Result<UniqueKeys, E> {
        Ok(UniqueKeys)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<UniqueKeys, A::Error> {
        while seq.next_element::<UniqueKeys>()?.is_some() {}
        Ok(UniqueKeys)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<UniqueKeys, A::Error> {
        let mut seen = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if seen.contains(&key) {
                return Err(de::Error::custom(format_args!("duplicate key `{key}`")));
            }
            map.next_value::<UniqueKeys>()?;
            seen.insert(key);
        }
        Ok(UniqueKeys)
    }
}
