//! `Gerber job manifest` import boundary (TIARA-8a4.36.74).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "gerber-job",
    name: "Gerber job manifest",
    extensions: &["gbrjob"],
};
