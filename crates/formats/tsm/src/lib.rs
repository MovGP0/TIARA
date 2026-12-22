//! `TIARA draft and macro` import and export boundary (TIARA-8a4.36.3).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tsm",
    name: "TIARA draft and macro",
    extensions: &["tsm"],
};
