//! `TINA tolerance and catalogue record` import and export boundary (TIARA-8a4.36.15).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "tlr",
    name: "TINA tolerance and catalogue record",
    extensions: &[],
};
