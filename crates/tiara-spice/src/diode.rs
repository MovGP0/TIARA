//! Unit-area diode. Voltages exclude the ohmic series drop.
use crate::Error;
mod temperature;
pub use temperature::DiodeTemperature;

/// Default numerical conductance in siemens across each intrinsic junction.
pub const GMIN: f64 = 1e-12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiodeModel {
    /// Temperature at which these parameters apply, in kelvin.
    pub kelvin: f64,
    /// Parallel numerical conductance per intrinsic diode junction in siemens.
    /// Defaults to 1 pS. Set to zero for a shunt-free device measurement.
    pub junction_shunt: f64,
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
            kelvin: 300.15,
            junction_shunt: GMIN,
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
    /// Whether depletion or carrier transit requires an accepted junction voltage at a step.
    #[must_use]
    pub const fn stores_charge(&self) -> bool {
        self.capacitance > 0. || self.transit_time > 0.
    }

    pub(crate) const fn thermal_voltage(&self) -> f64 {
        crate::thermal::voltage(self.kelvin)
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        let positive = |x: f64| x.is_finite() && x > 0.;
        [
            self.saturation_current,
            self.emission,
            self.emission * self.thermal_voltage(),
            self.potential,
            self.breakdown_current,
            self.flicker_exponent,
        ]
        .into_iter()
        .all(positive)
            && [
                self.junction_shunt,
                self.resistance,
                self.capacitance,
                self.transit_time,
                self.flicker_coefficient,
            ]
            .into_iter()
            .all(|v| v >= 0. && v.is_finite())
            && (0.0..1.0).contains(&self.grading)
            && self
                .breakdown
                .is_none_or(|bv| positive(bv) && self.knee().is_some())
    }

    // Match -IBV exactly at -BV, excluding the numerical shunt. At the
    // crossover, z = exp(-knee / scale) satisfies
    // z(1-z) = IBV/IS * exp(-BV / scale). Take the high-voltage root.
    // Refuse inconsistent BV/IBV pairs instead of silently changing IBV.
    pub(super) fn knee(&self) -> Option<f64> {
        let bv = self.breakdown?;
        let scale = self.emission * self.thermal_voltage();
        let log_ratio = self.breakdown_current.ln() - self.saturation_current.ln();
        let product = (log_ratio - bv / scale).exp();
        let leakage = f64::midpoint(1., (-4_f64).mul_add(product, 1.).sqrt());
        let knee = scale.mul_add(leakage.ln() - log_ratio, bv);
        (knee > 0. && knee <= bv).then_some(knee)
    }

    pub(super) fn transport(&self, v: f64) -> (f64, f64) {
        let scale = self.emission * self.thermal_voltage();
        let saturation = self.saturation_current;
        if let Some(bv) = self.breakdown
            && v < 0.
            && self.knee().is_some_and(|knee| v <= -knee)
        {
            let reverse = self.breakdown_current * (-(v + bv) / scale).exp();
            (-reverse, reverse / scale)
        } else {
            // The diffusion current approaches -IS without a polynomial
            // continuation. Evaluate the slope directly even if exp_m1
            // already rounds to -1 under strong reverse bias.
            let x = v / scale;
            (saturation * x.exp_m1(), saturation * x.exp() / scale)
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
        let (current, conductance) = (
            self.junction_shunt.mul_add(v, transport),
            slope + self.junction_shunt,
        );
        let (q, c) = self.depletion(v);
        // The parallel Newton shunt conducts but stores no carriers.
        let charge = self.transit_time.mul_add(transport, q);
        let capacitance = self.transit_time.mul_add(slope, c);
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
        let scale = self.thermal_voltage() * self.emission;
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
