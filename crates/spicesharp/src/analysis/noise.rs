//! One-sided small-signal spectra. One transposed matrix solve yields the
//! transfer from every independent emitter, including nonreciprocal networks.
use super::{C, Circuit, Device, Drive, Element, Error, Matrix, TAU, nonlinear};
use crate::{
    DiodeModel, SwitchStates, behavior,
    thermal::{KT, Q},
};
mod bipolar;
mod fet;
use bipolar::BipolarNoise;
use fet::FetNoise;
use std::collections::BTreeMap;

// SI Boltzmann constant and the solver's nominal 27 °C temperature.
const THERMAL: f64 = 4. * KT;

// Separate square roots avoid underflow for tiny nonzero temperatures.
fn amplitude(kelvin: f64) -> Option<f64> {
    (kelvin.is_finite() && kelvin > 0.)
        .then(|| (4. * crate::thermal::BOLTZMANN).sqrt() * kelvin.sqrt())
}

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
    CollectorEmitter,
    BaseEmitter,
    BaseCollector,
    CollectorResistance,
    BaseResistance,
    EmitterResistance,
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
    ambient_amplitude: f64,
    resistor_amplitude: BTreeMap<&'a str, Option<f64>>,
    custom: BTreeMap<&'a str, behavior::Bias<'a>>,
    diodes: BTreeMap<&'a str, DiodeNoise>,
    bipolars: BTreeMap<&'a str, BipolarNoise<'c>>,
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
        let biased = self.devices.iter().any(|d| {
            matches!(
                d.element,
                Element::Bipolar(..)
                    | Element::Custom(_)
                    | Element::Switch(_)
                    | Element::Diode(_)
                    | Element::Jfet(..)
                    | Element::Mos1(..)
                    | Element::Mos2(..)
                    | Element::Mos3(..)
            )
        });
        if !self.line_inputs.is_empty()
            || self
                .dispersion
                .as_ref()
                .is_some_and(|b| b.elapsed.is_some())
        {
            return Err(Error::UnsupportedNoise(
                "transient line inputs".into(),
                "not a frequency response",
            ));
        }
        let mut switches = SwitchStates::default();
        let mut custom = BTreeMap::new();
        let mut diodes = BTreeMap::new();
        let mut bipolars = BTreeMap::new();
        let mut jfets = BTreeMap::new();
        let mut mosfets = BTreeMap::new();
        if biased {
            // Keep the intrinsic nodes from the same DC solve as the switch
            // states and junction drops. Reuse this bias for the entire sweep.
            let (dc, stamps) = self.iterate(&Drive::default())?;
            for mut bias in behavior::devices(self) {
                bias.initialize(&dc)?;
                custom.insert(bias.name, bias);
            }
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
            let ac = Drive {
                ac: true,
                ..Drive::default()
            };
            for (name, nodes, ctx) in self.bipolar_devices(&ac) {
                bipolars.insert(name, BipolarNoise::new(name, nodes, ctx, &dc)?);
            }
            switches = stamps.switches;
        }
        Ok(NoiseAnalysis {
            circuit: self,
            input,
            output,
            switches,
            custom,
            ambient_amplitude: THERMAL.sqrt(),
            resistor_amplitude: self
                .devices
                .iter()
                .filter_map(|d| matches!(d.element, Element::Resistor(_)).then_some((d.name, None)))
                .collect(),
            diodes,
            bipolars,
            jfets,
            mosfets,
        })
    }
}
impl<'a> NoiseAnalysis<'_, 'a> {
    /// Set the ambient Johnson noise temperature in kelvin for resistors,
    /// conducting switch paths and distributed lines. Explicit resistor
    /// temperatures take precedence.
    /// The caller supplies resistances and semiconductor models at their working
    /// temperatures when building the circuit.
    ///
    /// # Errors
    /// Requires a positive, finite absolute temperature.
    pub fn set_ambient_temperature(&mut self, kelvin: f64) -> Result<(), Error> {
        self.ambient_amplitude =
            amplitude(kelvin).ok_or_else(|| Error::InvalidValue("ambient temperature".into()))?;
        Ok(())
    }

    /// Set the physical temperature of a resistor's Johnson noise source,
    /// in kelvin, for this sweep only. The circuit must already contain the
    /// resistance at this temperature. Other elements keep their own bias.
    ///
    /// # Errors
    /// Rejects names outside the resistor set and nonpositive or nonfinite
    /// temperatures. A rejected edit leaves the previous setting intact.
    pub fn set_resistor_temperature(&mut self, name: &str, kelvin: f64) -> Result<(), Error> {
        let value = self
            .resistor_amplitude
            .get_mut(name)
            .ok_or_else(|| Error::Unknown(name.into()))?;
        *value = Some(amplitude(kelvin).ok_or_else(|| Error::InvalidValue(name.into()))?);
        Ok(())
    }

    fn resistor_noise(&self, name: &str) -> f64 {
        self.resistor_amplitude[name].unwrap_or(self.ambient_amplitude)
    }

    fn sensitivities(&self, omega: f64) -> Result<Vec<C>, Error> {
        let drive = Drive {
            s: C::new(0., omega),
            ac: true,
            ..Drive::default()
        };
        let c = self.circuit;
        c.check_topology(&drive)?;
        let mut matrix = Matrix::for_circuit(c.labels.len(), c.local.as_ref())?;
        let mut stamps = nonlinear::Stamps::default();
        c.groups.collect(
            &mut stamps.custom,
            self.custom.iter().map(|(&n, m)| (n, m)),
            |m| m.stamp(Some(omega / TAU)),
        )?;
        c.groups.collect(
            &mut stamps.bipolar,
            self.bipolars.iter().map(|(&n, m)| (n, m)),
            |m| m.stamp(drive.s),
        )?;
        c.groups.collect(
            &mut stamps.jfet,
            self.jfets.iter().map(|(&n, m)| (n, m)),
            |m| m.bias.stamp(&drive),
        )?;
        c.groups.collect(
            &mut stamps.mos1,
            self.mosfets.iter().map(|(&n, m)| (n, m)),
            |m| m.bias.stamp(&drive),
        )?;
        c.load_devices(&mut matrix, |target, d| {
            if let Some(diode) = self.diodes.get(d.name) {
                target.transconductance(d.p, d.n, d.p, d.n, diode.terminal(omega).0);
            } else {
                c.stamp(target, d, &drive, &stamps, &self.switches)?;
            }
            Ok(())
        })?;
        c.stamp_mutual(&mut matrix, &drive);
        let [positive, negative] = self.output;
        matrix.adjoint(
            &c.labels,
            positive,
            negative,
            c.pivoting,
            c.matrix_execution.as_ref(),
        )
    }

    /// Calculate one positive frequency with all other independent AC drives off.
    ///
    /// # Errors
    /// Rejects invalid frequencies, singular networks and nonfinite results.
    pub fn at(&self, hz: f64) -> Result<NoisePoint<'a>, Error> {
        let omega = TAU * hz;
        if !omega.is_finite() || omega <= 0. {
            return Err(Error::InvalidValue("frequency".into()));
        }
        let c = self.circuit;
        let z = self.sensitivities(omega)?;
        let (reference, gain) = match self.input.element {
            Element::Voltage(_) => (NoiseReference::Voltage, z[c.branches[self.input.name]]),
            Element::Current(_) => (NoiseReference::Current, z[self.input.n] - z[self.input.p]),
            _ => return Err(Error::InvalidExcitation(self.input.name.into())),
        };
        let mut contributions = Vec::new();
        for d in &c.devices {
            if let Some(transistor) = self.bipolars.get(d.name) {
                transistor.contribute(d, &z, hz, &mut contributions);
                continue;
            }
            if let Some(fet) = self.jfets.get(d.name) {
                fet.contribute(d, &z, hz, &mut contributions);
                continue;
            }
            if let Some(fet) = self.mosfets.get(d.name) {
                fet.contribute(d, &z, hz, &mut contributions);
                continue;
            }
            let sensitivity = (z[d.n] - z[d.p]).norm();
            if let Some(bias) = self.custom.get(d.name) {
                let (kind, density) = bias.noise(hz)?;
                contributions.push(NoiseContribution {
                    name: d.name,
                    kind,
                    density: sensitivity * density,
                });
                continue;
            }
            if let Some(diode) = self.diodes.get(d.name) {
                diode.contribute(hz, d.name, sensitivity, &mut contributions);
                continue;
            }
            let density = match d.element {
                // A zero-ohm short has no physical noise source. For a branch
                // equation use series voltage noise and its adjoint coefficient.
                Element::Resistor(0.) => 0.,
                Element::DistributedLine(_, model)
                    if model.resistance > 0. || model.conductance > 0. =>
                {
                    let i = c.branches[d.name];
                    self.ambient_amplitude * model.thermal_gain(omega, [z[i], z[i + 1]])?
                }
                Element::Resistor(r) if c.branches.contains_key(d.name) => {
                    z[c.branches[d.name]].norm() * self.resistor_noise(d.name) * r.sqrt()
                }
                Element::Resistor(r) => sensitivity * (self.resistor_noise(d.name) / r.sqrt()),
                Element::Switch(s) => {
                    let ohms = s.model.resistance(self.switches.0[d.name]);
                    sensitivity * (self.ambient_amplitude / ohms.sqrt())
                }
                _ => continue,
            };
            contributions.push(NoiseContribution {
                name: d.name,
                kind: NoiseKind::Thermal,
                density,
            });
        }
        let output_density = contributions
            .iter()
            .fold(0_f64, |sum, term| sum.hypot(term.density));
        let magnitude = gain.norm();
        let input_density = if magnitude == 0. {
            None
        } else {
            Some(output_density / magnitude)
        };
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

// Single-charge diffusion has independent forward and reverse streams.
// The net current is I+ - IS. Their shot powers add as 2q (I+ + IS).
// Scale before summing, with no division by the near-zero net bias.
fn diffusion_power(saturation: f64, transport: f64) -> f64 {
    (2. * Q).mul_add(transport, 4. * Q * saturation)
}

// The artificial shunt belongs in the AC transfer, never in the noise sources.
#[derive(Debug)]
struct DiodeNoise {
    conductance: f64,
    capacitance: f64,
    series: f64,
    series_noise: f64,
    shot: f64,
    flicker_at_one_hz: Option<f64>,
}
impl DiodeNoise {
    fn new(d: &Device<'_>, model: DiodeModel, v: f64) -> Result<Self, Error> {
        let state = model.junction(v)?;
        // The equilibrium slope determines Nyquist noise even for N != 1.
        // Away from equilibrium require a single-charge diffusion model.
        let transport = model.transport(v).0;
        let vt = model.thermal_voltage();
        let thermal = 4. * crate::thermal::BOLTZMANN * model.kelvin;
        let power = if v.abs() <= f64::EPSILON * vt {
            thermal * (model.saturation_current / (model.emission * vt))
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
            diffusion_power(model.saturation_current, transport)
        };
        if !power.is_finite() || power < 0. {
            return Err(Error::NonFinite);
        }
        Ok(Self {
            conductance: state.conductance,
            capacitance: state.capacitance,
            series: model.resistance,
            series_noise: (thermal * model.resistance).sqrt(),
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
                density: sensitivity * admittance.norm() * self.series_noise,
            });
        }
    }
}
