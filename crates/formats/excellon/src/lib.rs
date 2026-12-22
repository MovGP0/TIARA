//! `Excellon drill layer` import boundary (TIARA-8a4.36.73).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "excellon",
    name: "Excellon drill layer",
    extensions: &["drl", "xln"],
};
