//! `JPEG image` import and export boundary (TIARA-8a4.36.44).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "jpeg",
    name: "JPEG image",
    extensions: &["jpg", "jpeg"],
};
