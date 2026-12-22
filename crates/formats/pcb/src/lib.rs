//! `Board layout interchange` export boundary (TIARA-8a4.36.41).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "pcb",
    name: "Board layout interchange",
    extensions: &["pcb"],
};
