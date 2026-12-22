//! `Digital signal generator samples` import and export boundary (TIARA-8a4.36.10).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "dgb",
    name: "Digital signal generator samples",
    extensions: &["dgb"],
};
