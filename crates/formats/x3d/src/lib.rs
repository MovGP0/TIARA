//! `X3D scene` export boundary (TIARA-8a4.36.60).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "x3d",
    name: "X3D scene",
    extensions: &["x3d"],
};
