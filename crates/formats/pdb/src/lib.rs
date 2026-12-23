//! `Package database` import boundary (TIARA-8a4.36.20).
//! The reader preserves section-specific terminal tokens for the package mapper.
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub mod codec;

pub const FORMAT: Format = Format {
    id: "pdb",
    name: "Package database",
    extensions: &["pdb"],
};
