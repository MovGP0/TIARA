//! File records mirror the JSON document. Never format the source or echo JSON
//! parse errors since even an unexpected value can contain a password.
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Document {
    pub meta: Meta,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub globally_unique_keys: bool,
    pub source: Source,
    pub libraries: Vec<Library>,
}
#[derive(Deserialize)]
pub struct Meta {
    pub version: u32,
}

#[derive(Deserialize)]
pub struct Source {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub dsn: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub connection_string: String,
    pub timeout_seconds: Option<u32>,
}

#[derive(Deserialize)]
pub struct Library {
    pub name: String,
    pub table: String,
    pub key: String,
    pub symbols: String,
    #[serde(default)]
    pub footprints: String,
    #[serde(default)]
    pub fields: Vec<Field>,
    #[serde(default)]
    pub properties: Properties,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Properties {
    pub description: String,
    pub keywords: String,
    pub footprint_filters: String,
    pub exclude_from_bom: String,
    pub exclude_from_board: String,
    pub exclude_from_sim: String,
}

#[derive(Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "File format has four independent flags"
)]
pub struct Field {
    pub name: String,
    pub column: String,
    #[serde(default)]
    pub visible_on_add: bool,
    #[serde(default)]
    pub visible_in_chooser: bool,
    #[serde(default)]
    pub show_name: bool,
    #[serde(default)]
    pub inherit_properties: bool,
}
