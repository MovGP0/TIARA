//! TINA 17 §9.15.9–11. The five-field SFAM has a DC offset on
//! the output. It is distinct from SPICE AM's envelope offset.

use super::{Error, TAU, read_source_values};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Analytic {
    Exponential {
        initial: f64,
        change: f64,
        delays: [f64; 2],
        taus: [f64; 2],
    },
    Modulated {
        offset: f64,
        amplitude: f64,
        carrier: f64,
        index: f64,
        modulation: f64,
        fm: bool,
    },
}

impl Analytic {
    pub(super) fn read(
        source: &str,
        clause: &str,
        word: &str,
        fields: &[&str],
    ) -> Result<Self, Error> {
        let invalid = |why: &str| Error::Unreadable(format!("{source}: invalid {clause} {why}"));
        if clause == "EXP" {
            let [initial, peak, start, rise, stop, fall] =
                read_source_values(clause, word, fields, 6)
                    .ok_or_else(|| invalid("levels, delays or time constants"))?;
            if start < 0.0 || stop < start || rise <= 0.0 || fall <= 0.0 {
                return Err(invalid("delays or time constants"));
            }
            let change = peak - initial;
            if !change.is_finite() {
                return Err(invalid("levels"));
            }
            return Ok(Self::Exponential {
                initial,
                change,
                delays: [start, stop],
                taus: [rise, fall],
            });
        }
        let [offset, amplitude, carrier, index, modulation] =
            read_source_values(clause, word, fields, 5).ok_or_else(|| invalid("parameters"))?;
        let fm = clause == "SFFM";
        let bound = if fm { 1.0 } else { 1.0 + index };
        if carrier <= 0.0
            || modulation <= 0.0
            || index < 0.0
            || !amplitude.abs().mul_add(bound, offset.abs()).is_finite()
            || !index.max(1.0).mul_add(modulation, carrier).is_finite()
        {
            return Err(invalid("frequency, index or level"));
        }
        Ok(Self::Modulated {
            offset,
            amplitude,
            carrier,
            index,
            modulation,
            fm,
        })
    }

    pub(super) fn at(self, time: f64) -> f64 {
        match self {
            Self::Exponential {
                initial,
                change,
                delays,
                taus,
            } => {
                let progress = |i: usize| (-((time - delays[i]).max(0.0) / taus[i])).exp_m1();
                change.mul_add(progress(1) - progress(0), initial)
            }
            Self::Modulated {
                offset,
                amplitude,
                carrier,
                index,
                modulation,
                fm,
            } => {
                let angle = |hz: f64| TAU * (hz * time).fract();
                let signal = angle(modulation).sin();
                let phase = angle(carrier);
                let normalized = if fm {
                    index.mul_add(signal, phase).sin()
                } else {
                    index.mul_add(signal, 1.0) * phase.sin()
                };
                amplitude.mul_add(normalized, offset)
            }
        }
    }

    pub(super) fn right_slope(self, time: f64) -> f64 {
        match self {
            Self::Exponential {
                change,
                delays,
                taus,
                ..
            } => {
                let rate = |i: usize| {
                    if time < delays[i] {
                        0.
                    } else {
                        (-(time - delays[i]) / taus[i]).exp() / taus[i]
                    }
                };
                change * (rate(0) - rate(1))
            }
            Self::Modulated {
                amplitude,
                carrier,
                index,
                modulation,
                fm,
                ..
            } => {
                let angle = |hz: f64| TAU * (hz * time).fract();
                let (signal, quadrature) = angle(modulation).sin_cos();
                let slope = TAU * modulation * quadrature;
                let phase = angle(carrier);
                let rate = TAU * carrier;
                if fm {
                    amplitude * index.mul_add(signal, phase).cos() * index.mul_add(slope, rate)
                } else {
                    amplitude
                        * (index * slope)
                            .mul_add(phase.sin(), index.mul_add(signal, 1.) * phase.cos() * rate)
                }
            }
        }
    }

    pub(super) fn next_breakpoint(self, time: f64) -> Option<f64> {
        match self {
            Self::Exponential { delays, .. } => delays.into_iter().find(|&delay| delay > time),
            Self::Modulated { .. } => None,
        }
    }

    pub(super) fn step_limit(self, time: f64) -> f64 {
        match self {
            Self::Exponential { delays, taus, .. } => delays
                .into_iter()
                .zip(taus)
                .filter(|(delay, tau)| time >= *delay && time - *delay < 32.0 * tau)
                .map(|(_, tau)| tau / 32.0)
                .fold(f64::INFINITY, f64::min),
            Self::Modulated {
                carrier,
                modulation,
                index,
                fm,
                ..
            } => {
                let ratio = if index == 0.0 {
                    0.0
                } else if fm {
                    index.max(1.0)
                } else {
                    1.0
                };
                ratio.mul_add(modulation, carrier).recip() / 32.0
            }
        }
    }
}
