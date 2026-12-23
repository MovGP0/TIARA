//! A reusable schematic and its instance metadata.
use crate::schematic_document::Document;

/// A circuit that stands for a part.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Macro {
    /// What the macro is called, which is what a sheet shows where one is
    /// placed.
    pub name: String,
    /// What its instances are labelled with - `U` for a macro that stands
    /// for an integrated circuit.
    pub label: String,
    /// The parameters it takes, as the macro properties dialog writes them.
    pub parameters: String,
    /// The circuit inside it.
    pub circuit: Document,
}
