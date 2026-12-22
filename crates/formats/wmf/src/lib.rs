//! `Windows metafile` import boundary (TIARA-8a4.36.48).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "wmf",
    name: "Windows metafile",
    extensions: &["wmf"],
};
