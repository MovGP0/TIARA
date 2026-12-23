//! `Touchstone network parameters` import and export boundary (TIARA-8a4.36.13).
//! Full, single-ended S matrices in Touchstone 1.0 and 2.0.
//! The caller supplies the port count from the filename or network settings.
//! See <https://ibis.org/touchstone_ver2.0/touchstone_ver2_0.pdf>.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "touchstone",
    name: "Touchstone network parameters",
    extensions: &["s1p", "s2p", "s3p", "s4p", "snp", "ts"],
};
mod codec;
mod mapper;

pub use codec::{Document, FrequencyUnit, Representation, Sample, Version, decode, encode};
pub use mapper::Touchstone;
