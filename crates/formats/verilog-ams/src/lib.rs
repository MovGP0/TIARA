//! `Verilog-AMS model` import boundary (TIARA-8a4.36.53).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "verilog-ams",
    name: "Verilog-AMS model",
    extensions: &["vams"],
};
