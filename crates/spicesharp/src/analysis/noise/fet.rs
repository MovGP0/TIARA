//! Gradual-channel, low-frequency FET noise. Sources connect to physical
//! intrinsic nodes even when the channel conducts in reverse.
use super::{C, Device, Error, NoiseContribution, NoiseKind, THERMAL, diffusion_power};
use crate::{
    analysis::{jfet, mos1},
    diode::VT,
};

#[derive(Debug)]
pub(super) struct FetNoise<B> {
    pub bias: B,
    // Drain, common junction terminal (gate or body), source.
    nodes: [usize; 3],
    series: [f64; 2],
    channel: f64,
    flicker: Option<f64>,
    junctions: [(NoiseKind, f64); 2],
}

fn junction(v: f64, saturation: f64) -> f64 {
    let power = if v.abs() <= f64::EPSILON * VT {
        THERMAL * (saturation / VT)
    } else {
        diffusion_power(v, saturation * (v / VT).exp_m1())
    };
    power.sqrt()
}

impl<'a, 'm> FetNoise<jfet::Bias<'a, 'm>> {
    pub fn jfet(bias: jfet::Bias<'a, 'm>) -> Result<Self, Error> {
        let model = bias.model;
        let channel = (THERMAL * noise_conductance(&bias)?).sqrt();
        let [gs, gd] = bias.voltage.map(|v| junction(v, model.saturation_current));
        let flicker = super::flicker_at_one_hz(
            model.flicker_coefficient,
            model.flicker_exponent,
            model.evaluate(bias.voltage)?.current,
        );
        Self {
            nodes: bias.nodes,
            series: [model.rd, model.rs],
            bias,
            channel,
            flicker,
            junctions: [(NoiseKind::GateSource, gs), (NoiseKind::GateDrain, gd)],
        }
        .checked()
    }
}

impl<'a, 'm> FetNoise<mos1::Bias<'a, 'm>> {
    pub fn mos1(bias: mos1::Bias<'a, 'm>) -> Result<Self, Error> {
        let model = bias.model;
        let [drain, _, source, body] = bias.nodes;
        let [_, vds, vbs] = bias.voltage;
        let [id, is] = model.saturation();
        let point = model.evaluate(bias.voltage);
        // Local conductivity h(u) = beta_eff * u. For overdrive U and
        // endpoint ratio r = max(0, 1 - |Vds|/U), cancel common factors
        // in ∫h²du/∫hdu to avoid 0/0 at equilibrium and near pinch-off.
        let u = point.overdrive;
        let conductance = if u > 0. {
            let r = 1. - (vds.abs() / u).min(1.);
            let beta = model.beta() * model.lambda.mul_add(vds.abs(), 1.);
            beta * u * ((2. / 3.) * (1. + r * r / (1. + r)))
        } else {
            0.
        };
        Self {
            nodes: [drain, body, source],
            series: model.series(),
            bias,
            channel: (THERMAL * conductance).sqrt(),
            flicker: None,
            junctions: [
                (NoiseKind::BodySource, junction(vbs, is)),
                (NoiseKind::BodyDrain, junction(vbs - vds, id)),
            ],
        }
        .checked()
    }
}

impl<B> FetNoise<B> {
    fn checked(self) -> Result<Self, Error> {
        if !self.channel.is_finite() || self.junctions.iter().any(|(_, g)| !g.is_finite()) {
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
            add(NoiseKind::Flicker, drain, source, flicker / hz.sqrt());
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
                (THERMAL / rd).sqrt(),
            );
        }
        if rs > 0. {
            add(
                NoiseKind::SourceResistance,
                device.n,
                source,
                (THERMAL / rs).sqrt(),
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
