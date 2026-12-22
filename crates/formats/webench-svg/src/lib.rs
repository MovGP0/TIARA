//! `WEBENCH schematic SVG` import boundary (TIARA-8a4.36.35).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "webench-svg",
    name: "WEBENCH schematic SVG",
    extensions: &["svg"],
};
