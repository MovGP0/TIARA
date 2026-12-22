//! `LTspice schematic` import boundary (TIARA-8a4.36.30).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "asc",
    name: "LTspice schematic",
    extensions: &["asc"],
};
