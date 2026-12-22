//! `TINA circuit` import and export boundary (TIARA-8a4.36.4).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tsc",
    name: "TINA circuit",
    extensions: &["tsc"],
};
