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
        program,
    } = spice_netlist::native_generator_preview(document, id, bias, signal, source_directory)?;
    if let Some((source, bias, subdivisions)) = program {
        let name = line.split_whitespace().next().unwrap_or_default();
        let mut bindings = crate::interpreter::Bindings::default();
        bindings.bind_circuit(document);
        let error = |why: crate::interpreter::Diagnostic| {
            format!(
                "{name}: Signal(t) at line {}, column {}: {}",
                why.line, why.column, why.message
            )
        };
        let mut points = crate::interpreter::SignalProgram::compile(&source)
            .map_err(error)?
            .preview(
                start,
                end,
                subdivisions,
                &bindings,
                &std::sync::atomic::AtomicBool::new(false),
            )
            .map_err(error)?;
        for [time, value] in &mut points {
            *value = independent_source::biased(name, *time, bias, *value)
                .map_err(|why| why.to_string())?;
        }
        return Ok(GeneratorPreview {
            unit,
            points,
            wav_channels,
        });
    }
    sample(&line, [start, end], unit, wav_channels, None)
}

/// Preview a draft source card using the same evaluator as the transient solver.
///
/// # Errors
/// Rejects invalid cards, preview spans and excessive sampling requests.
pub fn draft_source(
    unit: &'static str,
    value: &str,
    duration: &str,
) -> Result<GeneratorPreview, String> {
    let source = match unit {
        "V" => "V1",
        "A" => "I1",
        _ => return Err("Select a voltage or current source.".into()),
    };
    let end = crate::expression::evaluate(duration)
        .ok()
        .filter(|time| time.is_finite() && *time > 0.0)
        .ok_or("Enter a positive preview duration in seconds.")?;
    sample(
        &format!("{source} in 0 {value}"),
        [0.0, end],
        unit,
        None,
        Some(8192),
    )
}

fn sample(
    line: &str,
    [start, end]: [f64; 2],
    unit: &'static str,
    wav_channels: Option<u16>,
    limit: Option<usize>,
) -> Result<GeneratorPreview, String> {
    let source = independent_source::read(line).map_err(|why| why.to_string())?;
    let Some(waveform) = source.waveform else {
        if limit.is_none() {
            return Err("The generator has no transient waveform.".into());
        }
        return Ok(GeneratorPreview {
            unit,
            points: vec![[start, source.dc], [end, source.dc]],
            wav_channels,
        });
    };
    let mut times: Vec<_> = (0..128)
        .map(|index| (f64::from(index) / 128.0).mul_add(end - start, start))
        .collect();
    times.push(end);
    let mut after = start;
    while let Some(time) = waveform
        .next_breakpoint(after)
        .filter(|time| *time > after && *time <= end)
    {
        if limit.is_some_and(|maximum| times.len() >= maximum) {
            return Err("Too many waveform edges. Shorten the preview duration.".into());
        }
        times.push(time);
        after = time;
    }
    if let Some(maximum) = limit {
        // Resolve short envelopes and high-frequency carriers as well as corners.
        let mut at = start;
        loop {
            if at >= end {
                break;
            }
            let step = waveform.adaptive_step_limit(at);
            let next = waveform
                .next_breakpoint(at)
                .unwrap_or(end)
                .min(end)
                .min(at + step);
            if next <= at || times.len() >= maximum {
                return Err("Shorten the preview duration to resolve this waveform.".into());
            }
            times.push(next);
            at = next;
        }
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
