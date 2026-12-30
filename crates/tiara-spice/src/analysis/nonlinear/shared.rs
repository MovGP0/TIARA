//! Integrating KCL through a jump conserves the signed sum of terminal
//! charges at each node. Contract ideal voltage sources for the solve,
//! then check the original nodes too: an imbalance requires an impulse.
//! A scaled voltage derivative per independent node recovers the finite
//! current of every branch, including those on redundant voltage loops.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Hold, Matrix, Stamps, Terminal};
use crate::matrix::StampTarget;
use std::borrow::Cow;

mod collector;

#[derive(Default)]
pub(super) struct Groups<'a> {
    nodes: BTreeMap<usize, Node>,
    parts: BTreeMap<&'a str, Branch>,
}

struct Node {
    reference: usize,
    rate: usize,
}

struct Branch {
    p: usize,
    n: usize,
    rails: [usize; 2],
    imposed: f64,
    row: usize,
    storage: Storage,
}

enum Storage {
    Base {
        collector: usize,
        polarity: f64,
        target: f64,
        ce_rate: Option<f64>,
        bc_fixed: bool,
    },
    Diode {
        model: crate::DiodeModel,
        target: f64,
        bias: f64,
    },
    Linear {
        cap: f64,
        target: f64,
    },
}

impl<'a> Groups<'a> {
    pub fn new(
        circuit: &Circuit<'a>,
        drive: &Drive<'_>,
        holds: &[Hold],
        labels: &mut Cow<'_, [&'a str]>,
    ) -> Result<Self, Error> {
        let mut result = Self::default();
        if drive.sharing.is_empty() {
            return Ok(result);
        }
        let bases: BTreeMap<_, _> = holds
            .iter()
            .filter_map(|h| match h.terminal {
                Terminal::Bipolar {
                    junction: 0,
                    collector,
                } => Some((labels[h.row], (h, collector))),
                _ => None,
            })
            .collect();
        let rails =
            super::super::rail::Rails::sources(circuit.labels.len(), &circuit.devices, drive);
        for d in &circuit.devices {
            let name = d.name;
            if !drive.sharing.contains(name) {
                continue;
            }
            let (p, n, row, storage) = if let Element::Bipolar(_, model) = d.element {
                let (h, collector) = bases[name];
                let prior = &drive.bipolar[name];
                let target = prior
                    .base_charge
                    .ok_or_else(|| Error::Unknown(name.into()))?;
                (
                    h.p,
                    h.n,
                    h.row,
                    Storage::Base {
                        collector,
                        polarity: model.sign(),
                        target,
                        ce_rate: rails.imposed_rate(drive, collector, h.n)?,
                        bc_fixed: prior.hold[1].is_some(),
                    },
                )
            } else {
                let bias = drive.history(name).re;
                let storage = match d.element {
                    Element::Capacitor(cap) => Storage::Linear {
                        cap,
                        target: cap * bias,
                    },
                    Element::Diode(model) => Storage::Diode {
                        model,
                        target: model.junction(bias)?.charge,
                        bias,
                    },
                    _ => return Err(Error::Unknown(name.into())),
                };
                (d.p, d.n, drive.extra_branches[name], storage)
            };
            result.parts.insert(
                name,
                Branch {
                    p,
                    n,
                    row,
                    storage,
                    rails: [p, n],
                    imposed: 0.,
                },
            );
        }
        let nodes = circuit.charge_nodes(result.parts.values().map(|b| (b.p, b.n)));
        for (&name, b) in &mut result.parts {
            for (pin, sign) in b.rails.iter_mut().zip([1., -1.]) {
                let (rail, reference) = nodes[*pin];
                if *pin != rail {
                    let rate = rails
                        .imposed_rate(drive, *pin, rail)?
                        .ok_or(Error::NonFinite)?;
                    b.imposed = f64::mul_add(sign, rate, b.imposed);
                }
                *pin = rail;
                if rail != reference {
                    result.nodes.entry(rail).or_insert_with(|| {
                        let rate = labels.len();
                        labels.to_mut().push(name);
                        Node { reference, rate }
                    });
                }
            }
        }
        Ok(result)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.parts.contains_key(name)
    }

    fn scales(&self, stamps: &Stamps<'_>) -> Result<BTreeMap<usize, f64>, Error> {
        let mut scales = BTreeMap::new();
        for (&name, branch) in &self.parts {
            if branch.rails[0] == branch.rails[1] {
                continue;
            }
            let c = match branch.storage {
                Storage::Base { .. } => stamps.bipolar[name].base_caps[0],
                Storage::Linear { cap, .. } => cap,
                Storage::Diode { model, bias, .. } => model.junction(bias)?.capacitance,
            };
            for rail in branch.rails {
                *scales.entry(rail).or_insert(0.) += c;
            }
        }
        if scales.values().any(|&v| !v.is_finite() || v <= 0.) {
            return Err(Error::InvalidValue("indeterminate shared BE charge".into()));
        }
        Ok(scales)
    }

    pub fn update(
        &mut self,
        stamps: &Stamps<'_>,
        x: &[C],
        mut failed: Option<&'a str>,
    ) -> Result<Option<&'a str>, Error> {
        for (&name, b) in &mut self.parts {
            if let Storage::Diode { model, bias, .. } = &mut b.storage {
                let v = (x[b.p] - x[b.n]).re;
                let next = model.limit(*bias, v);
                if next.to_bits() != v.to_bits() || (*bias - next).abs() > 1e-13 {
                    failed = Some(name);
                }
                *bias = next;
            }
        }
        if failed.is_some() || self.parts.is_empty() {
            return Ok(failed);
        }
        let mut total = BTreeMap::new();
        let mut physical = BTreeMap::new();
        for (&name, b) in &self.parts {
            let (delta, cap) = match b.storage {
                Storage::Base {
                    polarity, target, ..
                } => {
                    let s = &stamps.bipolar[name];
                    (polarity * (target - s.state.storage().0[0]), s.base_caps[0])
                }
                Storage::Diode {
                    model,
                    target,
                    bias,
                } => {
                    let j = model.junction(bias)?;
                    (target - j.charge, j.capacitance)
                }
                Storage::Linear { cap, target } => {
                    ((-cap).mul_add((x[b.p] - x[b.n]).re, target), cap)
                }
            };
            for (map, [a, z]) in [(&mut total, b.rails), (&mut physical, [b.p, b.n])] {
                if a != z {
                    for (node, charge) in [(a, delta), (z, -delta)] {
                        let sum = map.entry(node).or_insert((0_f64, 0_f64, name));
                        sum.0 += charge;
                        sum.1 += cap.abs();
                    }
                }
            }
        }
        for (residual, scale, name) in total.into_values() {
            if !residual.is_finite() || residual.abs() > 1e-13 * scale {
                return Ok(Some(name));
            }
        }
        for (residual, scale, name) in physical.into_values() {
            if !residual.is_finite() || residual.abs() > 1e-13 * scale {
                return Err(Error::InvalidValue(format!(
                    "{name}: preserving BE charge requires a current impulse through an ideal voltage constraint"
                )));
            }
        }
        Ok(None)
    }

    fn load(
        &self,
        m: &mut Matrix,
        stamps: &Stamps<'_>,
        rates: &BTreeMap<(usize, usize), collector::Rate>,
        scales: &BTreeMap<usize, f64>,
    ) -> Result<(), Error> {
        for (&name, b) in &self.parts {
            let (p, n) = (b.p, b.n);
            let (rhs, cap, slope, offset) = match b.storage {
                Storage::Linear { cap, target } => (target, cap, cap, 0.),
                Storage::Diode {
                    model,
                    target,
                    bias,
                } => {
                    let j = model.junction(bias)?;
                    // The diode row is its total terminal current, including
                    // finite conduction as well as junction displacement.
                    m.add(b.row, p, (-j.conductance).into());
                    m.add(b.row, n, j.conductance.into());
                    (
                        j.capacitance.mul_add(bias, target - j.charge),
                        j.capacitance,
                        j.capacitance,
                        (-j.conductance).mul_add(bias, j.current),
                    )
                }
                Storage::Base {
                    collector,
                    polarity,
                    target,
                    ce_rate,
                    bc_fixed,
                } => {
                    let s = &stamps.bipolar[name];
                    let [be, bc, _, _] = s.state.voltages();
                    let [cap, cross] = s.base_caps;
                    let delta = polarity * (target - s.state.storage().0[0]);
                    let rhs = cross.mul_add(bc, cap.mul_add(be, delta));
                    // Ibe = (Cbe + Ccross) Vbe' - Ccross Vce'.
                    if bc_fixed || cross == 0. {
                        (rhs, cap, cap, 0.)
                    } else {
                        let rate =
                            ce_rate.unwrap_or_else(|| rates[&(collector, n)].load(m, b.row, cross));
                        (rhs, cap, cap + cross, -cross * rate)
                    }
                }
            };
            m.add(p, b.row, C::ONE);
            m.add(n, b.row, -C::ONE);
            m.add(b.row, b.row, C::ONE);
            m.source(b.row, slope.mul_add(b.imposed, offset).into());
            if b.rails[0] == b.rails[1] {
                continue;
            }
            // Each terminal contributes opposite charge to its node.
            // The same incidence signs reconstruct the branch derivative.
            for (rail, sign) in b.rails.into_iter().zip([1., -1.]) {
                let Some(node) = self.nodes.get(&rail) else {
                    continue;
                };
                let scale = scales[&rail];
                let row = node.rate;
                let gain = sign * cap / scale;
                m.add(row, p, gain.into());
                m.add(row, n, (-gain).into());
                if let Storage::Base { collector, .. } = b.storage {
                    let coupling = sign * stamps.bipolar[name].base_caps[1] / scale;
                    m.add(row, p, coupling.into());
                    m.add(row, collector, (-coupling).into());
                }
                m.source(row, (sign * rhs / scale).into());
                m.add(b.row, row, (-sign * slope / scale).into());
            }
        }
        Ok(())
    }
}
