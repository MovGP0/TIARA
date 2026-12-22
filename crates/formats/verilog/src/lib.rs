//! `Verilog design` import boundary (TIARA-8a4.36.51).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "verilog",
    name: "Verilog design",
    extensions: &["v"],
};
