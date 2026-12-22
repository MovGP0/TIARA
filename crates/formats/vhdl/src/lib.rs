//! `VHDL design` import boundary (TIARA-8a4.36.50).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "vhdl",
    name: "VHDL design",
    extensions: &["vhd", "vhdl"],
};
