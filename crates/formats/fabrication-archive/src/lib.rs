//! `Fabrication ZIP archive` import boundary (TIARA-8a4.36.75).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "fabrication-archive",
    name: "Fabrication ZIP archive",
    extensions: &["zip"],
};
