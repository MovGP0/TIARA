//! `TINA component registry` import boundary (TIARA-8a4.36.18).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tcr",
    name: "TINA component registry",
    extensions: &["tcr"],
};
