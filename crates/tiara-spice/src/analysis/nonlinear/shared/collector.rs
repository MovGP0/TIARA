//! Right derivative of Vce at a shared charge edge. The voltage solve
//! already contains the circuit Jacobian at the current Newton bias.
//! Differentiate it with one prescribed slope per independent storage node.
//! Its adjoint expresses Vce' as an affine function of the finite branch
//! currents, so their split and the voltage slopes are solved together.
use super::super::Constraints;
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Matrix, Stamps, Storage};
use crate::matrix::StampTarget;

#[derive(Default)]
pub(super) struct Rate {
    constant: f64,
    terms: Vec<(usize, f64)>,
}

impl Rate {
    pub(super) fn load(&self, matrix: &mut Matrix, row: usize, cross: f64) -> f64 {
        for &(col, gain) in &self.terms {
            matrix.add(row, col, (cross * gain).into());
        }
        self.constant
    }
}

impl Constraints<'_, '_> {
    pub(in crate::analysis::nonlinear) fn load_sharing(
        &self,
        matrix: &mut Matrix,
        circuit: &Circuit<'_>,
        drive: &Drive<'_>,
        stamps: &Stamps<'_>,
    ) -> Result<(), Error> {
        let mut rates = BTreeMap::new();
        let scales = self.sharing.scales(stamps)?;
        for (&name, branch) in &self.sharing.parts {
            if let Storage::Base {
                collector,
                ce_rate: None,
                bc_fixed: false,
                ..
            } = branch.storage
                && stamps.bipolar[name].base_caps[1] != 0.
            {
                let emitter = branch.n;
                // Several transistors can share both the load
                // and the emitter. They need only one adjoint solve.
                let std::collections::btree_map::Entry::Vacant(slot) =
                    rates.entry((collector, emitter))
                else {
                    continue;
                };
                let weights = self
                    .sensitivity(matrix.clone(), circuit, collector, emitter)
                    .map_err(|err| match err {
                        Error::Singular(_) => ambiguous(name, "singular derivative constraints"),
                        other => other,
                    })?;
                let mut rate = Rate::default();
                for (&rail, node) in &self.sharing.nodes {
                    rate.terms
                        .push((node.rate, weights[node.rate].re / scales[&rail]));
                }
                rate.forcing(circuit, drive, &self.sharing, &weights, name)?;
                slot.insert(rate);
            }
        }
        self.sharing.load(matrix, stamps, &rates, &scales)
    }

    fn sensitivity(
        &self,
        mut tangent: Matrix,
        circuit: &Circuit<'_>,
        collector: usize,
        emitter: usize,
    ) -> Result<Vec<C>, Error> {
        // The independent storage voltage differences span the same KCL
        // space as all branch currents. Park the redundant current rows.
        for (&rail, node) in &self.sharing.nodes {
            tangent.branch(rail, node.reference, node.rate);
        }
        for branch in self.sharing.parts.values() {
            tangent.add(branch.row, branch.row, C::ONE);
        }
        let weights = tangent.adjoint(
            &self.labels,
            collector,
            emitter,
            circuit.pivoting,
            circuit.matrix_execution.as_ref(),
        )?;
        for hold in &self.holds {
            if weights[hold.row] != C::ZERO {
                return Err(ambiguous(
                    self.labels[hold.row],
                    "independent junction derivative",
                ));
            }
        }
        Ok(weights)
    }
}

fn ambiguous(name: &str, detail: &str) -> Error {
    Error::InvalidValue(format!(
        "{name}: ambiguous collector slope for shared BE charge ({detail})"
    ))
}

impl Rate {
    fn forcing(
        &mut self,
        circuit: &Circuit<'_>,
        drive: &Drive<'_>,
        groups: &super::Groups<'_>,
        weights: &[C],
        name: &str,
    ) -> Result<(), Error> {
        // Multiply each differentiated right-hand side by its adjoint
        // weight. Newton intercepts are not physical time-dependent sources.
        for d in &circuit.devices {
            let difference = weights[d.p].re - weights[d.n].re;
            match d.element {
                Element::Voltage(_) if weights[circuit.branches[d.name]] != C::ZERO => {
                    let gain = weights[circuit.branches[d.name]].re;
                    self.constant = gain.mul_add(drive.right_slope(d.name)?, self.constant);
                }
                Element::Current(_) if difference != 0. => {
                    self.constant =
                        (-difference).mul_add(drive.right_slope(d.name)?, self.constant);
                }
                Element::Capacitor(cap) if cap > 0. && !groups.contains(d.name) => {
                    if let Some(&row) = drive.extra_branches.get(d.name) {
                        self.terms.push((row, weights[row].re / cap));
                    } else if difference != 0. {
                        return Err(ambiguous(name, d.name));
                    }
                }
                Element::Diode(model) if model.stores_charge() && !groups.contains(d.name) => {
                    if let Some(&row) = drive.extra_branches.get(d.name) {
                        // V' - Rs I' = (I - Iconduction) / Cjunction.
                        let junction = model.junction(drive.history(d.name).re)?;
                        if weights[row] != C::ZERO {
                            if junction.capacitance <= 0. {
                                return Err(ambiguous(name, d.name));
                            }
                            let gain = weights[row].re / junction.capacitance;
                            self.constant = (-gain).mul_add(junction.current, self.constant);
                            self.terms.push((row, gain));
                        }
                    } else if difference != 0. {
                        return Err(ambiguous(name, d.name));
                    }
                }
                Element::Inductor(l) if l > 0. => {
                    let gain = weights[circuit.branches[d.name]].re;
                    if drive.hold_storage {
                        // The differentiated total flux equals terminal voltage.
                        self.terms.extend([(d.p, gain), (d.n, -gain)]);
                    } else if gain != 0. {
                        return Err(ambiguous(name, d.name));
                    }
                }
                Element::Line(_) | Element::DistributedLine(..) => {
                    let row = circuit.branches[d.name];
                    if weights[row] != C::ZERO || weights[row + 1] != C::ZERO {
                        return Err(ambiguous(name, d.name));
                    }
                }
                Element::Bipolar(base, model) => {
                    // The edge freezes delayed transport and iterates RB
                    // as a resistance. Neither supplies a time derivative.
                    let [c, b, e] = circuit.bipolar_nodes[d.name];
                    let delayed = circuit.dynamics.get(d.name).is_some_and(|p| p.delay() > 0.);
                    let variable = model
                        .minimum_base_resistance
                        .is_some_and(|r| r < model.base_resistance);
                    if (delayed && weights[c] != weights[e])
                        || (variable && weights[b] != weights[circuit.nodes[base]])
                    {
                        return Err(ambiguous(name, d.name));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
