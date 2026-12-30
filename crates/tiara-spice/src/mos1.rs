//! Shichman-Hodges MOSFET with a 300.15 K default. Derived from the MIT `SpiceSharp`
//! 3.2.3 Mosfets Level1 biasing and common temperature behaviors.
use crate::{Channel, diode::GMIN, thermal};
mod dynamics;
mod temperature;
pub use dynamics::Mos1Capacitances;
pub use dynamics::Storage;

/// Instance dimensions in metres and square metres, before multiplication.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mos1Geometry {
    pub width: f64,
    pub length: f64,
    pub multiplier: f64,
    /// Drain and source area, perimeter and diffusion squares, respectively.
    pub area: [f64; 2],
    pub perimeter: [f64; 2],
    pub squares: [f64; 2],
}

impl Default for Mos1Geometry {
    fn default() -> Self {
        Self {
            width: 1e-4,
            length: 1e-4,
            multiplier: 1.,
            area: [0.; 2],
            perimeter: [0.; 2],
            squares: [1.; 2],
        }
    }
}

/// Empirical one-sided flicker power for each independent channel.
/// Cox is the oxide capacitance per area. L is the effective length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mos1Flicker {
    /// NLEV=0, KF |I|^AF / (f L² Cox).
    Length,
    /// NLEV=1, KF |I|^AF / (f W L Cox).
    Area,
    /// NLEV=2 or 3, KF gm² / (f^AF W L Cox).
    Transconductance,
    /// `SpiceSharp` Level 2, KF |ID|^AF / (f M W L Cox²), using total ID.
    /// Level 3 omits M in the denominator and uses pre-mask dimensions.
    SpiceSharp,
}

/// Level 1 parameters. Voltages include polarity (negative VTO for an
/// enhancement PMOS). Explicit resistance overrides sheet resistance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mos1Model {
    /// Absolute temperature at which the parameters apply, in kelvin.
    pub kelvin: f64,
    /// Parallel numerical conductance per intrinsic body junction in siemens.
    /// Defaults to 1 pS. Set to zero for a shunt-free device measurement.
    pub junction_shunt: f64,
    pub channel: Channel,
    pub geometry: Mos1Geometry,
    pub vto: f64,
    /// A/V². Defaults to mobility times oxide capacitance per area
    /// when TOX is supplied, otherwise 20 µA/V².
    pub kp: Option<f64>,
    pub phi: f64,
    pub gamma: f64,
    pub lambda: f64,
    /// Lateral diffusion and oxide thickness, metres. Zero TOX disables oxide storage.
    pub ld: f64,
    pub tox: f64,
    /// Surface mobility in cm²/(V s).
    pub mobility: f64,
    pub rd: Option<f64>,
    pub rs: Option<f64>,
    pub rsh: f64,
    /// IS in A and JS in A/m².
    pub saturation_current: f64,
    pub js: f64,
    /// KF defaults to zero. Nonzero KF requires TOX and an explicit law.
    pub flicker_coefficient: f64,
    /// AF defaults to one. The selected law determines its meaning.
    pub flicker_exponent: f64,
    pub flicker_law: Option<Mos1Flicker>,
    pub capacitances: Mos1Capacitances,
}

impl Default for Mos1Model {
    fn default() -> Self {
        Self {
            kelvin: 300.15,
            junction_shunt: GMIN,
            channel: Channel::N,
            geometry: Mos1Geometry::default(),
            vto: 0.,
            kp: None,
            phi: 0.6,
            gamma: 0.,
            lambda: 0.,
            ld: 0.,
            tox: 0.,
            mobility: 600.,
            rd: None,
            rs: None,
            rsh: 0.,
            saturation_current: 1e-14,
            js: 0.,
            flicker_coefficient: 0.,
            flicker_exponent: 1.,
            flicker_law: None,
            capacitances: Mos1Capacitances::default(),
        }
    }
}

pub struct OperatingPoint {
    pub reverse: bool,
    pub current: f64,
    /// Gate, drain and body derivatives relative to the conducting source.
    pub gains: [f64; 3],
    pub controls: [f64; 3],
    pub(crate) overdrive: f64,
    pub(crate) overdrive_slopes: [f64; 3],
    pub(crate) pinch_off: f64,
    pub(crate) pinch_slopes: [f64; 3],
}

impl Mos1Model {
    #[must_use]
    pub fn valid(&self) -> bool {
        let g = self.geometry;
        let vt = thermal::voltage(self.kelvin);
        vt.recip().is_finite()
            && self.vto.is_finite()
            && [
                vt,
                self.flicker_exponent,
                self.phi,
                self.saturation_current,
                g.width,
                g.length,
                g.multiplier,
                self.length(),
            ]
            .into_iter()
            .all(|v| v > 0. && v.is_finite())
            && [
                self.junction_shunt,
                self.gamma,
                self.lambda,
                self.ld,
                self.tox,
                self.mobility,
                self.rsh,
                self.flicker_coefficient,
                self.js,
                self.beta(),
                self.oxide(),
            ]
            .into_iter()
            .chain(self.kp)
            .chain(self.rd)
            .chain(self.rs)
            .chain(g.area)
            .chain(g.perimeter)
            .chain(g.squares)
            .all(|v| v >= 0. && v.is_finite())
            && self
                .series()
                .into_iter()
                .all(|v| v.is_finite() && (v == 0. || v.recip().is_finite()))
            && self
                .saturation()
                .into_iter()
                .all(|v| v.is_finite() && v > 0.)
            && (self.flicker_coefficient == 0. || (self.flicker_law.is_some() && self.oxide() > 0.))
            && self.capacitances.valid()
    }

    pub(crate) const fn sign(&self) -> f64 {
        match self.channel {
            Channel::N => 1.,
            Channel::P => -1.,
        }
    }
    pub(crate) fn length(&self) -> f64 {
        2.0_f64.mul_add(-self.ld, self.geometry.length)
    }
    pub(crate) const fn oxide(&self) -> f64 {
        if self.tox > 0. {
            // CODATA 2022 vacuum permittivity (F/m). The oxide's
            // relative permittivity of 3.9 is a model assumption.
            const EPSILON_0: f64 = 8.854_187_818_8e-12;
            3.9 * EPSILON_0 / self.tox
        } else {
            0.
        }
    }
    pub(crate) fn beta(&self) -> f64 {
        let kp = self.kp.unwrap_or_else(|| {
            if self.tox > 0. {
                self.mobility * 1e-4 * self.oxide()
            } else {
                2e-5
            }
        });
        kp * self.geometry.multiplier * self.geometry.width / self.length()
    }
    /// Effective drain and source resistance in ohms after multiplicity.
    #[must_use]
    pub fn series(&self) -> [f64; 2] {
        let g = self.geometry;
        std::array::from_fn(|i| {
            [self.rd, self.rs][i].unwrap_or(self.rsh * g.squares[i]) / g.multiplier
        })
    }
    pub(crate) fn saturation(&self) -> [f64; 2] {
        let g = self.geometry;
        g.area.map(|area| {
            let current = if self.js > 0. && area > 0. {
                self.js * area
            } else {
                self.saturation_current
            };
            current * g.multiplier
        })
    }

    // Use polarity-normalized VGS, VDS and VBS throughout. Only the
    // intrinsic channel swaps ends, never the physical body junctions.
    pub(crate) fn evaluate(&self, [gate, drain, body]: [f64; 3]) -> OperatingPoint {
        let reverse = drain < 0.;
        let shift = drain.min(0.);
        let [vg, vd, vb] = [gate - shift, drain.abs(), body - shift];
        let root = self.phi.sqrt();
        let surface = if vb > 0. {
            (root - vb / (2. * root)).max(0.)
        } else {
            (self.phi - vb).sqrt()
        };
        let threshold = self.gamma.mul_add(surface - root, self.sign() * self.vto);
        let overdrive = vg - threshold;
        let u = overdrive.max(0.);
        let t = u.min(vd);
        let shape = t * (-0.5_f64).mul_add(t, u);
        let beta = self.beta();
        let scale = beta * self.lambda.mul_add(vd, 1.);
        let gate_gain = scale * t;
        let body_factor = if surface > 0. {
            // The forward-bias extension is linear in VBS. Differentiate
            // that line using its slope at zero, even away from zero.
            self.gamma / (2. * surface.max(root))
        } else {
            0.
        };
        let drain_gain = scale.mul_add(u - t, beta * self.lambda * shape);
        OperatingPoint {
            reverse,
            current: scale * shape,
            gains: [gate_gain, drain_gain, gate_gain * body_factor],
            controls: [vg, vd, vb],
            overdrive,
            overdrive_slopes: [1., 0., body_factor],
            pinch_off: u,
            pinch_slopes: [1., 0., body_factor],
        }
    }
}

pub fn junction(v: f64, saturation: f64, vt: f64, shunt: f64) -> (f64, f64) {
    // exp_m1 remains well behaved under deep reverse bias. Evaluating
    // both branches together avoids an artificial jump at -3 VT.
    let exponent = v / vt;
    (
        saturation.mul_add(exponent.exp_m1(), shunt * v),
        saturation.mul_add(exponent.exp() / vt, shunt),
    )
}
