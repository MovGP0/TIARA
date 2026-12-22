//! `Gerber PCB artwork` export boundary (TIARA-8a4.36.55).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "gerber",
    name: "Gerber PCB artwork",
    extensions: &["gbr"],
};
