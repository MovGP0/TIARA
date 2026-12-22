//! `QSPICE schematic` import boundary (TIARA-8a4.36.31).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "qsc",
    name: "QSPICE schematic",
    extensions: &["qsc"],
};
