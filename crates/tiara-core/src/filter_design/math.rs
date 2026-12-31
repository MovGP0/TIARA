//! Doubly terminated insertion-loss filters. A series-first low-pass prototype
//! and its shunt-first dual use the same normalized element coefficients.
//! See M. Steer, Microwave and RF Design IV, §2.7.

use super::Spec;
use crate::filter_report::{Approximation, Realisation, Selectivity};
use std::f64::consts::{LN_10, PI, TAU};

mod ladder;
mod prototype;
mod sections;
mod transmission;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug)]
pub(super) enum Elements {
    L(f64),
    C(f64),
    Series { l: f64, c: f64 },
    Parallel { l: f64, c: f64 },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Branch {
    pub series: bool,
    pub elements: Elements,
}

#[derive(Debug)]
pub(super) struct Design {
    pub order: u32,
    pub ladder: Vec<Branch>,
    pub load: f64,
    pub drive: f64,
    transform: Transform,
    poles: Vec<(f64, f64)>,
    zeros: Vec<f64>,
    dc_db: f64,
}

impl Design {
    /// Evaluate the ideal transfer from its poles, independently of the
    /// ladder. Add individual gains in dB to avoid products overflowing.
    pub(super) fn response(&self, hz: f64) -> (f64, f64) {
        let x = self.transform.normalized(hz);
        if !x.is_finite() {
            return (-600., 0.);
        }
        let mut gain = self.dc_db;
        let mut angle = 0.;
        for &zero in &self.zeros {
            // Conjugate zeros give the real factor 1 - (x/z)^2.
            let ratio = x.abs() / zero;
            if (ratio - 1.).abs() <= 16. * f64::EPSILON {
                return (-600., 0.);
            }
            let factor = (-ratio).mul_add(ratio, 1.);
            gain = 20_f64.mul_add(factor.abs().log10(), gain);
            if factor < 0. {
                angle += PI;
            }
        }
        for &(decay, offset) in &self.poles {
            gain = 20_f64.mul_add(
                (decay.hypot(offset) / decay.hypot(x - offset)).log10(),
                gain,
            );
            angle -= (x - offset).atan2(decay);
        }
        (
            gain.max(-600.),
            (angle + PI).rem_euclid(TAU).to_degrees() - 180.,
        )
    }
}

#[derive(Clone, Copy, Debug)]
enum Transform {
    Low(f64),
    High(f64),
    Band { low: f64, high: f64, reject: bool },
}

impl Transform {
    /// Map both pass edges to unit magnitude. The stop edge closest to
    /// the passband in these coordinates determines the prototype order.
    fn from_spec(spec: &Spec) -> Result<(Self, f64), String> {
        let (transform, left, right) = match (spec.selectivity, spec.edges.as_slice()) {
            (Selectivity::Lowpass, &[pass, stop]) => (Self::Low(pass), stop, stop),
            (Selectivity::Highpass, &[stop, pass]) => (Self::High(pass), stop, stop),
            (Selectivity::Bandpass, &[a, low, high, b]) => (
                Self::Band {
                    low,
                    high,
                    reject: false,
                },
                a,
                b,
            ),
            (Selectivity::Bandstop, &[low, a, b, high]) => (
                Self::Band {
                    low,
                    high,
                    reject: true,
                },
                a,
                b,
            ),
            _ => {
                return Err(
                    "Supply two edge frequencies for low/high pass or four for a band filter."
                        .into(),
                );
            }
        };
        let ratio = transform
            .normalized(left)
            .abs()
            .min(transform.normalized(right).abs());
        if ratio <= 1. {
            return Err("Edge frequencies are too close to resolve a transition.".into());
        }
        Ok((transform, ratio))
    }

    fn normalized(self, hz: f64) -> f64 {
        match self {
            Self::Low(pass) => hz / pass,
            Self::High(pass) => -pass / hz,
            Self::Band { low, high, reject } => {
                // Factor the numerator so the notch stays exactly at the
                // plotted geometric center, even when it is irrational.
                let center = (low * high).sqrt();
                let x = (hz - center) * (1. + center / hz) / (high - low);
                if reject { -x.recip() } else { x }
            }
        }
    }

    /// The low-pass prototype presents j·x·g·R in series or j·x·g/R
    /// in shunt. Substituting x for the desired band gives these LC pairs.
    fn branch(self, series: bool, g: f64, r: f64) -> Branch {
        let elements = match self {
            Self::Low(pass) if series => Elements::L(g * r / (TAU * pass)),
            Self::Low(pass) => Elements::C(g / (r * TAU * pass)),
            Self::High(pass) if series => Elements::C(1. / (g * r * TAU * pass)),
            Self::High(pass) => Elements::L(r / (g * TAU * pass)),
            Self::Band { low, high, reject } => {
                let width = TAU * (high - low);
                let omega_sq = TAU * TAU * low * high;
                let scale = if series { g * r } else { r / g };
                let l = if series == reject {
                    width * scale / omega_sq
                } else {
                    scale / width
                };
                let c = 1. / (omega_sq * l);
                if series == reject {
                    Elements::Parallel { l, c }
                } else {
                    Elements::Series { l, c }
                }
            }
        };
        Branch { series, elements }
    }
}

pub(super) fn validate(spec: &Spec) -> Result<(), String> {
    const HZ: std::ops::RangeInclusive<f64> = 1e-3..=1e10;
    if (spec.pass_db2.is_some() && spec.selectivity != Selectivity::Bandstop)
        || (spec.stop_db2.is_some()
            && matches!(
                spec.selectivity,
                Selectivity::Lowpass | Selectivity::Highpass
            ))
    {
        return Err("The selected filter has no second band for that limit.".into());
    }
    let pass = [spec.pass_db, spec.pass_db2.unwrap_or(spec.pass_db)];
    let stop = [spec.stop_db, spec.stop_db2.unwrap_or(spec.stop_db)];
    if !pass
        .into_iter()
        .all(|p| p > 0. && stop.into_iter().all(|s| p < s && s <= 300.))
    {
        return Err(
            "Pass attenuation must be positive and below stop attenuation (maximum 300 dB).".into(),
        );
    }
    if spec.edges.iter().any(|hz| !HZ.contains(hz))
        || !spec.edges.windows(2).all(|pair| pair[0] < pair[1])
    {
        return Err("Edge frequencies must increase strictly from 1 mHz to 10 GHz.".into());
    }
    let sweep = spec.start_hz..=spec.stop_hz;
    if !HZ.contains(&spec.start_hz)
        || !HZ.contains(&spec.stop_hz)
        || spec.start_hz >= spec.stop_hz
        || spec.edges.iter().any(|hz| !sweep.contains(hz))
    {
        return Err(
            "Response start and stop must increase within 1 mHz to 10 GHz and include every edge."
                .into(),
        );
    }
    if !(1.0..=1e7).contains(&spec.resistance) {
        return Err("Source resistance must be between 1 Ω and 10 MΩ.".into());
    }
    if spec.realisation == Realisation::Active && !(1e-12..=1e-3).contains(&spec.capacitance) {
        return Err("Active capacitance must be between 1 pF and 1 mF.".into());
    }
    Ok(())
}

fn ripple(db: f64) -> f64 {
    (db * (LN_10 / 10.)).exp_m1().sqrt()
}

pub(super) fn calculate(spec: &Spec) -> Result<Design, String> {
    validate(spec)?;
    // The prototype has one ripple and one rejection target. Meet both
    // bands without overwriting the independent limits in the editor/file.
    if spec.pass_db2.is_some() || spec.stop_db2.is_some() {
        let mut common = spec.clone();
        common.pass_db = spec
            .pass_db
            .min(common.pass_db2.take().unwrap_or(spec.pass_db));
        common.stop_db = spec
            .stop_db
            .max(common.stop_db2.take().unwrap_or(spec.stop_db));
        return calculate_common(&common);
    }
    calculate_common(spec)
}

fn calculate_common(spec: &Spec) -> Result<Design, String> {
    let (transform, ratio) = Transform::from_spec(spec)?;
    let eps = ripple(spec.pass_db);
    let loss = ripple(spec.stop_db) / eps;
    let chebyshev = match spec.approximation {
        Approximation::Butterworth => false,
        Approximation::Chebyshev => true,
        Approximation::Elliptic | Approximation::InverseChebyshev => {
            return transmission::synthesize(spec, transform, ratio);
        }
    };
    let required = if chebyshev {
        loss.acosh() / ratio.acosh()
    } else {
        loss.log(ratio)
    };
    let order = (1_u32..=10).find(|&n| required <= f64::from(n) + 1e-12)
        .ok_or("The required prototype order exceeds 10. Widen the transition or reduce stop attenuation.")?;
    let n = f64::from(order);
    let beta = eps.recip().asinh() / n;
    let gamma = beta.sinh();
    let radius = eps.powf(-n.recip());

    let mut ladder = Vec::new();
    let mut poles = Vec::new();
    // At each pole angle construct the corresponding normalized ladder
    // coefficient. Butterworth uses a scaled circle, Chebyshev an ellipse.
    let mut previous_g = 0.;
    let mut previous_sine = 0.;
    for k in 0..order {
        let angle = PI * f64::from(k) / n;
        let (sine, cosine) = (angle + PI / (2. * n)).sin_cos();
        let g = if chebyshev {
            poles.push((gamma * sine, beta.cosh() * cosine));
            if k == 0 {
                2. * sine / gamma
            } else {
                let b = gamma.mul_add(gamma, angle.sin().powi(2));
                4. * previous_sine * sine / (b * previous_g)
            }
        } else {
            poles.push((radius * sine, radius * cosine));
            2. * sine / radius
        };
        let series = spec.series_first == k.is_multiple_of(2);
        ladder.push(transform.branch(series, g, spec.resistance));
        previous_g = g;
        previous_sine = sine;
    }

    // Only even Chebyshev prototypes have a DC dip. It comes from
    // mismatched terminations, with reciprocal ratios for the two duals.
    let mismatch = chebyshev && order.is_multiple_of(2);
    let ratio = if mismatch { eps + eps.hypot(1.) } else { 1. };
    let turns = if spec.series_first {
        ratio
    } else {
        ratio.recip()
    };
    Ok(Design {
        order: if matches!(transform, Transform::Band { .. }) {
            2 * order
        } else {
            order
        },
        ladder,
        load: spec.resistance * turns.powi(2),
        drive: 2. / turns,
        transform,
        poles,
        zeros: Vec::new(),
        dc_db: if mismatch { -spec.pass_db } else { 0. },
    })
}
