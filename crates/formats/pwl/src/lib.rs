//! `Piecewise linear waveform` import and export boundary (TIARA-8a4.36.8).
//! Format identity only. No conversion port is registered.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "pwl",
    name: "Piecewise linear waveform",
    extensions: &["pwl"],
};
