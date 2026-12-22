//! `TINA 3D view` import and export boundary (TIARA-8a4.36.62).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "3dv",
    name: "TINA 3D view",
    extensions: &["3dv"],
};
