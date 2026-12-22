//! `WEBENCH TINA-TI project archive` import boundary (TIARA-8a4.36.38).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "webench-archive",
    name: "WEBENCH TINA-TI project archive",
    extensions: &["zip"],
};
