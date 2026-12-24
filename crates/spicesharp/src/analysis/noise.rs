//! One-sided small-signal spectra. One transposed matrix solve yields the
//! transfer from every independent emitter, including nonreciprocal networks.
use super::{C, Circuit, Device, Drive, Element, Error, Matrix, TAU, nonlinear};
use crate::{DiodeModel, SwitchStates};
mod fet;
use fet::FetNoise;
use std::collections::BTreeMap;

// SI Boltzmann constant and the solver's nominal 27 °C temperature.
const THERMAL: f64 = 4. * 1.380_649e-23 * 300.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseReference {
    Voltage,
    Current,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseKind {
    Thermal,
    Flicker,
    Channel,
    GateSource,
    GateDrain,
    BodySource,
    BodyDrain,
    DrainResistance,
    SourceResistance,
    Junction,
    SeriesResistance,
}
#[derive(Debug, Clone, Copy)]
pub struct NoiseContribution<'a> {
    pub name: &'a str,
    pub kind: NoiseKind,
    /// Individual output amplitude spectral density in V/√Hz.
    pub density: f64,
}
#[derive(Debug)]
pub struct NoisePoint<'a> {
    pub frequency_hz: f64,
    pub reference: NoiseReference,
    /// Signed differential voltage response per volt or ampere of input.
    pub gain: C,
    /// Root sum of the independent output noise powers, V/√Hz.
    pub output_density: f64,
    /// V/√Hz or A/√Hz. Undefined at zero gain, including a noiseless null.
    pub input_density: Option<f64>,
    pub contributions: Vec<NoiseContribution<'a>>,
}

#[derive(Debug)]
pub struct NoiseAnalysis<'c, 'a> {
    circuit: &'c Circuit<'a>,
    input: &'c Device<'a>,
    output: [usize; 2],
    switches: SwitchStates,
    diodes: BTreeMap<&'a str, DiodeNoise>,
    jfets: BTreeMap<&'a str, FetNoise<super::jfet::Bias<'a, 'c>>>,
    mosfets: BTreeMap<&'a str, FetNoise<super::mos1::Bias<'a, 'c>>>,
}

impl<'a> Circuit<'a> {
    /// Bind one independent source and a differential output. Source AC
    /// magnitudes are ignored. The gain uses one unit of the selected drive.
    ///
    /// # Errors
    /// Rejects missing probes, a non-source input, unsupported devices or
    /// an unsolvable nonlinear bias.
    pub fn noise(
        &self,
        input: &str,
        positive: &str,
        negative: &str,
    ) -> Result<NoiseAnalysis<'_, 'a>, Error> {
        self.check_source(input)?;
        let input = self
            .devices
            .iter()
            .find(|d| d.name == input)
            .ok_or_else(|| Error::Unknown(input.into()))?;
        let node = |key: &str| {
            self.nodes
                .get(key)
                .copied()
                .ok_or_else(|| Error::Unknown(key.into()))
        };
        let output = [node(positive)?, node(negative)?];
        let mut biased = false;
        for d in &self.devices {
            match d.element {
                Element::Bipolar(..) => {
                    return Err(Error::UnsupportedNoise(d.name.into(), "transistor noise"));
                }
                Element::Switch(_) | Element::Diode(_) | Element::Jfet(..) | Element::Mos1(..) => {
                    biased = true;
                }
                _ => (),
            }
        }
        if !self.line_inputs.is_empty() {
            return Err(Error::UnsupportedNoise(
                "transient line inputs".into(),
                "not a frequency response",
            ));
        }
        let mut switches = SwitchStates::default();
        let mut diodes = BTreeMap::new();
        let mut jfets = BTreeMap::new();
        let mut mosfets = BTreeMap::new();
        if biased {
            // Keep the intrinsic nodes from the same DC solve as the switch
            // states and junction drops. Reuse this bias for the entire sweep.
            let (dc, stamps) = self.iterate(&Drive::default())?;
            for d in &self.devices {
                if let Element::Diode(model) = d.element {
                    let terminal = dc[d.p] - dc[d.n];
                    let current = stamps.diodes[d.name].current(terminal);
                    let junction = (-model.resistance).mul_add(current.re, terminal.re);
                    diodes.insert(d.name, DiodeNoise::new(d, model, junction)?);
                }
            }
            for mut bias in super::jfet::devices(self) {
                bias.initialize(&dc);
                jfets.insert(bias.name, FetNoise::jfet(bias)?);
            }
            for mut bias in super::mos1::devices(self) {
                bias.initialize(&dc);
                mosfets.insert(bias.name, FetNoise::mos1(bias)?);
            }
            switches = stamps.switches;
        }
        Ok(NoiseAnalysis {
            circuit: self,
            input,
            output,
            switches,
            diodes,
            jfets,
            mosfets,
        })
    }
}
impl<'a> NoiseAnalysis<'_, 'a> {
    /// Calculate one positive frequency with all other independent AC drives off.
    ///
    /// # Errors
    /// Rejects invalid frequencies, singular networks and nonfinite results.
    pub fn at(&self, hz: f64) -> Result<NoisePoint<'a>, Error> {
        let omega = TAU * hz;
        if !omega.is_finite() || omega <= 0. {
            return Err(Error::InvalidValue("frequency".into()));
        }
        let drive = Drive {
            s: C::new(0., omega),
            ac: true,
            ..Drive::default()
        };
        let c = self.circuit;
        c.check_topology(&drive)?;
        let mut matrix = Matrix::new(c.labels.len())?;
        let mut stamps = nonlinear::Stamps::default();
        for (&name, fet) in &self.jfets {
            stamps.jfet.insert(name, fet.bias.stamp(&drive)?);
        }
        for (&name, fet) in &self.mosfets {
            stamps.mos1.insert(name, fet.bias.stamp(&drive)?);
        }
        for d in &c.devices {
            if let Some(diode) = self.diodes.get(d.name) {
                matrix.transconductance(d.p, d.n, d.p, d.n, diode.terminal(omega).0);
            } else {
                c.stamp(&mut matrix, d, &drive, &stamps, &self.switches);
            }
        }
        c.stamp_mutual(&mut matrix, &drive);
        let [positive, negative] = self.output;
        let z = matrix.adjoint(&c.labels, positive, negative)?;
        let (reference, gain) = match self.input.element {
            Element::Voltage(_) => (NoiseReference::Voltage, z[c.branches[self.input.name]]),
            Element::Current(_) => (NoiseReference::Current, z[self.input.n] - z[self.input.p]),
            _ => return Err(Error::InvalidExcitation(self.input.name.into())),
        };
        let mut contributions = Vec::new();
        for d in &c.devices {
            if let Some(fet) = self.jfets.get(d.name) {
                fet.contribute(d, &z, hz, &mut contributions);
                continue;
            }
            if let Some(fet) = self.mosfets.get(d.name) {
                fet.contribute(d, &z, hz, &mut contributions);
                continue;
            }
            let sensitivity = (z[d.n] - z[d.p]).norm();
            if let Some(diode) = self.diodes.get(d.name) {
                diode.contribute(hz, d.name, sensitivity, &mut contributions);
                continue;
            }
            let ohms = match d.element {
                // Do not assign thermal noise to the numerical short-circuit floor.
                Element::Resistor(r) if r < super::MIN_RESISTANCE => {
                    contributions.push(NoiseContribution {
                        name: d.name,
                        kind: NoiseKind::Thermal,
                        density: sensitivity * (THERMAL * r).sqrt() / super::MIN_RESISTANCE,
                    });
                    continue;
                }
                Element::Resistor(r) => r,
                Element::Switch(s) => s.model.resistance(self.switches.0[d.name]),
                _ => continue,
            };
            contributions.push(NoiseContribution {
                name: d.name,
                kind: NoiseKind::Thermal,
                density: sensitivity * (THERMAL / ohms).sqrt(),
            });
        }
        let output_density = contributions
            .iter()
            .fold(0_f64, |sum, term| sum.hypot(term.density));
        let magnitude = gain.norm();
        let input_density = (magnitude != 0.).then(|| output_density / magnitude);
        if !magnitude.is_finite()
            || !output_density.is_finite()
            || input_density.is_some_and(|v| !v.is_finite())
        {
            return Err(Error::NonFinite);
        }
        Ok(NoisePoint {
            frequency_hz: hz,
            reference,
            gain,
            output_density,
            input_density,
            contributions,
        })
    }
}

// KF describes a power spectrum. The current is intrinsic transport,
// excluding numerical leakage, displacement and lead currents.
fn flicker_at_one_hz(coefficient: f64, exponent: f64, current: f64) -> Option<f64> {
    (coefficient > 0.).then(|| coefficient.sqrt() * current.abs().powf(0.5 * exponent))
}

fn diffusion_power(v: f64, transport: f64) -> f64 {
    const Q: f64 = 1.602_176_634e-19;
    2. * Q * transport / (2. * Q * v / THERMAL).tanh()
}

// The artificial shunt belongs in the AC transfer, never in the noise sources.
#[derive(Debug)]
struct DiodeNoise {
    conductance: f64,
    capacitance: f64,
    series: f64,
    shot: f64,
    flicker_at_one_hz: Option<f64>,
}
impl DiodeNoise {
    fn new(d: &Device<'_>, model: DiodeModel, v: f64) -> Result<Self, Error> {
        let state = model.junction(v)?;
        // At equilibrium use Nyquist for the actual model slope. Elsewhere
        // detailed balance gives I+ + I- = (I+ - I-) coth(qV / 2kT).
        // This is a low-frequency, single-charge diffusion model.
        let transport = model.transport(v).0;
        let power = if v.abs() <= f64::EPSILON * crate::diode::VT {
            THERMAL * (model.saturation_current / (model.emission * crate::diode::VT))
        } else {
            if model.emission.to_bits() != 1_f64.to_bits() {
                return Err(Error::UnsupportedNoise(
                    d.name.into(),
                    "biased diode requires N=1",
                ));
            }
            if model.knee().is_some_and(|knee| v <= -knee) {
                return Err(Error::UnsupportedNoise(d.name.into(), "avalanche"));
            }
            diffusion_power(v, transport)
        };
        if !power.is_finite() || power < 0. {
            return Err(Error::NonFinite);
        }
        Ok(Self {
            conductance: state.conductance,
            capacitance: state.capacitance,
            series: model.resistance,
            shot: power.sqrt(),
            flicker_at_one_hz: flicker_at_one_hz(
                model.flicker_coefficient,
                model.flicker_exponent,
                transport,
            ),
        })
    }
    fn terminal(&self, omega: f64) -> (C, f64) {
        let intrinsic = C::new(self.conductance, omega * self.capacitance);
        let divisor = C::ONE + self.series * intrinsic;
        (intrinsic.fdiv(divisor), divisor.norm().recip())
    }
    fn contribute<'a>(
        &self,
        hz: f64,
        name: &'a str,
        sensitivity: f64,
        result: &mut Vec<NoiseContribution<'a>>,
    ) {
        let (admittance, attenuation) = self.terminal(TAU * hz);
        let transfer = sensitivity * attenuation;
        result.push(NoiseContribution {
            name,
            kind: NoiseKind::Junction,
            density: transfer * self.shot,
        });
        if let Some(flicker) = self.flicker_at_one_hz {
            result.push(NoiseContribution {
                name,
                kind: NoiseKind::Flicker,
                density: transfer * (flicker / hz.sqrt()),
            });
        }
        if self.series > 0. {
            result.push(NoiseContribution {
                name,
                kind: NoiseKind::SeriesResistance,
                density: sensitivity * admittance.norm() * (THERMAL * self.series).sqrt(),
            });
        }
    }
}
