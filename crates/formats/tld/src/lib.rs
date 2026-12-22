//! `TINA device catalogue` import boundary (TIARA-8a4.36.16).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tld",
    name: "TINA device catalogue",
    extensions: &["tld"],
};
