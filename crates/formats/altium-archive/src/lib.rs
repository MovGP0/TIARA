//! `Altium packaged project` import boundary (TIARA-8a4.36.37).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "altium-archive",
    name: "Altium packaged project",
    extensions: &["zip"],
};
