//! `Multisim Live design` import boundary (TIARA-8a4.36.33).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "msjs",
    name: "Multisim Live design",
    extensions: &["msjs"],
};
