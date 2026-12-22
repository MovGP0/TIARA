//! `TINA device symbol library` import boundary (TIARA-8a4.36.17).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "ddb",
    name: "TINA device symbol library",
    extensions: &["ddb"],
};
