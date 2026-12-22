//! `VRML scene` import and export boundary (TIARA-8a4.36.61).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "vrml",
    name: "VRML scene",
    extensions: &["wrl", "vrml"],
};
