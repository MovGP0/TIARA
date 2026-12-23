//! Legacy generator callbacks and compatibility exports.
use std::io::{self, Write};
pub use tiara_format_dgb::Dgb;
pub use tiara_format_dsg::{Dsg, DsgReadError, read_definition_into, write_definition};
pub use tiara_signals::{DsgChannelDefinition, DsgDefinition, GeneratorSamples};

const SAMPLE_EXPORT_LENGTH: u32 = 0x200;

pub trait SampleExportModel {
    fn length(&self) -> u32;
    fn set_length(&mut self, length: u32);
    fn period(&self) -> f64;
    fn set_period(&mut self, period: f64);
    fn packed_words(&self) -> Vec<u32>;
}

/// Reimplements Ghidra function `FUN_01511240` at `0x01511240`.
///
/// The model is temporarily requested at 512 samples and its period is scaled
/// by old length divided by the resulting length. The text Data section stores
/// one 16-bit binary word per sample, where every nonzero two-bit channel value
/// becomes one. Period and length are restored only after a fully successful
/// write; an earlier failure keeps the temporary model state.
///
/// # Errors
///
/// Returns the first output error and does not roll back model or file state.
pub fn write_sample_data(writer: impl Write, model: &mut dyn SampleExportModel) -> io::Result<()> {
    let old_length = model.length();
    let old_period = model.period();
    model.set_length(SAMPLE_EXPORT_LENGTH);
    let sample_length = model.length();
    let sample_period = old_period * f64::from(old_length) / f64::from(sample_length);
    model.set_period(sample_period);
    let written_period = model.period();
    let words = model.packed_words();

    let sample_count = usize::try_from(sample_length).unwrap_or(usize::MAX);
    if words.len() < sample_count {
        return Err(io::Error::other(
            "generator returned fewer words than requested",
        ));
    }
    tiara_format_dgb::encode(
        writer,
        &tiara_format_dgb::Samples {
            period: written_period,
            words: words
                .into_iter()
                .take(sample_count)
                .map(tiara_format_dgb::collapse_sample_word)
                .collect(),
            encoding: tiara_format_dgb::Encoding::BinaryRows,
        },
    )?;
    model.set_period(old_period);
    model.set_length(old_length);
    Ok(())
}

#[cfg(test)]
#[path = "digital_signal_generator_file_tests.rs"]
mod digital_signal_generator_file_tests;
