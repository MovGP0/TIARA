//! Semi-empirical Level 3 channel following MIT `SpiceSharp` 3.2.3
//! `Mosfets/Level3/Biasing.cs`. Differentiate the active current and
//! capacitance equations together for Newton, AC and transient analysis.
mod parameters;
use crate::{
    Error, Mos3Bias,
    mos_channel::{Value, surface},
    mos1::OperatingPoint,
    thermal,
};
pub use parameters::{Mos3Adjustment, Mos3Model};

impl Mos3Model {
    /// Evaluate the channel at physical intrinsic [VGS, VDS, VBS] in volts.
    /// Use [`crate::Point::mos_currents`] for the external terminal currents.
    ///
    /// # Errors
    /// Rejects invalid model parameters, voltages and nonfinite responses.
    pub fn channel_at(&self, bias: [f64; 3]) -> Result<Mos3Bias, Error> {
        if !self.valid() {
            return Err(Error::InvalidValue("MOS3 model".into()));
        }
        if !bias.into_iter().all(f64::is_finite) {
            return Err(Error::NonFinite);
        }
        let sign = self.common.sign();
        let (point, onset) = self.channel(bias.map(|v| sign * v));
        Mos3Bias::physical(&point, onset, sign)
    }

    pub(crate) fn evaluate(&self, bias: [f64; 3]) -> OperatingPoint {
        self.channel(bias).0
    }

    // Lateral depletion sharing. Use sqrt(1 + 2r)/(1 + r) to avoid
    // subtracting nearly equal squares when Wp is much larger than XJ.
    fn short_factor(&self, root: Value) -> Value {
        if self.xj == 0. || self.nsub == 0. {
            return Value::fixed(1.);
        }
        let ratio = self.alpha().sqrt() * root / self.xj;
        let edge = 0.063_135_3 + ratio * (0.801_329_2 - 0.011_107_77 * ratio);
        let projection = (1. + 2. * ratio).sqrt() / (1. + ratio);
        let loss = (self.xj * edge + self.common.ld) * projection - self.common.ld;
        1. - loss / self.common.length()
    }

    fn channel(&self, [gate, drain, body]: [f64; 3]) -> (OperatingPoint, f64) {
        let reverse = drain < 0.;
        let shift = drain.min(0.);
        let controls = [gate - shift, drain.abs(), body - shift];
        let [vg, vd, vb] = std::array::from_fn(|i| Value::input(controls[i], i));
        let m = &self.common;
        let root = surface(m.phi, vb).0;
        let potential = root * root;
        let gamma = m.gamma * self.short_factor(root);
        let narrow = self.narrow_factor();
        let bulk_charge = gamma * root + narrow * potential;
        let body_factor = 1. + narrow + 0.25 * gamma / root;
        let feedback = self.eta * 8.15e-22 / (m.oxide() * m.length().powi(3));
        let built_in = (-m.gamma).mul_add(m.phi.sqrt(), m.sign() * m.vto);
        let threshold = built_in - feedback * vd + bulk_charge;
        let swing = if self.nfs > 0. {
            let surface_states = thermal::Q * 1e4 * self.nfs / m.oxide();
            thermal::voltage(m.kelvin) * (1. + surface_states + 0.5 * bulk_charge / potential)
        } else {
            Value::default()
        };
        let onset = threshold + swing;
        let overdrive = vg - onset;
        let (current, pinch) = if body_factor.v <= 0. || (self.nfs > 0. && swing.v <= 0.) {
            (Value::fixed(f64::NAN), Value::default())
        } else if self.nfs == 0. && overdrive.v <= 0. {
            (Value::default(), Value::default())
        } else {
            // In weak inversion continue the current at onset exponentially.
            // The mobility and pinch-off calculation still sees the full swing.
            let weak = overdrive.v < 0.;
            let drive = if weak { swing } else { vg - threshold };
            let (strong, pinch) = self.conducting(vd, drive, body_factor);
            let current = if weak {
                strong * (overdrive / swing).exp()
            } else {
                strong
            };
            (current, pinch)
        };
        (
            OperatingPoint {
                reverse,
                controls,
                current: current.v,
                gains: current.d,
                overdrive: overdrive.v,
                overdrive_slopes: overdrive.d,
                pinch_off: pinch.v,
                pinch_slopes: pinch.d,
            },
            onset.v,
        )
    }

    fn conducting(&self, drain: Value, drive: Value, body_factor: Value) -> (Value, Value) {
        let m = &self.common;
        let reduction = 1. + self.theta * drive;
        if reduction.v <= 0. {
            return (Value::fixed(f64::NAN), Value::default());
        }
        let long = drive / body_factor;
        let (pinch, inverse_limit) = if self.vmax > 0. {
            let limit = m.length() * self.vmax / (m.mobility * 1e-4) * reduction;
            // Rationalize long + limit - hypot(long, limit) near cutoff.
            let root = (long * long + limit * limit).sqrt();
            (2. * long * limit / (long + limit + root), 1. / limit)
        } else {
            (long, Value::default())
        };
        let end = if drain.v <= pinch.v { drain } else { pinch };
        let velocity = 1. / (1. + end * inverse_limit);
        let charge = (drive - 0.5 * body_factor * end) * end;
        let current = m.beta() * charge * velocity / reduction;
        let loss = self.shortening(drain, pinch, current, velocity, inverse_limit);
        // Beyond half the effective length the punch-through continuation
        // gives Leff/(Leff - loss') = 4 loss/Leff without cancellation.
        let fraction = loss / m.length();
        let gain = if fraction.v > 0.5 {
            4. * fraction
        } else {
            1. / (1. - fraction)
        };
        (current * gain, pinch)
    }

    fn shortening(
        &self,
        drain: Value,
        pinch: Value,
        current: Value,
        velocity: Value,
        inverse_limit: Value,
    ) -> Value {
        let alpha = self.alpha();
        if alpha == 0. || self.kappa == 0. {
            return Value::default();
        }
        let scale = self.kappa * alpha;
        let smooth = self.ngspice && !self.bad_mos && self.vmax == 0.;
        if drain.v <= pinch.v {
            if smooth && pinch.v > 0. {
                let ratio = drain / pinch;
                let square = ratio * ratio;
                return (scale * pinch / 8.).sqrt() * square * square;
            }
            return Value::default();
        }
        let excess = drain - pinch;
        if self.vmax == 0. {
            let drop = if smooth { excess + pinch / 8. } else { excess };
            return (scale * drop).sqrt();
        }
        // The saturation field limits channel shortening at high velocity.
        let conductance = current * (1. - velocity) * inverse_limit;
        let bounded = if conductance.v < 1e-12 {
            Value::fixed(1e-12)
        } else {
            conductance
        };
        let factor = if self.bad_mos { 1. } else { self.kappa };
        let distance = 0.5 * alpha * factor * current / (self.common.length() * bounded);
        let square = scale * excess;
        square / ((distance * distance + square).sqrt() + distance)
    }
}
