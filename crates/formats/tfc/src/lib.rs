//! `TINA flowchart` import and export boundary (TIARA-8a4.36.63).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tfc",
    name: "TINA flowchart",
    extensions: &["tfc"],
};
