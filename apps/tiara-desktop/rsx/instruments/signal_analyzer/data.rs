//! Coordinate transforms and instrument readouts for time and FFT plots.
use crate::instruments::units::reading;
use serde::Deserialize;
use std::fmt::Write as _;

pub(super) fn time(ps: f64) -> String {
    reading(ps * 1e-12, "s")
}
pub(super) fn hz(value: f64) -> String {
    reading(value, "Hz")
}
fn volts(value: f64) -> String {
    reading(value, "V")
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Record {
    pub capture: Option<Samples>,
    pub first_hz: Option<f64>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Samples {
    pub start_ps: f64,
    pub step_ps: f64,
    pub trigger_ps: Option<f64>,
    pub volts: Vec<f64>,
    pub min_volts: f64,
    pub max_volts: f64,
    #[cfg(target_arch = "wasm32")]
    pub rms_volts: Option<f64>,
    pub mean_volts: f64,
    pub bin_hz: f64,
    pub spectrogram: Vec<Frame>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Frame {
    #[cfg(target_arch = "wasm32")]
    pub duration_ps: Option<f64>,
    #[cfg(target_arch = "wasm32")]
    pub window_rms_volts: Option<f64>,
    pub at_ps: f64,
    pub rms_volts: Vec<f64>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_field_names,
    reason = "The analyzer wire format encodes the frequency unit in each field"
)]
pub(super) struct Band {
    pub first_hz: f64,
    pub last_hz: f64,
    pub bin_hz: f64,
    pub rbw_hz: f64,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Mask {
    pub start_hz: f64,
    pub stop_hz: f64,
    pub upper: Option<[f64; 2]>,
    pub lower: Option<[f64; 2]>,
}
#[derive(Clone, Deserialize)]
pub(super) struct Bins {
    pub band: Band,
    pub data: Option<Vec<f64>>,
    pub marker: Option<f64>,
    pub mask: Option<Mask>,
    pub density: Option<[f64; 3]>,
}

pub(super) fn points(samples: &[f64], x: impl Fn(f64) -> f64, y: impl Fn(f64) -> f64) -> String {
    let mut path = String::new();
    for (index, &value) in (0u32..).zip(samples) {
        if index > 0 {
            path.push(' ');
        }
        let _ = write!(&mut path, "{},{}", x(f64::from(index)), y(value));
    }
    path
}

pub(super) fn paint(value: f64, peak: f64) -> String {
    if value <= 0. || peak <= 0. {
        return "#102330".into();
    }
    let intensity = (1. + (value / peak).log10() / 4.).max(0.);
    let hue = (-160.0_f64).mul_add(intensity, 205.);
    let light = 48.0_f64.mul_add(intensity, 12.);
    format!("hsl({hue} 85% {light}%)")
}

pub(super) struct Spectrogram {
    pub range: String,
    pub bin: String,
    pub period: String,
    pub peak: String,
    pub rows: Vec<Vec<[String; 2]>>,
}

pub(super) fn spectrogram(record: &Samples, first: f64) -> Option<Spectrogram> {
    let rows = &record.spectrogram;
    let count = u32::try_from(rows.first()?.rms_volts.len()).ok()?;
    let peak = rows
        .iter()
        .flat_map(|r| &r.rms_volts)
        .copied()
        .fold(0., f64::max);
    let range = format!(
        "{} to {}",
        hz(first),
        hz(record
            .bin_hz
            .mul_add(f64::from(count.saturating_sub(1)), first))
    );
    let period = format!(
        "{} to {}",
        time(rows.first()?.at_ps),
        time(rows.last()?.at_ps)
    );
    let pixels = rows
        .iter()
        .map(|row| {
            let at = time(row.at_ps);
            (0u32..)
                .zip(&row.rms_volts)
                .map(|(i, &v)| {
                    let frequency = hz(record.bin_hz.mul_add(f64::from(i), first));
                    [
                        paint(v, peak),
                        format!("{at} · {frequency} · {} RMS", volts(v)),
                    ]
                })
                .collect()
        })
        .collect();
    Some(Spectrogram {
        range,
        bin: hz(record.bin_hz),
        period,
        peak: volts(peak),
        rows: pixels,
    })
}
