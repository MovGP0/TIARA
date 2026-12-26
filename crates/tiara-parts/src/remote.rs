//! Connection settings and browsable entries for remote parts libraries.
use serde::Serialize;

#[derive(Serialize)]
pub struct Profile {
    pub name: String,
    pub description: String,
    pub origin: String,
    pub categories_seconds: u32,
    pub parts_seconds: u32,
    // These are strictly native. Don't derive Debug for this type.
    #[serde(skip)]
    pub endpoint: String,
    #[serde(skip)]
    pub token: String,
}

#[derive(Clone, Serialize)]
pub struct Choice {
    pub id: String,
    pub fields: Vec<super::Field>,
    pub name: String,
    pub description: String,
}
