//! `Component 3D library` import boundary (TIARA-8a4.36.21).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "3dl",
    name: "Component 3D library",
    extensions: &["3dl"],
};
