//! Analog `ADFDc` filter files. The native reader (`FUN_01182570`) and
//! writer (`FUN_01183c40`) consume one text line per scalar. The first
//! plot describes the specification, the second is the response sweep.

use super::{Approximation, Realisation, Sample, Selectivity, Spec, grid, math};
use serde::Serialize;
use std::f64::consts::{PI, TAU};
use tiara_formats::windows_1252::ansi_char;

mod writer;
pub use writer::write;
#[cfg(test)]
mod tests;

const MAX_BYTES: usize = 64 * 1024;
const HEADER: usize = 20;
// Each native coefficient array has space for 501 scalars, three per section.
// The synthesizer has separate, lower limits for new designs.
const MAX_ORDER: u32 = 334;

#[derive(Debug, Serialize)]
pub struct Filter {
    pub encoding: &'static str,
    pub description: String,
    #[serde(flatten)]
    pub spec: Spec,
    pub order: u32,
    pub gain: f64,
    /// Numerator and denominator triples, descending powers of s.
    pub sections: Vec<[f64; 6]>,
    pub points: Vec<Sample>,
}

const FAMILIES: [(u8, Approximation); 4] = [
    (b'B', Approximation::Butterworth),
    (b'C', Approximation::Chebyshev),
    (b'E', Approximation::Elliptic),
    (b'I', Approximation::InverseChebyshev),
];
const SHAPES: [(u8, Selectivity); 4] = [
    (b'L', Selectivity::Lowpass),
    (b'H', Selectivity::Highpass),
    (b'P', Selectivity::Bandpass),
    (b'S', Selectivity::Bandstop),
];

fn decode<T: Copy>(table: &[(u8, T)], code: u8) -> Result<T, String> {
    table
        .iter()
        .find(|row| row.0 == code)
        .map(|row| row.1)
        .ok_or_else(|| "Unknown DTB approximation or selectivity.".into())
}

fn lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes
        .strip_suffix(b"\n")
        .unwrap_or(bytes)
        .split(|b| *b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
}

fn number<T: std::str::FromStr>(bytes: &[u8], line: usize) -> Result<T, String> {
    std::str::from_utf8(bytes.trim_ascii())
        .ok()
        .filter(|s| s.len() <= 64)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("Invalid DTB number on line {line}."))
}

fn settings(header: &[u8], mode: &[u8], values: &[f64]) -> Result<Spec, String> {
    let [b'A', b'D', b'F', b'D', b'c', b'A', family, shape] = *header else {
        return Err("Choose an analog ADFDcA filter parameter file (.dtb).".into());
    };
    let selectivity = decode(&SHAPES, shape)?;
    let approximation = decode(&FAMILIES, family)?;
    let realisation = match number::<u8>(mode, 3)? {
        0 => Realisation::Passive,
        1 => Realisation::Active,
        _ => return Err("Unknown DTB realisation.".into()),
    };
    if realisation == Realisation::Passive && approximation == Approximation::InverseChebyshev {
        return Err("Inverse Chebyshev requires an active filter.".into());
    }
    let &[
        _,
        _,
        _,
        start_hz,
        stop_hz,
        _,
        sample_rate,
        p1,
        p2,
        s1,
        s2,
        fp1,
        fp2,
        fs1,
        fs2,
        _,
    ] = values
    else {
        return Err("Incomplete DTB parameter block.".into());
    };
    if sample_rate != 0. {
        return Err("An analog DTB must have zero sampling frequency.".into());
    }
    let edges = match selectivity {
        Selectivity::Lowpass => vec![fp1, fs1],
        Selectivity::Highpass => vec![fs1, fp1],
        Selectivity::Bandpass => vec![fs1, fp1, fp2, fs2],
        Selectivity::Bandstop => vec![fp1, fs1, fs2, fp2],
    };
    let spec = Spec {
        selectivity,
        approximation,
        realisation,
        pass_db: -p1,
        stop_db: -s1,
        pass_db2: (selectivity == Selectivity::Bandstop).then_some(-p2),
        stop_db2: (selectivity == Selectivity::Bandpass
            || (selectivity == Selectivity::Bandstop && s2 != 0.))
            .then_some(-s2),
        edges,
        start_hz,
        stop_hz,
        // A DTB does not encode the hardware implementation.
        series_first: true,
        resistance: 1000.,
        capacitance: 1e-9,
        amplifier: None,
    };
    math::validate(&spec)?;
    Ok(spec)
}

/// Load a complete analog DTB without modifying the current design.
///
/// # Errors
/// Rejects unsupported headers, invalid bands, missing, extra or non-finite
/// values and coefficients inconsistent with the declared order.
pub fn read(bytes: &[u8]) -> Result<Filter, String> {
    if bytes.len() > MAX_BYTES || bytes.contains(&0) {
        return Err("Expected a text DTB of at most 64 KiB.".into());
    }
    let rows = lines(bytes).collect::<Vec<_>>();
    if rows.len() < HEADER {
        return Err("Incomplete DTB header or filter parameters.".into());
    }
    if rows[1].iter().any(u8::is_ascii_control) {
        return Err("Invalid DTB description.".into());
    }
    let order = number::<u32>(rows[3], 4)?;
    if !(1..=MAX_ORDER).contains(&order) {
        return Err(format!("DTB order must be between 1 and {MAX_ORDER}."));
    }
    let count = usize::try_from(order.div_ceil(2)).map_err(|why| why.to_string())?;
    if rows.len() != HEADER + count * 6 {
        return Err(format!(
            "Expected {count} DTB coefficient sections for order {order}."
        ));
    }
    let values = rows[4..]
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let n = number::<f64>(row, index + 5)?;
            if n.is_finite() {
                Ok(n)
            } else {
                Err(format!("Non-finite DTB value on line {}.", index + 5))
            }
        })
        .collect::<Result<Vec<_>, String>>()?;
    let spec = settings(rows[0], rows[2], &values[..16])?;
    let (sections, _) = values[16..].as_chunks::<6>();
    for (index, &[b2, b1, b0, a2, a1, a0]) in sections.iter().enumerate() {
        let first_order = index == 0 && !order.is_multiple_of(2);
        if (first_order && (b2 != 0. || a2 != 0. || a1 == 0.))
            || (!first_order && a2 == 0.)
            || (b2 == 0. && b1 == 0. && b0 == 0.)
            || a0 == 0.
        {
            return Err(format!("Invalid DTB coefficient section {}.", index + 1));
        }
    }
    let points = response(&spec, values[15], sections)?;
    Ok(Filter {
        points,
        encoding: "ADFDc",
        description: rows[1].iter().copied().map(ansi_char).collect(),
        spec,
        order,
        gain: values[15],
        sections: sections.to_vec(),
    })
}

// Use the stored transfer, even when synthesis from the same limits would
// select a different cutoff. Sum log magnitudes to avoid multiplying poles.
fn response(spec: &Spec, gain: f64, sections: &[[f64; 6]]) -> Result<Vec<Sample>, String> {
    let mut frequencies = grid(spec);
    for &[b2, b1, b0, ..] in sections {
        if b2 != 0. && b1 == 0. {
            let zero = (b0 / b2).sqrt() / TAU;
            if (spec.start_hz..=spec.stop_hz).contains(&zero)
                && let Err(i) = frequencies.binary_search_by(|hz| hz.total_cmp(&zero))
            {
                frequencies.insert(i, zero);
            }
        }
    }
    frequencies
        .into_iter()
        .map(|hz| {
            let w = TAU * hz;
            let mut magnitude = gain.abs().log10();
            let mut angle = if gain < 0. { PI } else { 0. };
            for &[b2, b1, b0, a2, a1, a0] in sections {
                let (nr, ni) = ((-w * w).mul_add(b2, b0), w * b1);
                let (dr, di) = ((-w * w).mul_add(a2, a0), w * a1);
                let denominator = dr.hypot(di);
                let numerator = nr.hypot(ni);
                if denominator == 0. || !denominator.is_finite() || !numerator.is_finite() {
                    return Err(format!("Undefined DTB response at {hz} Hz."));
                }
                magnitude += numerator.log10() - denominator.log10();
                angle += ni.atan2(nr) - di.atan2(dr);
            }
            Ok(Sample {
                hz,
                db: (20. * magnitude).max(-600.),
                phase: (angle + PI).rem_euclid(TAU).to_degrees() - 180.,
            })
        })
        .collect()
}
