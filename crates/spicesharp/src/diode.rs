//! Unit-area diode at nominal temperature. Based on the MIT `SpiceSharp` 3.2.3
//! Diodes/Temperature, Biasing and Dynamic behaviors. Voltages here are
//! measured across the junction, excluding the ohmic series drop.
use crate::Error;

// Use the upstream physical constants and default biasing parameters.
pub const VT: f64 = 1.380_622_6e-23 * 300.15 / 1.602_191_8e-19;
pub const GMIN: f64 = 1e-12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiodeModel {
    /// IS, amperes.
    pub saturation_current: f64,
    /// N, dimensionless.
    pub emission: f64,
    /// RS, ohms.
    pub resistance: f64,
    /// CJO, farads at zero bias.
    pub capacitance: f64,
    /// VJ, volts.
    pub potential: f64,
    /// M, dimensionless.
    pub grading: f64,
    /// TT, seconds.
    pub transit_time: f64,
    /// BV, positive reverse voltage in volts.
    pub breakdown: Option<f64>,
    /// IBV, amperes.
    pub breakdown_current: f64,
    /// KF, coefficient of the intrinsic current power spectrum KF |I|^AF / f.
    pub flicker_coefficient: f64,
    /// AF, positive current exponent for the flicker model.
    pub flicker_exponent: f64,
}

impl Default for DiodeModel {
    fn default() -> Self {
        Self {
            saturation_current: 1e-14,
            emission: 1.,
            resistance: 0.,
            capacitance: 0.,
            potential: 1.,
            grading: 0.5,
            transit_time: 0.,
            breakdown: None,
            breakdown_current: 1e-3,
            flicker_coefficient: 0.,
            flicker_exponent: 1.,
        }
    }
}

/// Static current and stored charge with their voltage derivatives, in SI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Junction {
    pub current: f64,
    pub conductance: f64,
    pub charge: f64,
    pub capacitance: f64,
}

impl DiodeModel {
    #[must_use]
    pub fn valid(&self) -> bool {
        let positive = |x: f64| x.is_finite() && x > 0.;
        [
            self.saturation_current,
            self.emission,
            self.emission * VT,
            self.potential,
            self.breakdown_current,
            self.flicker_exponent,
        ]
        .into_iter()
        .all(positive)
            && [
                self.resistance,
                self.capacitance,
                self.transit_time,
                self.flicker_coefficient,
            ]
            .into_iter()
            .all(|v| v >= 0. && v.is_finite())
            && (0.0..1.0).contains(&self.grading)
            && self.breakdown.is_none_or(positive)
    }

    // SpiceSharp uses VT here and N*VT in the current law.
    pub(super) fn knee(&self) -> Option<f64> {
        let bv = self.breakdown?;
        let ratio = self.breakdown_current / self.saturation_current;
        if ratio < bv / VT {
            return Some(bv);
        }
        let mut knee = VT.mul_add(-ratio.ln_1p(), bv);
        for _ in 0..25 {
            let next = VT.mul_add(-(ratio + 1. - knee / VT).ln(), bv);
            if (next - knee).abs() < 1e-14 {
                return Some(next);
            }
            knee = next;
        }
        Some(knee)
    }

    pub(super) fn transport(&self, v: f64) -> (f64, f64) {
        let scale = self.emission * VT;
        let saturation = self.saturation_current;
        if v >= -3. * scale {
            let x = v / scale;
            (saturation * x.exp_m1(), saturation * x.exp() / scale)
        } else if let Some(knee) = self.knee()
            && v < -knee
        {
            let reverse = saturation * (-(v + knee) / scale).exp();
            (-reverse, reverse / scale)
        } else {
            let tail = (3. * scale / (v * std::f64::consts::E)).powi(3);
            (-saturation * (1. + tail), 3. * saturation * tail / v)
        }
    }

    // Integrate the depletion capacitance up to FC=0.5 and continue with
    // its tangent there. The extension stays finite above the built-in potential.
    fn depletion(&self, v: f64) -> (f64, f64) {
        if self.capacitance == 0. {
            return (0., 0.);
        }
        let m = self.grading;
        let x = (v / self.potential).min(0.5);
        let log = (-x).ln_1p();
        let base = -self.potential * self.capacitance * ((1. - m) * log).exp_m1() / (1. - m);
        let c = self.capacitance * (-m * log).exp();
        let excess = (-0.5_f64).mul_add(self.potential, v).max(0.);
        let change = c * m * excess / self.potential;
        (
            (c + change).mul_add(excess, base),
            2.0_f64.mul_add(change, c),
        )
    }

    /// Evaluate the intrinsic diode at a specified junction voltage.
    ///
    /// # Errors
    /// Invalid model parameters and nonfinite responses are rejected.
    pub fn junction(&self, v: f64) -> Result<Junction, Error> {
        if !self.valid() {
            return Err(Error::InvalidValue("diode model".into()));
        }
        let (transport, slope) = self.transport(v);
        let (current, conductance) = (GMIN.mul_add(v, transport), slope + GMIN);
        let (q, c) = self.depletion(v);
        let charge = self.transit_time.mul_add(current, q);
        let capacitance = self.transit_time.mul_add(conductance, c);
        if ![v, current, conductance, charge, capacitance]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(Error::NonFinite);
        }
        Ok(Junction {
            current,
            conductance,
            charge,
            capacitance,
        })
    }

    /// Limit a Newton trial in the forward or reverse exponential region.
    #[must_use]
    pub fn limit(&self, previous: f64, trial: f64) -> f64 {
        let scale = VT * self.emission;
        let critical = scale
            * (scale / (std::f64::consts::SQRT_2 * self.saturation_current))
                .ln()
                .max(0.);
        let limit = |old: f64, new: f64| {
            if new <= critical || (new - old).abs() <= 2. * scale {
                return new;
            }
            if old > 0. && new > old {
                scale.mul_add(((new - old) / scale).ln_1p(), old)
            } else if old <= 0. {
                scale * (new / scale).ln_1p()
            } else {
                new
            }
        };
        if let Some(knee) = self.knee()
            && trial < -knee
        {
            -knee - limit(-knee - previous, -knee - trial)
        } else {
            limit(previous, trial)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn derivatives_match_finite_differences_in_each_region() -> Result<(), Error> {
        let model = DiodeModel {
            capacitance: 20e-12,
            transit_time: 1e-9,
            breakdown: Some(5.),
            ..DiodeModel::default()
        };
        for v in [-5., -1., -0.09, 0., 0.3, 0.5, 0.65, 0.8] {
            let state = model.junction(v)?;
            let h = 1e-6;
            let a = model.junction(v - h)?;
            let b = model.junction(v + h)?;
            for (slope, delta) in [
                (state.conductance, b.current - a.current),
                (state.capacitance, b.charge - a.charge),
            ] {
                assert!(
                    (slope - delta / (2. * h)).abs() < 1e-6 * slope.abs(),
                    "{v} {slope}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn limiting_keeps_extreme_trials_finite_without_changing_small_steps() {
        let model = DiodeModel {
            breakdown: Some(5.),
            ..DiodeModel::default()
        };
        for v in [-1e9, 1e9] {
            let step = model.limit(0., v);
            assert!(step.abs() < v.abs() && step.signum() == v.signum());
            assert!(model.junction(step).is_ok());
            assert!(model.junction(v).is_err());
        }
        assert!((model.limit(0.48, 0.49) - 0.49).abs() < 1e-14);
    }
}
