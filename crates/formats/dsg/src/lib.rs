//! `Digital signal generator definition` import and export boundary (TIARA-8a4.36.9).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "dsg",
    name: "Digital signal generator definition",
    extensions: &["dsg"],
};
