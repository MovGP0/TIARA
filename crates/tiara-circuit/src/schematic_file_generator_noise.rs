//! Mode-11 values and the recovered piecewise-linear white-noise table.

use super::{GeneratorSignal, GeneratorSignalKind, numeric_value};

const MAX_INTERVALS: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SavedNoise {
    mode: u8,
    smoothing: u8,
    rms: [u8; 8],
    bandwidth: [u8; 8],
}

impl SavedNoise {
    pub(super) fn read(body: &[u8]) -> Option<(Self, &[u8])> {
        // FUN_01cf5c20 reads two flag bytes and two binary64 values in this order.
        let (fields, tail) = body.split_at_checked(18)?;
        Some((
            Self {
                mode: fields[0],
                smoothing: fields[1],
                rms: fields[2..10].try_into().ok()?,
                bandwidth: fields[10..18].try_into().ok()?,
            },
            tail,
        ))
    }

    pub(super) fn editable(self) -> GeneratorSignal {
        GeneratorSignal {
            kind: GeneratorSignalKind::Noise,
            values: vec![
                self.mode.to_string(),
                self.smoothing.to_string(),
                f64::from_le_bytes(self.rms).to_string(),
                f64::from_le_bytes(self.bandwidth).to_string(),
            ],
        }
    }

    pub(super) fn waveform(self) -> Result<NoiseWaveform, String> {
        if self.mode != 0 {
            return Err(format!(
                "its native noise mode {} is unsupported",
                self.mode
            ));
        }
        let smoothing = match self.smoothing {
            0 => false,
            1 => true,
            _ => {
                return Err(format!(
                    "its native noise smoothing flag {} is unsupported",
                    self.smoothing
                ));
            }
        };
        let rms = f64::from_le_bytes(self.rms);
        if !rms.is_finite() || rms < 0.0 {
            return Err("its noise RMS level must be finite and nonnegative".into());
        }
        let bandwidth = f64::from_le_bytes(self.bandwidth);
        let interval = 3.2 / (std::f64::consts::TAU * bandwidth);
        if !interval.is_finite() || interval <= 0.0 {
            return Err(
                "its noise bandwidth must be positive with a finite sample interval".into(),
            );
        }
        Ok(NoiseWaveform {
            rms,
            interval,
            smoothing,
        })
    }
}

pub(super) fn write(values: &[String]) -> Result<Vec<u8>, String> {
    let [mode, smoothing, rms, bandwidth] = values else {
        return Err("A native noise signal needs four fields.".into());
    };
    if mode != "0" {
        return Err("Select White noise for the native noise mode.".into());
    }
    let smoothing = match smoothing.as_str() {
        "0" => 0,
        "1" => 1,
        _ => return Err("Choose a valid noise smoothing flag.".into()),
    };
    let rms = numeric_value(rms).ok_or("Enter a finite noise RMS level.")?;
    let bandwidth = numeric_value(bandwidth).ok_or("Enter a finite noise bandwidth.")?;
    let mut bytes = vec![GeneratorSignalKind::Noise as u8, 0, smoothing];
    bytes.extend(rms.to_le_bytes());
    bytes.extend(bandwidth.to_le_bytes());
    Ok(bytes)
}

#[derive(Debug, Clone, Copy)]
pub struct NoiseWaveform {
    rms: f64,
    interval: f64,
    smoothing: bool,
}

impl NoiseWaveform {
    pub(crate) fn preview_window(self) -> [f64; 2] {
        [0.0, 128.0 * self.interval]
    }

    pub(crate) fn transient_clause(self, dc: f64, stop: f64, seed: u32) -> Result<String, String> {
        if self.rms == 0.0 {
            return crate::spice_netlist::waveform_clause("PWL", [(0.0, 0.0)], dc, None);
        }
        if self.smoothing {
            return Err("its native noise smoothing filter is not supported".into());
        }
        let levels = self.levels(stop, seed);
        let intervals = u32::try_from(levels.len() - 1).map_err(|why| why.to_string())?;
        let last = f64::from(intervals) * self.interval;
        // FUN_016dc6c0 wraps after the last stored knot.
        let repeat = (intervals > 0 && stop > last).then_some(0.0);
        let points = (0_u32..)
            .zip(levels)
            .map(|(index, level)| (f64::from(index) * self.interval, level));
        crate::spice_netlist::waveform_clause("PWL", points, dc, repeat)
            .map_err(|why| format!("noise signal: {why}"))
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The native interval count truncates a float limited to a nonnegative u32 range."
    )]
    fn levels(self, stop: f64, seed: u32) -> Vec<f64> {
        // FUN_016d7180 includes (0, 0) in the statistics but never resizes that first level.
        let intervals = (stop / self.interval).clamp(0.0, f64::from(MAX_INTERVALS)) as u32;
        let mut state = seed;
        let mut levels = Vec::with_capacity(intervals as usize + 1);
        levels.push(0.0);
        levels.extend((0..intervals).map(|_| {
            // FUN_00409e60 is the recovered Delphi 32-bit recurrence.
            state = state.wrapping_mul(0x0808_8405).wrapping_add(1);
            f64::from(state)
        }));
        let count = f64::from(intervals + 1);
        let mean = levels.iter().sum::<f64>() / count;
        let variance = levels
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / count;
        let deviation = variance.sqrt();
        if deviation > 0.0 {
            for value in &mut levels[1..] {
                *value = self.rms * ((*value - mean) / deviation);
            }
        }
        levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_seeded_noise_keeps_the_native_zero_start_and_interval() {
        let bandwidth = 5000.0;
        let rms = 2.0;
        let record = SavedNoise {
            mode: 0,
            smoothing: 0,
            rms: 2.0_f64.to_le_bytes(),
            bandwidth: 5000.0_f64.to_le_bytes(),
        };
        let noise = record.waveform().unwrap();
        let interval = 3.2 / (2.0 * std::f64::consts::PI * bandwidth);
        assert!(interval.mul_add(-128.0, noise.preview_window()[1]).abs() < 1e-15);

        // The first four unsigned outputs follow the 32-bit Delphi recurrence from zero.
        let raw = [0.0, 1.0, 134_775_814.0, 3_698_175_007.0, 870_078_620.0];
        let mean = raw.iter().sum::<f64>() / 5.0;
        let mean_square = raw.iter().map(|value| value * value).sum::<f64>() / 5.0;
        let deviation = f64::mul_add(mean, -mean, mean_square).sqrt();
        let points = noise.levels(4.5 * interval, 0);
        assert_eq!(points.len(), raw.len());
        assert_eq!(points[0].to_bits(), 0.0_f64.to_bits());
        for (&level, value) in points[1..].iter().zip(&raw[1..]) {
            assert!((level - rms * (value - mean) / deviation).abs() < 1e-14);
        }
        assert!(
            noise
                .transient_clause(0.0, 4.5 * interval, 0)
                .unwrap()
                .ends_with(" R=0e0")
        );
    }

    #[test]
    fn long_white_noise_table_keeps_rms_and_caps_intervals_like_tina() {
        let noise = NoiseWaveform {
            rms: 2.0,
            interval: 1.0 / 1024.0,
            smoothing: false,
        };
        let points = noise.levels(2000.0, 42);
        assert_eq!(points.len(), 1_000_001);
        let rms = (points.iter().map(|value| value * value).sum::<f64>() / 1_000_001.0).sqrt();
        assert!((rms - 2.0).abs() < 1e-5, "{rms}");
    }

    #[test]
    fn noise_refuses_unrecovered_parameters_by_name() {
        let settings = SavedNoise {
            mode: 0,
            smoothing: 1,
            rms: 1.0_f64.to_le_bytes(),
            bandwidth: 1000.0_f64.to_le_bytes(),
        };
        assert!(
            settings
                .waveform()
                .unwrap()
                .transient_clause(0.0, 0.1, 0)
                .unwrap_err()
                .contains("smoothing filter")
        );
        let unknown = SavedNoise {
            mode: 7,
            ..settings
        };
        assert!(unknown.waveform().unwrap_err().contains("noise mode 7"));
        let negative = SavedNoise {
            rms: (-1.0_f64).to_le_bytes(),
            ..settings
        };
        assert!(negative.waveform().unwrap_err().contains("RMS level"));
        let zero = SavedNoise {
            bandwidth: 0.0_f64.to_le_bytes(),
            ..settings
        };
        assert!(zero.waveform().unwrap_err().contains("bandwidth"));
    }
}
