//! Single-sided scope spectra and ideal periodic filters.
use serde::Deserialize;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
pub(super) enum Window {
    Rectangular,
    #[serde(rename = "Blackman-Harris")]
    BlackmanHarris,
    Hanning,
    Hamming,
    #[serde(rename = "Flat top")]
    FlatTop,
    Triangular,
}

impl Window {
    fn weight(self, fraction: f64) -> f64 {
        let t = TAU * fraction;
        match self {
            Self::Rectangular => 1.,
            Self::Hanning => 0.5 - 0.5 * t.cos(),
            Self::Hamming => 0.54 - 0.46 * t.cos(),
            Self::BlackmanHarris => {
                0.358_75 - 0.488_29 * t.cos() + 0.141_28 * (2. * t).cos()
                    - 0.011_68 * (3. * t).cos()
            }
            Self::FlatTop => {
                0.215_578_95 - 0.416_631_58 * t.cos() + 0.277_263_158 * (2. * t).cos()
                    - 0.083_578_947 * (3. * t).cos()
                    + 0.006_947_368 * (4. * t).cos()
            }
            Self::Triangular => 1. - (2. * fraction - 1.).abs(),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
pub(super) enum Filter {
    #[serde(rename = "Low-pass")]
    Low,
    #[serde(rename = "High-pass")]
    High,
    #[serde(rename = "Band-pass")]
    BandPass,
    #[serde(rename = "Band-stop")]
    BandStop,
}

#[derive(Clone, Copy, Default)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    fn phase(angle: f64) -> Self {
        let (im, re) = angle.sin_cos();
        Self { re, im }
    }

    fn times(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    const fn conjugate(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }
}

// In-place radix-2 transform. The inverse includes the 1/N normalization.
fn radix(data: &mut [Complex], inverse: bool) {
    let n = data.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            data.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let half = size / 2;
        for offset in 0..half {
            let twiddle =
                Complex::phase((if inverse { PI } else { -PI }) * offset as f64 / half as f64);
            for chunk in data.chunks_exact_mut(size) {
                let odd = chunk[offset + half].times(twiddle);
                let even = &mut chunk[offset];
                let difference = Complex {
                    re: even.re - odd.re,
                    im: even.im - odd.im,
                };
                even.re += odd.re;
                even.im += odd.im;
                chunk[offset + half] = difference;
            }
        }
        size *= 2;
    }
    if inverse {
        for sample in data {
            sample.re /= n as f64;
            sample.im /= n as f64;
        }
    }
}

// Bluestein preserves the DFT grid of arbitrary capture lengths (default 501).
fn transform(data: &mut [Complex]) {
    let n = data.len();
    if n.is_power_of_two() {
        radix(data, false);
        return;
    }
    let m = (2 * n - 1).next_power_of_two();
    let chirp = |i: usize| {
        // Use a wider product than wasm32 indices for long records.
        let phase = (i as f64 * i as f64) % (2. * n as f64);
        Complex::phase(PI * phase / n as f64)
    };
    let mut signal = vec![Complex::default(); m];
    let mut kernel = vec![Complex::default(); m];
    for (i, sample) in data.iter().enumerate() {
        kernel[i] = chirp(i);
        if i != 0 {
            kernel[m - i] = kernel[i];
        }
        signal[i] = sample.times(kernel[i].conjugate());
    }
    radix(&mut signal, false);
    radix(&mut kernel, false);
    for (sample, factor) in signal.iter_mut().zip(kernel) {
        *sample = sample.times(factor);
    }
    radix(&mut signal, true);
    for (i, sample) in data.iter_mut().enumerate() {
        *sample = signal[i].times(chirp(i).conjugate());
    }
}

fn validate(data: &[f64], dt: f64) -> Result<(), String> {
    if data.len() < 2 || !dt.is_finite() || dt <= 0. || !data.iter().all(|v| v.is_finite()) {
        return Err("A complete, uniformly sampled record is required".into());
    }
    Ok(())
}

pub(super) struct Spectrum {
    pub amplitudes: Vec<f64>,
    pub spacing: f64,
}

pub(super) fn spectrum(data: &[f64], dt: f64, window: Window) -> Result<Spectrum, String> {
    validate(data, dt)?;
    let n = data.len();
    if n < 10 && window != Window::Rectangular {
        return Err("Use at least ten samples for this window".into());
    }
    let mut gain = 0.;
    let mut bins: Vec<_> = data
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let weight = window.weight(i as f64 / n as f64);
            gain += weight;
            Complex {
                re: value * weight,
                im: 0.,
            }
        })
        .collect();
    transform(&mut bins);
    let amplitudes: Vec<_> = bins[..=n / 2]
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let factor = if i == 0 || 2 * i == n { 1. } else { 2. };
            value.re.hypot(value.im) / gain * factor
        })
        .collect();
    if !amplitudes.iter().all(|v| v.is_finite()) {
        return Err("Spectrum outside numerical range".into());
    }
    Ok(Spectrum {
        amplitudes,
        spacing: 1. / (dt * n as f64),
    })
}

pub(super) fn filtered(
    data: &[f64],
    dt: f64,
    filter: Filter,
    low: f64,
    high: f64,
) -> Result<Vec<f64>, String> {
    validate(data, dt)?;
    let limit = 0.5 / dt;
    if !(low > 0. && low < limit)
        || (matches!(filter, Filter::BandPass | Filter::BandStop) && !(high > low && high < limit))
    {
        let rounded = js_sys::Number::from(limit)
            .to_precision(6)
            .map_or_else(|_| limit.to_string(), String::from);
        let display = js_sys::Number::from(rounded.parse::<f64>().unwrap_or(limit))
            .to_string_with_radix(10)
            .map_or(rounded, String::from);
        return Err(format!("Use ordered positive cutoffs below {display} Hz"));
    }
    let n = data.len();
    let mut bins: Vec<_> = data.iter().map(|&re| Complex { re, im: 0. }).collect();
    transform(&mut bins);
    for (i, value) in bins.iter_mut().enumerate() {
        let hz = i.min(n - i) as f64 / (n as f64 * dt);
        let inside = (low..=high).contains(&hz);
        let pass = match filter {
            Filter::Low => hz <= low,
            Filter::High => hz >= low,
            Filter::BandPass => inside,
            Filter::BandStop => !inside,
        };
        *value = if pass {
            value.conjugate()
        } else {
            Complex::default()
        };
    }
    transform(&mut bins);
    Ok(bins.into_iter().map(|v| v.re / n as f64).collect())
}

// A peak needs a drop on both flanks. Keep only the lowest bin of a plateau.
pub(super) fn peaks(
    bins: &[f64],
    count: usize,
    threshold: f64,
    excursion: f64,
    frequency_order: bool,
) -> Vec<u32> {
    let mut peaks = Vec::new();
    let mut floor = f64::INFINITY;
    let mut top = 0;
    let mut climbing = true;
    for (i, &value) in bins.iter().enumerate() {
        if !climbing {
            floor = floor.min(value);
            if value <= floor || value - floor < excursion {
                continue;
            }
            climbing = true;
            top = i;
        }
        if value > bins[top] {
            top = i;
        }
        if value < bins[top] && bins[top] - value >= excursion {
            if top > 0 && bins[top] >= threshold && bins[top] - floor >= excursion {
                peaks.push(u32::try_from(top).unwrap_or_default());
            }
            climbing = false;
            floor = value;
        }
        floor = floor.min(value);
    }
    peaks.sort_by(|&a, &b| bins[b as usize].total_cmp(&bins[a as usize]));
    peaks.truncate(count);
    if frequency_order {
        peaks.sort_unstable();
    }
    peaks
}
