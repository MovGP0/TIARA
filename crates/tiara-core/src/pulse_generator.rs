//! Pulse generator model and legacy streaming PSG entry points.
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::Path;
pub use tiara_format_psg::{Psg, PsgReadError};
pub use tiara_signals::pulse_level::{ParsePulseLevelError, PulseLevel};
pub use tiara_signals::{PulsePoint, PulseSequence};

/// Ports Ghidra function `FUN_013f8580` at `0x013F8580`.
///
/// The parser ignores the first non-empty header line, requires a `Default`
/// section, reads its level, and then reads moment and level pairs until the
/// end marker. It adds records directly to `target`. An error therefore keeps
/// the valid prefix, as the recovered load path does.
///
/// # Errors
///
/// Returns [`PsgReadError`] for an I/O error, a missing marker, an incomplete
/// pair, an invalid moment, or an invalid level.
pub fn read_psg(reader: impl BufRead, target: &mut PulseSequence) -> Result<(), PsgReadError> {
    tiara_format_psg::read_edges(reader, |edge| {
        target.push(PulsePoint {
            moment: edge.seconds,
            level: edge.level,
        });
    })
}

/// Ports Ghidra function `FUN_013f7f40` at `0x013F7F40`.
///
/// The writer emits the recovered PSG header, the first point as the default
/// level, each later moment and level pair, and the final marker. Repeat data
/// is not part of this file format. `std::io::Write` supplies the maintained
/// output boundary, so no extra serialization library is required.
///
/// # Errors
///
/// Returns the first output error. The destination can contain partial text
/// after an error because the recovered writer has no rollback.
pub fn write_psg(writer: impl Write, sequence: &PulseSequence) -> io::Result<()> {
    tiara_format_psg::encode(
        writer,
        &tiara_format_psg::Sequence::from_points(sequence.points()),
    )
}

/// Reads a PSG file into `target` without rollback after a format error.
///
/// # Errors
///
/// Returns the first file-open, read, or format error.
pub fn read_psg_file(
    path: impl AsRef<Path>,
    target: &mut PulseSequence,
) -> Result<(), PsgReadError> {
    let file = File::open(path).map_err(PsgReadError::Io)?;
    read_psg(BufReader::new(file), target)
}

/// Creates or truncates a PSG file and writes `sequence`.
///
/// # Errors
///
/// Returns the first file-create, write, or flush error.
pub fn write_psg_file(path: impl AsRef<Path>, sequence: &PulseSequence) -> io::Result<()> {
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);
    write_psg(&mut writer, sequence)?;
    writer.flush()
}

#[cfg(test)]
#[path = "pulse_generator_tests.rs"]
mod pulse_generator_tests;
