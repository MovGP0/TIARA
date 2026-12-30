//! Junction FET parameters evaluated at the device temperature.
use crate::{Error, diode::GMIN, thermal};
mod temperature;
pub use temperature::JfetTemperature;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    N,
    P,
}

/// Model parameters in SI units. The gate threshold is expressed in
/// polarity-normalized volts for both N and P channels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JfetModel {
    pub channel: Channel,
    /// Absolute temperature at which the parameters apply, in kelvin.
    pub kelvin: f64,
    /// Parallel numerical conductance per intrinsic gate junction in siemens.
    /// Defaults to 1 pS. Set to zero for a shunt-free device measurement.
    pub junction_shunt: f64,
    /// Gate emission coefficient (N).
    pub emission: f64,
    /// Threshold voltage (VTO).
    pub vto: f64,
    /// Transconductance parameter, A/V².
    pub beta: f64,
    /// Channel length modulation, 1/V.
    pub lambda: f64,
    /// Drain and source resistances, ohms.
    pub rd: f64,
    pub rs: f64,
    /// Junction saturation current, amperes.
    pub saturation_current: f64,
    /// KF for the channel current spectrum KF |ID|^AF / f.
    pub flicker_coefficient: f64,
    /// AF, positive channel current exponent.
    pub flicker_exponent: f64,
    /// Gate potential, volts.
    pub pb: f64,
    /// Zero-bias gate-source and gate-drain capacitance in farads.
    pub cgs: f64,
    pub cgd: f64,
    /// Forward-bias depletion fit coefficient.
    pub fc: f64,
    /// Doping tail parameter. One gives the square-law model.
    pub b: f64,
}

impl Default for JfetModel {
    fn default() -> Self {
        Self {
            channel: Channel::N,
            kelvin: 300.15,
            junction_shunt: GMIN,
            emission: 1.,
            vto: -2.,
            beta: 1e-4,
            lambda: 0.,
            rd: 0.,
            rs: 0.,
            saturation_current: 1e-14,
            flicker_coefficient: 0.,
            flicker_exponent: 1.,
            pb: 1.,
            cgs: 0.,
            cgd: 0.,
            fc: 0.5,
            b: 1.,
        }
    }
}

pub struct ChannelPoint {
    pub current: f64,
    pub gm: f64,
    pub gds: f64,
}

impl JfetModel {
    #[must_use]
    pub fn valid(&self) -> bool {
        let scale = self.gate_voltage_scale();
        self.kelvin > 0.
            && self.emission > 0.
            && scale.is_finite()
            && scale.recip().is_finite()
            && self.vto.is_finite()
            && self.pb.is_finite()
            && self.pb > 0.
            && self.pb.recip().is_finite()
            && self.saturation_current.is_finite()
            && self.saturation_current > 0.
            && self.flicker_exponent.is_finite()
            && self.flicker_exponent > 0.
            && self.fc > 0.
            && self.fc <= 0.95
            && [
                self.junction_shunt,
                self.b,
                self.beta,
                self.flicker_coefficient,
                self.lambda,
                self.rd,
                self.rs,
                self.cgs,
                self.cgd,
            ]
            .into_iter()
            .all(|v| v.is_finite() && v >= 0.)
            && [self.rd, self.rs]
                .into_iter()
                .all(|r| r == 0. || r.recip().is_finite())
            && self.tail().is_finite()
    }

    pub(crate) const fn tail(&self) -> f64 {
        if self.b.to_bits() == 1_f64.to_bits() {
            0.
        } else {
            (1. - self.b) / (self.pb - self.vto)
        }
    }

    pub(crate) const fn sign(&self) -> f64 {
        match self.channel {
            Channel::N => 1.,
            Channel::P => -1.,
        }
    }

    /// Signed gate-side charges in coulombs for the two intrinsic junctions,
    /// ordered gate-source then gate-drain. Inputs are signed intrinsic voltages.
    ///
    /// # Errors
    /// Invalid model parameters or nonfinite inputs and results.
    pub fn gate_charges(&self, vgs: f64, vgd: f64) -> Result<[f64; 2], Error> {
        if !self.valid() {
            return Err(Error::InvalidValue("JFET model".into()));
        }
        if !vgs.is_finite() || !vgd.is_finite() {
            return Err(Error::NonFinite);
        }
        let sign = self.sign();
        Ok([
            sign * self.depletion(sign * vgs, self.cgs)?.0,
            sign * self.depletion(sign * vgd, self.cgd)?.0,
        ])
    }

    // Integrated depletion charge and its voltage derivative. Rationalize
    // 1 - sqrt(1 - v/PB) at small biases. Above the knee continue the
    // capacitance along its tangent and integrate that same line.
    pub(crate) fn depletion(&self, v: f64, cap: f64) -> Result<(f64, f64), Error> {
        if cap == 0. {
            return Ok((0., 0.));
        }
        let knee = self.fc * self.pb;
        let low = v.min(knee);
        let root = (1. - low / self.pb).sqrt();
        let initial = 2. * cap * low / (1. + root);
        let delta = v - low;
        let increase = 0.5 * delta / (self.pb - knee);
        let q = ((cap / root) * delta).mul_add(0.5_f64.mul_add(increase, 1.), initial);
        let c = cap / root * (1. + increase);
        if !q.is_finite() || !c.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok((q, c))
    }

    pub(crate) const fn gate_voltage_scale(&self) -> f64 {
        thermal::voltage(self.kelvin) * self.emission
    }

    // Keep the exponential tail continuous through reverse bias. An
    // incremental voltage excites dI/dV, not the chord between operating
    // point and origin. The artificial shunt is independent of transport.
    pub(crate) fn junction(&self, v: f64) -> Result<(f64, f64), Error> {
        let scale = self.gate_voltage_scale();
        let exponent = v / scale;
        let current = self
            .saturation_current
            .mul_add(exponent.exp_m1(), self.junction_shunt * v);
        let g = (self.saturation_current / scale).mul_add(exponent.exp(), self.junction_shunt);
        if !current.is_finite() || !g.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok((current, g))
    }

    // Orient the channel once. In reverse mode the controlling voltage
    // is Vgd = Vgs - Vds, so the drain derivative includes the gate slope.
    pub(crate) fn evaluate(&self, [gs, gd]: [f64; 2]) -> Result<ChannelPoint, Error> {
        let reverse = gs < gd;
        let overdrive = gs.max(gd) - self.vto;
        let drop = (gs - gd).abs();
        if overdrive <= 0. {
            return Ok(ChannelPoint {
                current: 0.,
                gm: 0.,
                gds: 0.,
            });
        }
        let tail = self.tail();
        let beta = self.beta * self.lambda.mul_add(drop, 1.);
        let (shape, gate, drain) = if drop <= overdrive {
            let a = (3. * tail).mul_add(overdrive - drop, 2. * self.b);
            let shape = drop * drop.mul_add(tail.mul_add(drop, -self.b), overdrive * a);
            (
                shape,
                drop * (3. * tail).mul_add(overdrive, a),
                (overdrive - drop) * a,
            )
        } else {
            (
                overdrive * overdrive * tail.mul_add(overdrive, self.b),
                overdrive * (3. * tail).mul_add(overdrive, 2. * self.b),
                0.,
            )
        };
        let direction = if reverse { -1. } else { 1. };
        let current = direction * beta * shape;
        let gm = direction * beta * gate;
        let gds =
            beta.mul_add(drain, self.beta * self.lambda * shape) - if reverse { gm } else { 0. };
        if ![current, gm, gds].into_iter().all(f64::is_finite) {
            return Err(Error::NonFinite);
        }
        Ok(ChannelPoint { current, gm, gds })
    }
}
