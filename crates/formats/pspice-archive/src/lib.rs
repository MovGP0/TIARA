//! `PSpice project archive` import boundary (TIARA-8a4.36.36).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "pspice-archive",
    name: "PSpice project archive",
    extensions: &["zip"],
};
