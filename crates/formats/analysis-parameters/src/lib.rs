//! `TINA analysis parameter record` import and export boundary (TIARA-8a4.36.66).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "analysis-parameters",
    name: "TINA analysis parameter record",
    extensions: &[],
};
