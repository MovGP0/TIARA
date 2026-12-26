//! File and REST v1 documents. Source credentials must never be formatted.
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Document {
    pub meta: Meta,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub source: Source,
}
#[derive(Deserialize)]
pub struct Meta {
    pub version: f64,
}
#[derive(Deserialize)]
pub struct Source {
    #[serde(rename = "type")]
    pub kind: String,
    pub api_version: String,
    pub root_url: String,
    pub token: String,
    pub timeout_parts_seconds: Option<u32>,
    pub timeout_categories_seconds: Option<u32>,
}

#[derive(Deserialize)]
pub struct Endpoints {
    pub categories: String,
    pub parts: String,
}

#[derive(Deserialize)]
pub struct Entry {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub fields: BTreeMap<String, Field>,
}

#[derive(Deserialize)]
pub struct Field {
    pub value: String,
    pub visible: Option<String>,
}

#[derive(Deserialize)]
pub struct Details {
    #[serde(flatten)]
    pub entry: Entry,
    #[serde(rename = "symbolIdStr")]
    pub symbol_id: String,
    pub keywords: Option<String>,
    pub exclude_from_bom: Option<String>,
    pub exclude_from_board: Option<String>,
    pub exclude_from_sim: Option<String>,
    #[serde(default)]
    pub footprint_filters: Vec<String>,
}
