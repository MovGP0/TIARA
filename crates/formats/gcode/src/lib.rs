//! `PCB milling G-code` export boundary (TIARA-8a4.36.56).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "gcode",
    name: "PCB milling G-code",
    extensions: &["gcode", "nc"],
};
