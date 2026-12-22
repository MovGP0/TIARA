//! `SPICE model library` import boundary (TIARA-8a4.36.22).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "spice-library",
    name: "SPICE model library",
    extensions: &["lib", "mod"],
};
