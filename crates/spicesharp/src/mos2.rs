//! Grove–Frohman channel with the short-channel, weak inversion and
//! velocity corrections in MIT `SpiceSharp` 3.2.3 `Mosfets/Level2/Biasing.cs`.
//! Derive the slopes from the same corrected current that is stamped.
mod parameters;
mod slopes;
use crate::{Error, mos1::OperatingPoint, thermal};
pub use parameters::{Mos2Model, Mos2Process};
use slopes::Value;

/// Intrinsic Level 2 channel observables. The drain current and its
/// derivatives exclude junction leakage and displacement currents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mos2Bias {
    /// True if the drawn drain acts as the conducting source.
    pub reverse: bool,
    /// Signed current entering the drawn drain, in amperes.
    pub current: f64,
    /// Derivatives of drain current with respect to the drawn gate,
    /// drain and bulk voltages at fixed source, in siemens.
    pub gm: f64,
    pub gds: f64,
    pub gmb: f64,
    /// Signed gate voltage at onset, relative to the conducting source.
    pub von: f64,
    /// Signed drain voltage at pinch-off, relative to the conducting source.
    pub vdsat: f64,
}

// The depletion approximation is continued rationally through forward bias.
// Return the root and its partial derivative with respect to body voltage.
// NFS uses this derivative in the subthreshold swing itself.
fn surface(phi: f64, bias: Value) -> (Value, Value) {
    if bias.v <= 0. {
        let root = (phi - bias).sqrt();
        (root, -0.5 / root)
    } else {
        let root = phi.sqrt() / (1. + bias * (0.5 / phi));
        (root, root * root * (-0.5 / (phi * phi.sqrt())))
    }
}

struct Channel {
    phi: f64,
    body: Value,
    source_root: Value,
    // Both coefficients are normalized by the narrow-channel factor eta.
    drive: Value,
    gamma: Value,
}

impl Channel {
    // Integral of the inversion charge from source to the channel end.
    fn integral(&self, end: Value) -> Value {
        let root = surface(self.phi, self.body - end).0;
        let s = self.source_root;
        // Factor the cube difference to retain small drain drops.
        let delta = if self.body.v <= 0. {
            end / (root + s)
        } else {
            root - s
        };
        let bulk = delta * (root * (root + s) + s * s);
        end * (self.drive - 0.5 * end) - (2. / 3.) * self.gamma * bulk
    }

    fn pinch_off(&self) -> Value {
        if self.gamma.v <= 0. {
            return self.drive.positive();
        }
        let head = self.drive + (self.phi - self.body);
        if head.v <= 0. {
            return Value::default();
        }
        let half = 0.5 * self.gamma;
        let root = head / ((head + half * half).sqrt() + half);
        (self.drive - self.gamma * root).positive()
    }

    // Baum's scattering condition, before expanding it into a quartic.
    // On the conducting interval the velocity-limited charge decreases
    // while the integral grows. Bracket the physical root between zero
    // and pinch-off, then differentiate the implicit equation there.
    fn scattering(&self, pinch: Value, field: Value) -> Value {
        if pinch.v == 0. {
            return pinch;
        }
        let mut low = 0_f64;
        let mut high = pinch.v;
        let mut trial = low.midpoint(high);
        for _ in 0..64 {
            let end = Value::fixed(trial);
            let (root, slope) = surface(self.phi, self.body - end);
            let error = field * (self.drive - end - self.gamma * root) - self.integral(end);
            let derivative = field * (self.gamma * slope - 1.) - self.drive + end
                - 2. * self.gamma * root * root * slope;
            let correction = error.v / derivative.v;
            if correction.abs() <= 4. * f64::EPSILON * trial || trial <= low || trial >= high {
                return Value {
                    v: trial,
                    d: error.d.map(|d| -d / derivative.v),
                };
            }
            if error.v > 0. {
                low = trial;
            } else {
                high = trial;
            }
            let next = trial - correction;
            trial = if next > low && next < high {
                next
            } else {
                low.midpoint(high)
            };
        }
        // Never stamp an unconverged channel.
        Value::fixed(f64::NAN)
    }
}

impl Mos2Model {
    /// Evaluate the channel at physical intrinsic [VGS, VDS, VBS] in volts.
    /// Use [`crate::Point::mos_currents`] for total external terminal currents.
    ///
    /// # Errors
    /// Rejects invalid model parameters, voltages and nonfinite responses.
    pub fn channel_at(&self, bias: [f64; 3]) -> Result<Mos2Bias, Error> {
        if !self.valid() {
            return Err(Error::InvalidValue("MOS2 model".into()));
        }
        if !bias.into_iter().all(f64::is_finite) {
            return Err(Error::NonFinite);
        }
        let sign = self.common.sign();
        let (point, onset) = self.channel(bias.map(|v| sign * v));
        let [gate, drain, body] = point.gains;
        let (current, gm, gds, gmb) = if point.reverse {
            (-sign * point.current, -gate, gate + drain + body, -body)
        } else {
            (sign * point.current, gate, drain, body)
        };
        let von = sign * onset;
        let vdsat = sign * point.pinch_off;
        if ![current, gm, gds, gmb, von, vdsat]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(Error::NonFinite);
        }
        Ok(Mos2Bias {
            reverse: point.reverse,
            current,
            gm,
            gds,
            gmb,
            von,
            vdsat,
        })
    }

    // Source and drain junctions share the depletion charge with the
    // gate. Differentiate both terms for the fast-state correction.
    fn body_effect(&self, body: Value, drain: Value) -> (Value, Value, Value) {
        let m = &self.common;
        let (s, ds) = surface(m.phi, body);
        let xd = self.depletion_width();
        if self.xj == 0. || xd == 0. || m.gamma == 0. {
            return (s, Value::fixed(m.gamma), Value::default());
        }
        let (b, db) = surface(m.phi, body - drain);
        let share = |root: Value, slope: Value| {
            let radius = (1. + (2. * xd / self.xj) * root).sqrt();
            let scale = xd / m.length();
            (scale * root / (radius + 1.), 0.5 * scale * slope / radius)
        };
        let (source, d_source) = share(s, ds);
        let (end, d_end) = share(b, db);
        (
            s,
            m.gamma * (1. - source - end),
            -m.gamma * (d_source + d_end),
        )
    }

    fn length_ratio(&self, drain: Value, pinch: Value, mobility: Value) -> Value {
        let m = &self.common;
        let length = m.length();
        let xd = self.depletion_width();
        let loss = if m.lambda > 0. || xd == 0. {
            m.lambda * length * drain
        } else if self.vmax > 0. {
            let width = xd / self.neff.sqrt();
            let field = 0.5 * self.vmax * width / mobility;
            let excess = (drain - pinch).positive();
            width * excess / ((field * field + excess).sqrt() + field)
        } else {
            // sqrt(t + hypot(1,t)) without cancellation at negative t.
            let t = (drain - pinch) / 4.;
            let h = (1. + t * t).sqrt();
            let factor = if t.v < 0. {
                1. / (h - t).sqrt()
            } else {
                (h + t).sqrt()
            };
            xd * factor
        };
        // Continue the remaining length smoothly beyond punch-through.
        let floor = if xd == 0. {
            0.25e-6
        } else {
            xd * m.capacitances.pb.sqrt()
        }
        .min(length);
        let remaining = length - loss;
        if remaining.v < floor {
            (floor / length) / (1. + (floor - remaining) / floor)
        } else {
            remaining / length
        }
    }

    pub(crate) fn evaluate(&self, bias: [f64; 3]) -> OperatingPoint {
        self.channel(bias).0
    }

    fn channel(&self, [gate, drain, body]: [f64; 3]) -> (OperatingPoint, f64) {
        let reverse = drain < 0.;
        let shift = drain.min(0.);
        let controls = [gate - shift, drain.abs(), body - shift];
        let [vg, vd, vb] = std::array::from_fn(|i| Value::input(controls[i], i));
        let m = &self.common;
        let (source_root, gamma, gamma_slope) = self.body_effect(vb, vd);
        let narrow = self.narrow_factor();
        let eta = 1. + narrow;
        let built_in = (-m.gamma).mul_add(m.phi.sqrt(), m.sign() * m.vto);
        let base = built_in + narrow * (m.phi - vb);
        let threshold = base + gamma * source_root;
        let swing = if self.nfs > 0. {
            let slope = surface(m.phi, vb).1;
            let charge = thermal::Q * 1e4 * self.nfs / m.oxide();
            thermal::voltage(m.kelvin) * (eta + charge - gamma * slope - gamma_slope * source_root)
        } else {
            Value::default()
        };
        let onset = threshold + swing;
        let overdrive = vg - onset;
        let weak = self.nfs > 0. && overdrive.v <= 0.;
        let critical = self.ucrit * 100. * parameters::EPSILON_SI / m.oxide();
        let reduction = if overdrive.v > critical && self.uexp > 0. {
            (critical / overdrive).pow(self.uexp)
        } else {
            Value::fixed(1.)
        };
        let mobility = (m.mobility * 1e-4) * reduction;
        let channel = Channel {
            phi: m.phi,
            body: vb,
            source_root,
            drive: ((if weak { onset } else { vg }) - base) / eta,
            gamma: gamma / eta,
        };
        let mut pinch = channel.pinch_off();
        if self.vmax > 0. {
            pinch = channel.scattering(pinch, self.vmax * m.length() / mobility);
        }
        let end = if vd.v <= pinch.v { vd } else { pinch };
        let current = if !pinch.v.is_finite() || (self.nfs > 0. && swing.v <= 0.) {
            Value::fixed(f64::NAN)
        } else if !weak && overdrive.v <= 0. {
            Value::default()
        } else {
            let length = self.length_ratio(vd, pinch, mobility);
            let scale = if weak {
                (overdrive / swing).exp()
            } else {
                Value::fixed(1.)
            };
            m.beta() * reduction * eta * channel.integral(end) * scale / length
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
}
