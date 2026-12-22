//! Samples a native Signal Editor draft through the transient source evaluator.

use std::path::Path;

use serde::Serialize;
use tiara_circuit::schematic_document::{Document, Id};
use tiara_circuit::schematic_file::GeneratorSignal;
use tiara_circuit::spice_netlist;

use crate::independent_source;

#[derive(Debug, Serialize)]
pub struct GeneratorPreview {
    pub unit: &'static str,
    pub points: Vec<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wav_channels: Option<u16>,
}

/// Evaluates the draft signal over its preview window without changing the circuit.
///
/// # Errors
/// Reports a source or waveform that cannot be evaluated.
pub fn preview(
    document: &Document,
    id: Id,
    bias: &str,
    signal: &GeneratorSignal,
) -> Result<GeneratorPreview, String> {
    preview_in(document, id, bias, signal, None)
}

/// Evaluates a signal draft using the circuit directory for linked waveforms.
///
/// # Errors
/// Reports a source or waveform that cannot be evaluated.
pub fn preview_in(
    document: &Document,
    id: Id,
    bias: &str,
    signal: &GeneratorSignal,
    source_directory: Option<&Path>,
) -> Result<GeneratorPreview, String> {
    let spice_netlist::NativeGeneratorPreview {
        line,
        window: [start, end],
        unit,
        wav_channels,
    } = spice_netlist::native_generator_preview(document, id, bias, signal, source_directory)?;
    let waveform = independent_source::read(&line)
        .map_err(|why| why.to_string())?
        .waveform
        .ok_or("The generator has no transient waveform.")?;
    let mut times: Vec<_> = (0..128)
        .map(|index| (f64::from(index) / 128.0).mul_add(end - start, start))
        .collect();
    times.push(end);
    let mut after = start;
    while let Some(time) = waveform
        .next_breakpoint(after)
        .filter(|time| *time > after && *time <= end)
    {
        times.push(time);
        after = time;
    }
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| a.to_bits() == b.to_bits());
    let mut points = Vec::with_capacity(times.len());
    for time in times {
        let before = waveform.approaching(time);
        let after = waveform.at(time);
        if !before.is_finite() || !after.is_finite() {
            return Err("The signal exceeds the preview's numeric range.".into());
        }
        if before.to_bits() != after.to_bits() {
            points.push([time, before]);
        }
        points.push([time, after]);
    }
    Ok(GeneratorPreview {
        unit,
        points,
        wav_channels,
    })
}
