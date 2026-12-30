//! Gradual-channel, low-frequency FET noise. Sources connect to physical
//! intrinsic nodes even when the channel conducts in reverse.
use super::{C, Device, Error, NoiseContribution, NoiseKind, diffusion_power};
use crate::{
    Mos1Flicker,
    analysis::{jfet, mos1},
    thermal,
};

#[derive(Debug)]
pub(super) struct FetNoise<B> {
    pub bias: B,
    // Drain, common junction terminal (gate or body), source.
    nodes: [usize; 3],
    series: [f64; 2],
    thermal: f64,
    channel: f64,
    flicker: Option<Flicker>,
    junctions: [(NoiseKind, f64); 2],
}

fn junction(v: f64, saturation: f64, vt: f64) -> f64 {
    diffusion_power(saturation, saturation * (v / vt).exp_m1()).sqrt()
}

impl<'a, 'm> FetNoise<jfet::Bias<'a, 'm>> {
    pub fn jfet(bias: jfet::Bias<'a, 'm>) -> Result<Self, Error> {
        let model = bias.model;
        let thermal = 4. * thermal::BOLTZMANN * model.kelvin;
        let channel = (thermal * noise_conductance(&bias)?).sqrt();
        let vt = model.gate_voltage_scale();
        let [gs, gd] = if model.emission.to_bits() == 1_f64.to_bits() {
            bias.voltage
                .map(|v| junction(v, model.saturation_current, vt))
        } else if bias.voltage.iter().all(|v| v.abs() <= f64::EPSILON * vt) {
            [(thermal * (model.saturation_current / vt)).sqrt(); 2]
        } else {
            return Err(Error::UnsupportedNoise(
                bias.name.into(),
                "biased JFET gate requires N=1",
            ));
        };
        let flicker = super::flicker_at_one_hz(
            model.flicker_coefficient,
            model.flicker_exponent,
            model.evaluate(bias.voltage)?.current,
        );
        Self {
            nodes: bias.nodes,
            series: [model.rd, model.rs],
            thermal,
            bias,
            channel,
            flicker: flicker.map(|density| Flicker {
                density,
                frequency_exponent: 1.,
            }),
            junctions: [(NoiseKind::GateSource, gs), (NoiseKind::GateDrain, gd)],
        }
        .checked()
    }
}

impl<'a, 'm> FetNoise<mos1::Bias<'a, 'm>> {
    pub fn mos1(bias: mos1::Bias<'a, 'm>) -> Result<Self, Error> {
        let model = bias.model.common();
        let [drain, _, source, body] = bias.nodes;
        let [_, vds, vbs] = bias.voltage;
        let [id, is] = model.saturation();
        let vt = thermal::voltage(model.kelvin);
        let thermal = 4. * thermal::BOLTZMANN * model.kelvin;
        let point = bias.model.evaluate(bias.voltage);
        // Local conductivity h(u) = beta_eff * u. For overdrive U and
        // endpoint ratio r = max(0, 1 - |Vds|/U), cancel common factors
        // in ∫h²du/∫hdu to avoid 0/0 at equilibrium and near pinch-off.
        let u = point.overdrive;
        let conductance = if matches!(bias.model, mos1::Model::Two(_) | mos1::Model::Three(_)) {
            (2. / 3.) * point.gains[0].abs()
        } else if u > 0. {
            let r = 1. - (vds.abs() / u).min(1.);
            let beta = model.beta() * model.lambda.mul_add(vds.abs(), 1.);
            beta * u * ((2. / 3.) * (1. + r * r / (1. + r)))
        } else {
            0.
        };
        Self {
            nodes: [drain, body, source],
            series: model.series(),
            thermal,
            channel: (thermal * conductance).sqrt(),
            flicker: Flicker::mos1(bias.model, point.current, point.gains[0]),
            bias,
            junctions: [
                (NoiseKind::BodySource, junction(vbs, is, vt)),
                (NoiseKind::BodyDrain, junction(vbs - vds, id, vt)),
            ],
        }
        .checked()
    }
}

#[derive(Debug, Clone, Copy)]
struct Flicker {
    // Current amplitude density at 1 Hz and the exponent of frequency in power.
    density: f64,
    frequency_exponent: f64,
}

impl Flicker {
    fn mos1(channel: mos1::Model<'_>, current: f64, gm: f64) -> Option<Self> {
        let model = channel.common();
        if model.flicker_coefficient == 0. {
            return None;
        }
        let law = model.flicker_law?;
        let geometry = model.geometry;
        let m = geometry.multiplier;
        let length = model.length();
        let width = match law {
            Mos1Flicker::Length => length,
            _ => geometry.width,
        };
        // Bias exposes the sum of M channels, excluding body diodes.
        // Apply the nonlinear law to one channel and add independent powers.
        let (amplitude, frequency_exponent) = match law {
            Mos1Flicker::SpiceSharp => {
                // Both laws use total channel current. Level 3 uses the
                // unadjusted area of one finger in the denominator.
                let area_root = if let mos1::Model::Three(mos) = channel {
                    let [w, l] = mos.noise_dimensions();
                    w.sqrt() * l.sqrt()
                } else {
                    m.sqrt() * width.sqrt() * length.sqrt()
                };
                return Some(Self {
                    density: model.flicker_coefficient.sqrt()
                        * current.abs().powf(0.5 * model.flicker_exponent)
                        / (area_root * model.oxide()),
                    frequency_exponent: 1.,
                });
            }
            Mos1Flicker::Length | Mos1Flicker::Area => {
                ((current.abs() / m).powf(0.5 * model.flicker_exponent), 1.)
            }
            Mos1Flicker::Transconductance => (gm.abs() / m, model.flicker_exponent),
        };
        let root_capacitance = width.sqrt() * length.sqrt() * model.oxide().sqrt();
        Some(Self {
            density: model.flicker_coefficient.sqrt() * m.sqrt() * amplitude / root_capacitance,
            frequency_exponent,
        })
    }

    fn at(self, hz: f64) -> f64 {
        if self.density == 0. {
            return 0.;
        }
        self.density * hz.powf(-0.5 * self.frequency_exponent)
    }
}

impl<B> FetNoise<B> {
    fn checked(self) -> Result<Self, Error> {
        if !self.channel.is_finite()
            || self.flicker.is_some_and(|f| !f.density.is_finite())
            || self.junctions.iter().any(|(_, g)| !g.is_finite())
        {
            return Err(Error::NonFinite);
        }
        Ok(self)
    }
    pub fn contribute<'a>(
        &self,
        device: &Device<'a>,
        z: &[C],
        hz: f64,
        result: &mut Vec<NoiseContribution<'a>>,
    ) {
        let [drain, common, source] = self.nodes;
        let mut add = |kind, p: usize, n: usize, current: f64| {
            result.push(NoiseContribution {
                name: device.name,
                kind,
                density: (z[p] - z[n]).norm() * current,
            });
        };
        add(NoiseKind::Channel, drain, source, self.channel);
        if let Some(flicker) = self.flicker {
            add(NoiseKind::Flicker, drain, source, flicker.at(hz));
        }
        for ((kind, density), end) in self.junctions.into_iter().zip([source, drain]) {
            add(kind, common, end, density);
        }
        let [rd, rs] = self.series;
        if rd > 0. {
            add(
                NoiseKind::DrainResistance,
                device.p,
                drain,
                (self.thermal / rd).sqrt(),
            );
        }
        if rs > 0. {
            add(
                NoiseKind::SourceResistance,
                device.n,
                source,
                (self.thermal / rs).sqrt(),
            );
        }
    }
}

// The current integrates local conductivity h over channel potential u.
// Independent local Nyquist sources give a noise conductance ∫h²du/∫hdu.
// Three-point Gauss-Legendre integrates both polynomials exactly (degree
// four at most), without subtracting nearly equal primitives near Vds=0.
// The common interval cancels, so coincident endpoints give h at equilibrium.
fn noise_conductance(bias: &jfet::Bias<'_, '_>) -> Result<f64, Error> {
    let model = bias.model;
    let [gs, gd] = bias.voltage;
    let high = gs.max(gd) - model.vto;
    let low = (gs.min(gd) - model.vto).max(0.);
    if high <= 0. || model.beta == 0. {
        return Ok(0.);
    }
    let tail = 3. * model.tail();
    let local = |u: f64| u * tail.mul_add(u, 2. * model.b);
    if local(high) < 0. {
        return Err(Error::UnsupportedNoise(
            bias.name.into(),
            "negative local channel conductivity",
        ));
    }
    let middle = low.midpoint(high);
    let offset = (high - low) * 0.15_f64.sqrt();
    let samples = [middle - offset, middle, middle + offset].map(local);
    let scale = samples.into_iter().fold(0., f64::max);
    if scale == 0. {
        return Ok(0.);
    }
    let mut first = 0.;
    let mut second = 0.;
    for (value, weight) in samples.into_iter().zip([5., 8., 5.]) {
        let ratio = value / scale;
        first = ratio.mul_add(weight, first);
        second = (ratio * ratio).mul_add(weight, second);
    }
    // Treat channel length modulation as a change of effective length.
    let beta = model.beta * model.lambda.mul_add((gs - gd).abs(), 1.);
    Ok(beta * scale * (second / first))
}
