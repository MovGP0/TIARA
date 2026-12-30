//! At a front only the sum of parallel branch charges is fixed.
//! One voltage equation conserves that sum. A common scaled dV/dt
//! unknown determines each finite branch current by the chain rule.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Hold, Matrix, Stamps, Terminal};
use crate::matrix::StampTarget;
use std::borrow::Cow;
use std::collections::BTreeSet;

mod collector;

#[derive(Default)]
pub(super) struct Groups<'a> {
    nodes: Vec<Group<'a>>,
    members: BTreeSet<&'a str>,
}

struct Group<'a> {
    p: usize,
    n: usize,
    rate: usize,
    parts: Vec<Branch<'a>>,
}

struct Branch<'a> {
    name: &'a str,
    row: usize,
    direction: f64,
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
        if !drive.bipolar.values().any(|h| h.base_charge.is_some()) {
            return Ok(result);
        }
        let mut sets = BTreeMap::<_, Vec<Branch<'a>>>::new();
        let rails =
            super::super::rail::Rails::sources(circuit.labels.len(), &circuit.devices, drive);
        for h in holds {
            let Terminal::Bipolar {
                junction: 0,
                collector,
            } = h.terminal
            else {
                continue;
            };
            let name = labels[h.row];
            let prior = &drive.bipolar[name];
            let Some(target) = prior.base_charge else {
                continue;
            };
            let polarity = circuit
                .devices
                .iter()
                .find_map(|d| match d.element {
                    Element::Bipolar(_, model) if d.name == name => Some(model.sign()),
                    _ => None,
                })
                .ok_or_else(|| Error::Unknown(name.into()))?;
            let (pair, direction) = ordered(h.p, h.n);
            sets.entry(pair).or_default().push(Branch {
                name,
                row: h.row,
                direction,
                storage: Storage::Base {
                    collector,
                    polarity,
                    target,
                    ce_rate: rails.imposed_rate(drive.fet_edge.as_ref(), collector, h.n)?,
                    bc_fixed: prior.hold[1].is_some(),
                },
            });
        }
        for d in &circuit.devices {
            let Some(&row) = drive.extra_branches.get(d.name) else {
                continue;
            };
            let (pair, direction) = ordered(d.p, d.n);
            if let Some(parts) = sets.get_mut(&pair) {
                let stored = drive.history(d.name).re;
                let storage = match d.element {
                    Element::Capacitor(cap) => Storage::Linear {
                        cap,
                        target: if drive.hold_storage {
                            cap * stored
                        } else {
                            stored
                        },
                    },
                    Element::Diode(model) if model.resistance == 0. => Storage::Diode {
                        model,
                        target: model.junction(stored)?.charge,
                    },
                    _ => continue,
                };
                parts.push(Branch {
                    name: d.name,
                    row,
                    direction,
                    storage,
                });
            } else if !drive.hold_storage {
                return Err(Error::InvalidValue(format!(
                    "{}: missing parallel BE hold",
                    d.name
                )));
            }
        }
        for ((p, n), parts) in sets {
            if parts.len() < 2 {
                continue;
            }
            let rate = labels.len();
            labels.to_mut().push(parts[0].name);
            result.members.extend(parts.iter().map(|b| b.name));
            result.nodes.push(Group { p, n, rate, parts });
        }
        Ok(result)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.members.contains(name)
    }

    pub fn unsettled(&self, stamps: &Stamps<'_>, x: &[C]) -> Option<&'a str> {
        for g in &self.nodes {
            let v = (x[g.p] - x[g.n]).re;
            let mut residual = 0.;
            let mut scale = 0.;
            for b in &g.parts {
                let (delta, cap) = match b.storage {
                    Storage::Base {
                        polarity, target, ..
                    } => {
                        let s = &stamps.bipolar[b.name];
                        (polarity * (target - s.state.storage().0[0]), s.base_caps[0])
                    }
                    Storage::Diode { model, target } => {
                        let Ok(j) = model.junction(b.direction * v) else {
                            return Some(b.name);
                        };
                        (target - j.charge, j.capacitance)
                    }
                    Storage::Linear { cap, target } => {
                        ((-cap * b.direction).mul_add(v, target), cap)
                    }
                };
                residual = b.direction.mul_add(delta, residual);
                scale += cap.abs();
            }
            if !residual.is_finite() || residual.abs() > 1e-13 * scale {
                return Some(g.parts[0].name);
            }
        }
        None
    }
}

const fn ordered(a: usize, b: usize) -> ((usize, usize), f64) {
    if a < b { ((a, b), 1.) } else { ((b, a), -1.) }
}

impl Group<'_> {
    fn scale(&self, stamps: &Stamps<'_>) -> Result<f64, Error> {
        // The first branch is always a bipolar. Evaluate each shunt
        // at the same signed Newton voltage as its base junction.
        let first = &self.parts[0];
        let bias = first.direction * stamps.bipolar[first.name].state.voltages()[0];
        let mut scale = 0.;
        for b in &self.parts {
            scale += match b.storage {
                Storage::Base { .. } => stamps.bipolar[b.name].base_caps[0],
                Storage::Linear { cap, .. } => cap,
                Storage::Diode { model, .. } => model.junction(b.direction * bias)?.capacitance,
            };
        }
        if !scale.is_finite() || scale <= 0. {
            return Err(Error::InvalidValue(format!(
                "{}: indeterminate shared BE charge",
                self.parts[0].name
            )));
        }
        Ok(scale)
    }

    fn load(
        &self,
        m: &mut Matrix,
        stamps: &Stamps<'_>,
        rates: &BTreeMap<(usize, usize), collector::Rate>,
    ) -> Result<(), Error> {
        let scale = self.scale(stamps)?;
        let first = &self.parts[0];
        let bias = first.direction * stamps.bipolar[first.name].state.voltages()[0];
        m.add(self.rate, self.p, C::ONE);
        m.add(self.rate, self.n, -C::ONE);
        for b in &self.parts {
            let sign = b.direction;
            let (rhs, slope, offset) = match b.storage {
                Storage::Linear { cap, target } => (target, cap, 0.),
                Storage::Diode { model, target } => {
                    let voltage = sign * bias;
                    let j = model.junction(voltage)?;
                    // The diode row is its total terminal current, including
                    // finite conduction as well as junction displacement.
                    let g = sign * j.conductance;
                    m.add(b.row, self.p, (-g).into());
                    m.add(b.row, self.n, g.into());
                    (
                        j.capacitance.mul_add(voltage, target - j.charge),
                        j.capacitance,
                        (-j.conductance).mul_add(voltage, j.current),
                    )
                }
                Storage::Base {
                    collector,
                    polarity,
                    target,
                    ce_rate,
                    bc_fixed,
                } => {
                    let s = &stamps.bipolar[b.name];
                    let [be, bc, _, _] = s.state.voltages();
                    let [cap, cross] = s.base_caps;
                    let delta = polarity * (target - s.state.storage().0[0]);
                    let rhs = cross.mul_add(bc, cap.mul_add(be, delta));
                    let (base, emitter) = if sign > 0. {
                        (self.p, self.n)
                    } else {
                        (self.n, self.p)
                    };
                    let gain = sign * cross / scale;
                    m.add(self.rate, base, gain.into());
                    m.add(self.rate, collector, (-gain).into());
                    // Ibe = (Cbe + Ccross) Vbe' - Ccross Vce'.
                    if bc_fixed || cross == 0. {
                        (rhs, cap, 0.)
                    } else {
                        let rate = ce_rate
                            .unwrap_or_else(|| rates[&(collector, emitter)].load(m, b.row, cross));
                        (rhs, cap + cross, -cross * rate)
                    }
                }
            };
            m.source(self.rate, (sign * rhs / scale).into());
            m.add(self.p, b.row, sign.into());
            m.add(self.n, b.row, (-sign).into());
            m.add(b.row, b.row, C::ONE);
            m.add(b.row, self.rate, (-sign * slope / scale).into());
            m.source(b.row, offset.into());
        }
        Ok(())
    }
}
