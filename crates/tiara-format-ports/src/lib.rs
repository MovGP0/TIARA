//! Application-owned contracts for converting files at the edge of TIARA.
//!
//! Callers depend on `Import` and `Export` and their own model types. A codec
//! reads or writes its own records. A separate mapper handles units, identity,
//! defaults and representability. Only the composition root selects a codec.
#![forbid(unsafe_code)]

use std::io::Write;

/// File identity for discovery. A filename can identify several candidates
/// (e.g. ZIP archives). Only an implemented port can perform a conversion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Format {
    pub id: &'static str,
    pub name: &'static str,
    pub extensions: &'static [&'static str],
}

/// Application input port. A failed operation must not publish a partial model.
pub trait Import<Model> {
    type Error: std::error::Error;

    /// # Errors
    /// Reports malformed data or a failed conversion to the requested model.
    fn import(&self, bytes: &[u8]) -> Result<Model, Self::Error>;
}

/// Application output port. The caller owns file selection and atomic replacement.
pub trait Export<Model: ?Sized> {
    type Error: std::error::Error;

    /// # Errors
    /// Reports unrepresentable fields, encoding errors or output failures.
    fn export(&self, model: &Model, output: &mut dyn Write) -> Result<(), Self::Error>;
}

/// Adapter-side service translating a parsed record or document to domain data.
pub trait ImportMapper<Record: ?Sized, Model> {
    type Error: std::error::Error;

    /// # Errors
    /// Reports values or relationships that cannot be mapped faithfully.
    fn to_model(&self, record: &Record) -> Result<Model, Self::Error>;
}

/// Adapter-side service building format-specific records from domain data.
pub trait ExportMapper<Model: ?Sized, Record> {
    type Error: std::error::Error;

    /// # Errors
    /// Reports values or relationships outside the target format.
    fn to_record(&self, model: &Model) -> Result<Record, Self::Error>;
}
