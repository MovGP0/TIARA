//! Gummel-Poon DC equations at the device temperature, following the MIT
//! `SpiceSharp` 3.2.3 Bipolars/Biasing and `ModelParameters` behaviors.
mod dynamics;
mod temperature;
use crate::{Error, diode::GMIN};
pub use dynamics::Binding;
pub use dynamics::{BipolarDynamics, BipolarSubstrate};
pub use temperature::{BipolarParameters, BipolarTemperature};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polarity {
    Npn,
    Pnp,
}

/// Unit-area transistor with an optional substrate. Optional Early voltages
/// and roll-off currents are disabled when absent.
///
/// Optional charge and delay parameters are supplied via
/// [`crate::Circuit::with_bipolar_dynamics`]. Bind a fourth terminal with
/// [`crate::Circuit::with_bipolar_substrate`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BipolarModel {
    /// Absolute temperature at which the model parameters apply.
    pub kelvin: f64,
    /// Parallel numerical conductance per intrinsic base junction in siemens.
    /// Defaults to 1 pS. Set to zero for a shunt-free device measurement.
    pub junction_shunt: f64,
    pub polarity: Polarity,
    /// IS in amperes.
    pub saturation_current: f64,
    /// KF for the equivalent device, and AF. Intrinsic base current
    /// power density is KF times |Ib|^AF / f. KF defaults to zero.
    pub flicker_coefficient: f64,
    pub flicker_exponent: f64,
    /// BF, BR.
    pub forward_beta: f64,
    pub reverse_beta: f64,
    /// NF, NR.
    pub forward_emission: f64,
    pub reverse_emission: f64,
    /// VAF, VAR in volts.
    pub forward_early: Option<f64>,
    pub reverse_early: Option<f64>,
    /// IKF, IKR in amperes.
    pub forward_knee: Option<f64>,
    pub reverse_knee: Option<f64>,
    /// ISE, ISC in amperes.
    pub emitter_leakage: f64,
    pub collector_leakage: f64,
    /// NE, NC.
    pub emitter_leak_emission: f64,
    pub collector_leak_emission: f64,
    /// RC, RE and RB in ohms (RB is measured at zero bias).
    pub collector_resistance: f64,
    pub emitter_resistance: f64,
    pub base_resistance: f64,
    /// RBM in ohms. Defaults to RB, leaving the base resistance constant.
    pub minimum_base_resistance: Option<f64>,
    /// IRB in amperes. Zero selects base-charge modulation.
    pub half_resistance_current: f64,
}
impl Default for BipolarModel {
    fn default() -> Self {
        Self {
            kelvin: 300.15,
            junction_shunt: GMIN,
            polarity: Polarity::Npn,
            saturation_current: 1e-16,
            flicker_coefficient: 0.,
            flicker_exponent: 1.,
            forward_beta: 100.,
            reverse_beta: 1.,
            forward_emission: 1.,
            reverse_emission: 1.,
            forward_early: None,
            reverse_early: None,
            forward_knee: None,
            reverse_knee: None,
            emitter_leakage: 0.,
            collector_leakage: 0.,
            emitter_leak_emission: 1.5,
            collector_leak_emission: 2.,
            collector_resistance: 0.,
            emitter_resistance: 0.,
            base_resistance: 0.,
            minimum_base_resistance: None,
            half_resistance_current: 0.,
        }
    }
}

/// A terminal current and its partials with respect to Vbe and Vbc.
#[derive(Clone, Copy)]
pub struct Terminal {
    pub current: f64,
    pub be: f64,
    pub bc: f64,
}

pub struct Evaluation {
    pub rows: [Terminal; 2],
    pub rb: f64,
    pub forward: f64,
    f: Junction,
    r: Junction,
    pub(super) charge: f64,
    dq: [f64; 2],
}

struct Junction {
    transport: f64,
    slope: f64,
    base: f64,
    base_slope: f64,
}

impl Evaluation {
    pub(super) fn physical_base_current(&self) -> f64 {
        self.f.base + self.r.base
    }
}

impl BipolarModel {
    /// Intrinsic collector and base currents in amperes at signed Vbe and Vce.
    /// Voltages exclude any series resistance. Currents enter the device.
    ///
    /// # Errors
    /// Rejects invalid model parameters and nonfinite responses.
    pub fn junction_currents(&self, vbe: f64, vce: f64) -> Result<[f64; 2], Error> {
        if !self.valid() || !vbe.is_finite() || !vce.is_finite() {
            return Err(Error::InvalidValue("bipolar model or bias".into()));
        }
        let sign = self.sign();
        let point = self.evaluate([sign * vbe, sign * (vbe - vce)], 1.)?;
        Ok(point.rows.map(|terminal| terminal.current))
    }

    /// Invert the intrinsic base-current equation for signed Vbe at fixed Vce.
    /// The two transport junctions must have a common emission factor.
    ///
    /// # Errors
    /// Rejects invalid parameters, extra base currents from leakage or shunts,
    /// unequal emission factors and bias points without a finite solution.
    pub fn intrinsic_base_voltage(&self, ib: f64, vce: f64) -> Result<f64, Error> {
        if !self.valid()
            || self.junction_shunt != 0.
            || self.emitter_leakage != 0.
            || self.collector_leakage != 0.
            || self.forward_emission.to_bits() != self.reverse_emission.to_bits()
            || !ib.is_finite()
            || !vce.is_finite()
        {
            return Err(Error::InvalidValue("bipolar base-current inversion".into()));
        }
        // In normalized polarity let x = exp(Vbe / s) - 1 and z = -Vce / s.
        // Ib / IS = x / BF + (x exp(z) + expm1(z)) / BR.
        let sign = self.sign();
        let scale = self.forward_emission * crate::thermal::voltage(self.kelvin);
        let z = -sign * vce / scale;
        let numerator = sign * ib / self.saturation_current - z.exp_m1() / self.reverse_beta;
        let denominator = self.forward_beta.recip() + z.exp() / self.reverse_beta;
        let voltage = sign * scale * (numerator / denominator).ln_1p();
        if voltage.is_finite() {
            Ok(voltage)
        } else {
            Err(Error::NonFinite)
        }
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        let vt = crate::thermal::voltage(self.kelvin);
        let positive = |x: f64| x.is_finite() && x > 0. && x.recip().is_finite();
        [
            self.saturation_current,
            self.forward_beta,
            self.reverse_beta,
            vt * self.forward_emission,
            vt * self.reverse_emission,
            vt * self.emitter_leak_emission,
            vt * self.collector_leak_emission,
        ]
        .into_iter()
        .all(positive)
            && [
                self.collector_resistance,
                self.emitter_resistance,
                self.base_resistance,
                self.minimum_base_resistance.unwrap_or_default(),
                self.half_resistance_current,
            ]
            .into_iter()
            .all(|x| x == 0. || positive(x))
            && self
                .minimum_base_resistance
                .is_none_or(|r| r <= self.base_resistance)
            && self.flicker_exponent.is_finite()
            && self.flicker_exponent > 0.
            && [
                self.junction_shunt,
                self.flicker_coefficient,
                self.emitter_leakage,
                self.collector_leakage,
            ]
            .into_iter()
            .all(|x| x >= 0. && x.is_finite())
            && [
                self.forward_early,
                self.reverse_early,
                self.forward_knee,
                self.reverse_knee,
            ]
            .into_iter()
            .flatten()
            .all(positive)
    }

    pub(super) const fn sign(&self) -> f64 {
        match self.polarity {
            Polarity::Npn => 1.,
            Polarity::Pnp => -1.,
        }
    }

    fn junction(
        &self,
        v: f64,
        emission: f64,
        beta: f64,
        leak: f64,
        leak_emission: f64,
    ) -> Junction {
        let vt = crate::thermal::voltage(self.kelvin);
        let thermal = vt * emission;
        // Each current has its own emission factor. Differentiate the same
        // exponential used for DC, including beyond the reverse-bias knee.
        let pair = |saturation: f64, scale: f64| {
            if saturation == 0. {
                (0., 0.)
            } else {
                let z = v / scale;
                (saturation * z.exp_m1(), saturation * z.exp() / scale)
            }
        };
        let (i, g) = pair(self.saturation_current, thermal);
        let (extra, extra_slope) = pair(leak, leak_emission * vt);
        // Only carrier currents enter high injection, diffusion storage,
        // spreading resistance and noise. Attach the shunts at the terminals.
        Junction {
            transport: i,
            slope: g,
            base: i / beta + extra,
            base_slope: g / beta + extra_slope,
        }
    }

    // The nonlinear solve updates the spreading resistance at each iterate.
    fn spreading_resistance(&self, charge: f64, ib: f64) -> Result<f64, Error> {
        let minimum = self.minimum_base_resistance.unwrap_or(self.base_resistance);
        let span = self.base_resistance - minimum;
        if span == 0. {
            return Ok(minimum);
        }
        let factor = if self.half_resistance_current == 0. {
            charge.recip()
        } else {
            let ratio = (ib / self.half_resistance_current).max(1e-9);
            let theta = (14.590_25_f64.mul_add(ratio, 1.).sqrt() - 1.) / 2.4317 / ratio.sqrt();
            let tangent = theta.tan();
            3. * (tangent - theta) / theta / tangent / tangent
        };
        let resistance = span.mul_add(factor, minimum);
        if resistance > 0. && resistance.is_finite() && resistance.recip().is_finite() {
            Ok(resistance)
        } else {
            Err(Error::NonFinite)
        }
    }

    /// Small-signal contribution of the operating current through a
    /// variable spreading resistance: -(Ib / Rb) dRb. Both polarity signs cancel.
    pub(super) fn spreading_feedback(&self, point: &Evaluation) -> [f64; 2] {
        let span =
            self.base_resistance - self.minimum_base_resistance.unwrap_or(self.base_resistance);
        if span == 0. {
            return [0.; 2];
        }
        let base = point.rows[1];
        let ib = self.sign() * base.current;
        let gain = -ib * span / point.rb;
        if self.half_resistance_current == 0. {
            return point.dq.map(|d| -gain * d / point.charge.powi(2));
        }
        // The full terminal current crosses RB, but only its physical
        // part controls the resistance and its derivatives.
        let physical = point.physical_base_current();
        let x = physical / self.half_resistance_current;
        if x <= 1e-9 {
            return [0.; 2];
        }
        let root = 14.590_25_f64.mul_add(x, 1.).sqrt();
        let angle = (root - 1.) / 2.4317 / x.sqrt();
        let tangent = angle.tan();
        let slope = if angle < 1e-3 {
            // F(angle) = 1 - 4 angle² / 15 + O(angle⁴).
            -8. * angle / 15.
        } else {
            let factor = (point.rb - self.minimum_base_resistance.unwrap_or_default()) / span;
            let rate = 2_f64.mul_add(tangent + tangent.recip(), angle.recip());
            (-factor).mul_add(rate, 3. / angle)
        };
        let derivative = gain * slope * angle / (2. * root * physical);
        [point.f.base_slope, point.r.base_slope].map(|d| derivative * d)
    }

    // Work in polarity-normalized voltages. The chain rule cancels the
    // polarity sign for both voltage derivatives of the physical currents.
    pub(super) fn evaluate(&self, [be, bc]: [f64; 2], scale: f64) -> Result<Evaluation, Error> {
        let f = self.junction(
            be,
            self.forward_emission,
            self.forward_beta,
            self.emitter_leakage,
            self.emitter_leak_emission,
        );
        let r = self.junction(
            bc,
            self.reverse_emission,
            self.reverse_beta,
            self.collector_leakage,
            self.collector_leak_emission,
        );
        let inv = |v: Option<f64>| v.map_or(0., f64::recip);
        let (va, vb) = (inv(self.forward_early), inv(self.reverse_early));
        let (ikf, ikr) = (inv(self.forward_knee), inv(self.reverse_knee));
        let early = (-va).mul_add(bc, (-vb).mul_add(be, 1.));
        let injection = ikf.mul_add(f.transport, ikr * r.transport);
        let arg = injection.mul_add(4., 1.);
        if early <= 0. || !early.is_finite() || !arg.is_finite() {
            return Err(Error::NonFinite);
        }
        let root = if arg > 0. { arg.sqrt() } else { 1. };
        let charge = 1_f64.midpoint(root) / early;
        let transport = scale.mul_add(f.transport, -r.transport) / charge;
        let dq = [
            vb.mul_add(charge, ikf * f.slope / root) / early,
            va.mul_add(charge, ikr * r.slope / root) / early,
        ];
        let shunt = self.junction_shunt;
        let collector = Terminal {
            current: self.sign() * (-shunt).mul_add(bc, transport - r.base),
            be: (-transport).mul_add(dq[0], scale * f.slope) / charge,
            bc: (-transport).mul_add(dq[1], -r.slope) / charge - r.base_slope - shunt,
        };
        let base = Terminal {
            current: self.sign() * shunt.mul_add(be + bc, f.base + r.base),
            be: f.base_slope + shunt,
            bc: r.base_slope + shunt,
        };
        let result = [collector, base];
        if !result
            .iter()
            .all(|t| t.current.is_finite() && t.be.is_finite() && t.bc.is_finite())
        {
            return Err(Error::NonFinite);
        }
        Ok(Evaluation {
            rows: result,
            rb: self.spreading_resistance(charge, f.base + r.base)?,
            forward: f.transport / charge,
            f,
            r,
            charge,
            dq,
        })
    }
}
