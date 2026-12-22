//! `Touchstone network parameters` import boundary (TIARA-8a4.36.13).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "touchstone",
    name: "Touchstone network parameters",
    extensions: &["s1p", "s2p", "snp", "ts"],
};
