//! `Wave audio` import and export boundary (TIARA-8a4.36.11).
//! RIFF chunks are lossless at the file boundary. The audio model contains
//! only integer PCM samples and their timing, without ancillary metadata.
#![forbid(unsafe_code)]

use std::io::{self, Write};
use tiara_format_ports::{Export, Format, Import};

pub mod codec;
mod mapper;
pub use mapper::PcmWave;

pub const FORMAT: Format = Format {
    id: "wav",
    name: "Wave audio",
    extensions: &["wav"],
};

pub struct Wave;

impl Import<PcmWave<'static>> for Wave {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<PcmWave<'static>> {
        PcmWave::read(bytes)
            .map(PcmWave::into_owned)
            .map_err(|why| io::Error::new(io::ErrorKind::InvalidData, why))
    }
}

impl Export<PcmWave<'_>> for Wave {
    type Error = io::Error;

    fn export(&self, wave: &PcmWave<'_>, output: &mut dyn Write) -> io::Result<()> {
        wave.to_record().write(output)
    }
}

#[cfg(test)]
mod tests;
