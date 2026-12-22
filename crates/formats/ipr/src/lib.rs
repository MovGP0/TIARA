//! `TINA interpreter program` import and export boundary (TIARA-8a4.36.64).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "ipr",
    name: "TINA interpreter program",
    extensions: &["ipr"],
};
