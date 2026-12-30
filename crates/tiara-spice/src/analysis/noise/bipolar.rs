//! Low-frequency bipolar noise. Electron transfers between the same two
//! terminals share one source even when their net current is zero.
use super::{C, Device, Error, NoiseContribution, NoiseKind, Q};
use crate::{
    BipolarModel,
    analysis::bipolar::{Context, Stamp},
};

#[derive(Debug)]
pub(super) struct BipolarNoise<'m> {
    context: Context<'m>,
    bias: [f64; 4],
    nodes: [usize; 5],
    densities: [f64; 3],
    flicker: Option<f64>,
    leads: [f64; 3],
}

impl<'m> BipolarNoise<'m> {
    pub fn new(
        name: &str,
        nodes: [usize; 5],
        context: Context<'m>,
        dc: &[C],
    ) -> Result<Self, Error> {
        let bias = context.bias(nodes, dc);
        let [be, bc, _, _] = bias;
        let model = context.model;
        if context.dynamics.is_some_and(|p| p.delay() != 0.) {
            return Err(Error::UnsupportedNoise(
                name.into(),
                "bipolar excess phase (PTF with TF)",
            ));
        }
        let point = model.evaluate([be, bc], 1.)?;
        let powers = powers(name, model, [be, bc], point.charge)?;
        if powers.iter().any(|v| !v.is_finite() || *v < 0.) {
            return Err(Error::NonFinite);
        }
        Ok(Self {
            context,
            bias,
            nodes,
            densities: powers.map(f64::sqrt),
            flicker: super::flicker_at_one_hz(
                model.flicker_coefficient,
                model.flicker_exponent,
                point.physical_base_current(),
            ),
            leads: [
                model.collector_resistance,
                point.rb,
                model.emitter_resistance,
            ],
        })
    }

    pub fn stamp(&self, s: C) -> Result<Stamp, Error> {
        Stamp::new(Context { s, ..self.context }, self.bias)
    }

    pub fn contribute<'a>(
        &self,
        device: &Device<'a>,
        z: &[C],
        hz: f64,
        result: &mut Vec<NoiseContribution<'a>>,
    ) {
        let [c, b, e, ext, _] = self.nodes;
        let mut add = |kind, p: usize, n: usize, density: f64| {
            result.push(NoiseContribution {
                name: device.name,
                kind,
                density: (z[p] - z[n]).norm() * density,
            });
        };
        let [ce, be, bc] = self.densities;
        add(NoiseKind::CollectorEmitter, c, e, ce);
        add(NoiseKind::BaseEmitter, b, e, be);
        // A base-collector event removes exactly the current it injects.
        // Subtract the complex transfers before taking the magnitude.
        add(NoiseKind::BaseCollector, b, c, bc);
        if let Some(flicker) = self.flicker {
            add(NoiseKind::Flicker, b, e, flicker / hz.sqrt());
        }
        for ((kind, p, n), r) in [
            (NoiseKind::CollectorResistance, device.p, c),
            (NoiseKind::BaseResistance, ext, b),
            (NoiseKind::EmitterResistance, device.n, e),
        ]
        .into_iter()
        .zip(self.leads)
        {
            if r > 0. {
                add(
                    kind,
                    p,
                    n,
                    (4. * crate::thermal::BOLTZMANN * self.context.model.kelvin / r).sqrt(),
                );
            }
        }
    }
}

// One-sided CE, BE and BC noise powers at the intrinsic junctions.
// The physical rates exclude the numerical shunts in the Newton equations.
fn powers(
    name: &str,
    m: &BipolarModel,
    [be, bc]: [f64; 2],
    charge: f64,
) -> Result<[f64; 3], Error> {
    let unsupported = |why| Error::UnsupportedNoise(name.into(), why);
    let vt = crate::thermal::voltage(m.kelvin);
    let thermal = 4. * crate::thermal::BOLTZMANN * m.kelvin;
    let at_zero = |v: f64| v.abs() <= f64::EPSILON * vt;
    let equilibrium = at_zero(be) && at_zero(bc);
    let is = m.saturation_current;
    let nf = m.forward_emission;
    let nr = m.reverse_emission;
    if equilibrium {
        // Equal emission coefficients make the real equilibrium admittance
        // reciprocal. The three passive slopes then determine all powers.
        if nf.to_bits() != nr.to_bits() {
            return Err(unsupported(
                "nonreciprocal equilibrium (NF differs from NR)",
            ));
        }
        let conductance = is / (nf * vt);
        return Ok([
            thermal * conductance,
            thermal
                * (conductance / m.forward_beta
                    + m.emitter_leakage / (m.emitter_leak_emission * vt)),
            thermal
                * (conductance / m.reverse_beta
                    + m.collector_leakage / (m.collector_leak_emission * vt)),
        ]);
    }

    if nf.to_bits() != 1_f64.to_bits() || nr.to_bits() != 1_f64.to_bits() {
        return Err(unsupported("biased bipolar transport requires NF=NR=1"));
    }
    if m.forward_knee.is_some() || m.reverse_knee.is_some() {
        return Err(unsupported("bipolar high injection (IKF or IKR)"));
    }
    let variable_rb = m
        .minimum_base_resistance
        .is_some_and(|r| r < m.base_resistance)
        && (m.half_resistance_current > 0.
            || m.forward_early.is_some()
            || m.reverse_early.is_some());
    if variable_rb {
        return Err(unsupported("bias-dependent base resistance (RBM)"));
    }

    // Below high injection the Early factor scales both carrier rates.
    // Use their sum, never their difference or the external collector current.
    let f = (be / vt).exp();
    let r = (bc / vt).exp();
    let ce = (2. * Q).mul_add(is * r, 2. * Q * (is * f)) / charge;
    let base = |v: f64, rate: f64, beta: f64, leakage: f64, emission: f64, reason| {
        let excess = if leakage == 0. {
            0.
        } else if at_zero(v) {
            thermal * (leakage / (emission * vt))
        } else if emission.to_bits() == 1_f64.to_bits() {
            2. * Q * leakage * (rate + 1.)
        } else {
            return Err(unsupported(reason));
        };
        Ok((2. * Q * is / beta).mul_add(rate + 1., excess))
    };
    Ok([
        ce,
        base(
            be,
            f,
            m.forward_beta,
            m.emitter_leakage,
            m.emitter_leak_emission,
            "biased emitter leakage (ISE) requires NE=1",
        )?,
        base(
            bc,
            r,
            m.reverse_beta,
            m.collector_leakage,
            m.collector_leak_emission,
            "biased collector leakage (ISC) requires NC=1",
        )?,
    ])
}
