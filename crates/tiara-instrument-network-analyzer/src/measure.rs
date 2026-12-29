use super::{Complex64, Parameter, Point, Settings};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Matching {
    pub swr: Option<f64>,
    pub impedance: Option<[f64; 2]>,
    pub admittance: Option<[f64; 2]>,
}

impl Parameter {
    pub(super) const fn reflection(self) -> bool {
        matches!(self, Self::S11 | Self::S22)
    }
}

impl Matching {
    fn new(gamma: Complex64, z0: f64) -> Self {
        const EPS: f64 = 64. * f64::EPSILON;
        let rho = gamma.norm();
        let ratio = |n: Complex64, d: Complex64| {
            if d.norm() <= EPS {
                return None;
            }
            let value = n / d;
            value.norm().is_finite().then_some([value.re, value.im])
        };
        let plus = 1. + gamma;
        let minus = 1. - gamma;
        Self {
            swr: if rho < 1. - EPS {
                Some((1. + rho) / (1. - rho))
            } else {
                None
            },
            impedance: ratio(plus * z0, minus),
            admittance: ratio(minus / z0, plus),
        }
    }
}

impl Point {
    pub(super) fn new(
        frequency_hz: f64,
        value: Complex64,
        band: usize,
        settings: &Settings,
    ) -> Result<Self, String> {
        let magnitude = value.norm();
        if !magnitude.is_finite() {
            return Err("Non-finite network response".into());
        }
        Ok(Self {
            frequency_hz,
            real: value.re,
            imaginary: value.im,
            magnitude,
            band,
            db: (magnitude > 0.).then(|| 20. * magnitude.log10()),
            phase_degrees: (magnitude > 0.).then(|| value.arg().to_degrees()),
            unwrapped_degrees: None,
            delay_seconds: None,
            aperture_hz: None,
            matching: settings
                .parameter
                .reflection()
                .then(|| Matching::new(value, settings.reference_ohms)),
        })
    }
}

/// Work within contiguous runs only. At a band edge shift the aperture
/// inward. A null has no phase, so it also breaks the delay calculation.
pub fn derive(mut points: &mut [Point], aperture: usize) {
    while let Some(first) = points.first() {
        let band = first.band;
        if first.phase_degrees.is_none() {
            points = &mut points[1..];
            continue;
        }
        let count = points
            .iter()
            .take_while(|p| p.band == band && p.phase_degrees.is_some())
            .count();
        let (run, next) = points.split_at_mut(count);
        continuous(run, aperture.min(count));
        points = next;
    }
}

fn continuous(points: &mut [Point], width: usize) {
    let mut previous = None;
    let mut offset = 0.;
    for point in points.iter_mut() {
        let Some(angle) = point.phase_degrees else {
            return;
        };
        if let Some(last) = previous {
            if angle - last > 180. {
                offset -= 360.;
            }
            if angle - last < -180. {
                offset += 360.;
            }
        }
        point.unwrapped_degrees = Some(angle + offset);
        point.delay_seconds = None;
        point.aperture_hz = None;
        previous = Some(angle);
    }
    if width < 2 {
        return;
    }
    for i in 0..points.len() {
        let lo = i.saturating_sub((width - 1) / 2).min(points.len() - width);
        let hi = lo + width - 1;
        let span = points[hi].frequency_hz - points[lo].frequency_hz;
        if let (Some(a), Some(b)) = (points[lo].unwrapped_degrees, points[hi].unwrapped_degrees) {
            let delay = (a - b) / (360. * span);
            points[i].delay_seconds = delay.is_finite().then_some(delay);
            points[i].aperture_hz = Some(span);
        }
    }
}
