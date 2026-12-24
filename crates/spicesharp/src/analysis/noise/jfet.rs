//! Gradual-channel, low-frequency JFET noise. Each fluctuating current
//! enters the intrinsic node pair that carries the corresponding DC current.
use super::{C, Device, Error, NoiseContribution, NoiseKind, THERMAL, diffusion_power};
use crate::{analysis::jfet::Bias, diode::VT};

#[derive(Debug)]
pub(super) struct JfetNoise<'a, 'm> {
    pub bias: Bias<'a, 'm>,
    channel: f64,
    flicker: Option<f64>,
    gates: [f64; 2],
}

impl<'a, 'm> JfetNoise<'a, 'm> {
    pub fn new(bias: Bias<'a, 'm>) -> Result<Self, Error> {
        let model = bias.model;
        let channel = (THERMAL * noise_conductance(&bias)?).sqrt();
        let gates = bias.voltage.map(|v| {
            let power = if v.abs() <= f64::EPSILON * VT {
                THERMAL * (model.saturation_current / VT)
            } else {
                diffusion_power(v, model.saturation_current * (v / VT).exp_m1())
            };
            power.sqrt()
        });
        if !channel.is_finite() || gates.iter().any(|g| !g.is_finite()) {
            return Err(Error::NonFinite);
        }
        let flicker = super::flicker_at_one_hz(
            model.flicker_coefficient,
            model.flicker_exponent,
            model.evaluate(bias.voltage)?.current,
        );
        Ok(Self {
            bias,
            channel,
            flicker,
            gates,
        })
    }

    pub fn contribute(
        &self,
        device: &Device<'a>,
        z: &[C],
        hz: f64,
        result: &mut Vec<NoiseContribution<'a>>,
    ) {
        let [drain, gate, source] = self.bias.nodes;
        let mut add = |kind, p: usize, n: usize, current: f64| {
            result.push(NoiseContribution {
                name: device.name,
                kind,
                density: (z[p] - z[n]).norm() * current,
            });
        };
        add(NoiseKind::Channel, drain, source, self.channel);
        if let Some(flicker) = self.flicker {
            add(NoiseKind::Flicker, drain, source, flicker / hz.sqrt());
        }
        add(NoiseKind::GateSource, gate, source, self.gates[0]);
        add(NoiseKind::GateDrain, gate, drain, self.gates[1]);
        let model = self.bias.model;
        if model.rd > 0. {
            add(
                NoiseKind::DrainResistance,
                device.p,
                drain,
                (THERMAL / model.rd).sqrt(),
            );
        }
        if model.rs > 0. {
            add(
                NoiseKind::SourceResistance,
                device.n,
                source,
                (THERMAL / model.rs).sqrt(),
            );
        }
    }
}

// The current integrates local conductivity h over channel potential u.
// Independent local Nyquist sources give a noise conductance ∫h²du/∫hdu.
// Three-point Gauss-Legendre integrates both polynomials exactly (degree
// four at most), without subtracting nearly equal primitives near Vds=0.
// The common interval cancels, so coincident endpoints give h at equilibrium.
fn noise_conductance(bias: &Bias<'_, '_>) -> Result<f64, Error> {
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
