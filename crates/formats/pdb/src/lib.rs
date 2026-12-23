//! `Package database` import boundary (TIARA-8a4.36.20).
//! The reader preserves section-specific terminal tokens for the package mapper.
#![forbid(unsafe_code)]

use std::io;

use tiara_circuit::package::Package;
use tiara_format_ports::{Format, Import, ImportMapper};

pub mod codec;
pub mod mapper;

#[cfg(test)]
mod import_tests;

pub const FORMAT: Format = Format {
    id: "pdb",
    name: "Package database",
    extensions: &["pdb"],
};

/// The section is required. The same key and alias can have incompatible
/// assignments in different sections of one file.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SectionKind {
    Spice,
    Diode,
    Bjt,
    Fet,
    Mixed,
    OtherSc,
    DigitalIcs,
}

impl SectionKind {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Spice => "Spice",
            Self::Diode => "Diode",
            Self::Bjt => "BJT",
            Self::Fet => "FET",
            Self::Mixed => "Mixed",
            Self::OtherSc => "OtherSC",
            Self::DigitalIcs => "DigitalICs",
        }
    }
}

/// Import one selected package from a library. Use the mapper directly to
/// resolve multiple selections against the same decoded document.
#[derive(Clone, Copy, Debug)]
pub struct Pdb<'a> {
    pub section: SectionKind,
    pub component: &'a str,
    pub footprint: &'a str,
    pub unit: u32,
}

impl Import<Package> for Pdb<'_> {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Package> {
        mapper::PackageMapper(*self).to_model(&codec::Document::parse(bytes)?)
    }
}
