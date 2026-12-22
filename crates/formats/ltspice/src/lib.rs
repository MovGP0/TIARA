//! `LTspice deck` export boundary (TIARA-8a4.36.26).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "ltspice",
    name: "LTspice deck",
    extensions: &["cir"],
};
