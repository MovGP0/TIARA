//! Recover the potential of floating linear subcircuits at fixed storage.
//! At an initial condition or a source edge, replacing inductors by held
//! currents can leave one undetermined voltage per current cutset. KCL must
//! hold for both the currents and their right derivatives (TIARA-klgf.48).
use super::{Circuit, Error, GROUND, Part, Table, eliminate, ends_of};
use std::collections::{BTreeMap, btree_map::Entry};

struct Islands<'a> {
    root: Vec<&'a str>,
    group: BTreeMap<&'a str, usize>,
}

impl<'a> Islands<'a> {
    fn find(parts: &'a [Part]) -> Result<Self, Error> {
        let mut edges: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for part in parts {
            let [from, to] = ends_of(part);
            for (a, b) in [(from, to), (to, from)] {
                let adj = edges.entry(a).or_default();
                if !matches!(part, Part::Current { .. } | Part::Inductor { .. }) {
                    adj.push(b);
                }
            }
        }
        if !edges.contains_key(GROUND) {
            return Err(Error::NoGround);
        }
        let mut group = BTreeMap::new();
        let mut root = Vec::new();
        for start in std::iter::once(GROUND).chain(edges.keys().copied()) {
            if group.contains_key(start) {
                continue;
            }
            let id = root.len();
            root.push(start);
            let mut pending = vec![start];
            while let Some(node) = pending.pop() {
                if let Entry::Vacant(slot) = group.entry(node) {
                    slot.insert(id);
                    pending.extend(edges[node].iter().copied());
                }
            }
        }
        Ok(Self { root, group })
    }

    fn crossing(&self, part: &Part) -> [(usize, f64); 2] {
        let [from, to] = ends_of(part);
        [(self.group[from], 1.), (self.group[to], -1.)]
    }

    fn check_balance<'b>(
        &self,
        currents: impl Iterator<Item = (&'b Part, f64)>,
    ) -> Result<(), Error> {
        let mut balance = vec![(0_f64, 0_f64); self.root.len()];
        for (part, amps) in currents {
            let ports = self.crossing(part);
            if ports[0].0 == ports[1].0 {
                continue;
            }
            for (id, sign) in ports {
                balance[id].0 = sign.mul_add(amps, balance[id].0);
                balance[id].1 += amps.abs();
            }
        }
        for (&node, (net, total)) in self.root.iter().zip(balance).skip(1) {
            if !total.is_finite() || net.abs() > 64. * f64::EPSILON * total {
                return Err(Error::ConflictingPresets(format!(
                    "Inconsistent held currents at {node}: net current is {net} A."
                )));
            }
        }
        Ok(())
    }

    // One temporary voltage reference per island chooses coordinates.
    // Balance was checked above, so none can supply current.
    fn relative(&self, parts: &[Part], pivoting: spicesharp::Pivoting) -> Result<Table, Error> {
        let mut anchored = parts.to_vec();
        anchored.extend(self.root.iter().skip(1).map(|name| Part::Voltage {
            from: (*name).into(),
            to: GROUND.into(),
            volts: 0.,
        }));
        let mut table = crate::linear::configured_bias(&anchored, false, pivoting)?;
        let keep = table.columns.len() - (self.root.len() - 1);
        table.columns.truncate(keep);
        table.rows[0].truncate(keep);
        Ok(table)
    }

    fn offsets(&self, circuit: &Circuit, table: &Table, at: f64) -> Result<Vec<f64>, Error> {
        let coils = circuit
            .parts
            .iter()
            .filter(|part| matches!(part, Part::Inductor { .. }))
            .collect::<Vec<_>>();
        let count = self.root.len() - 1;
        let size = count + coils.len();
        if size > spicesharp::MAX_DENSE_UNKNOWNS {
            return Err(Error::Beyond("too many winding and cutset unknowns".into()));
        }
        let mut matrix = vec![vec![0.; size + 1]; size];
        for (index, wave) in &circuit.drives {
            let part = &circuit.parts[*index];
            if matches!(part, Part::Current { .. }) {
                let ports = self.crossing(part);
                if ports[0].0 == ports[1].0 {
                    continue;
                }
                let slope = wave.right_slope(at);
                for (id, sign) in ports {
                    if id != 0 {
                        matrix[id - 1][size] = (-sign).mul_add(slope, matrix[id - 1][size]);
                    }
                }
            }
        }
        // Unknowns are the island offsets u and winding slopes x.
        // Solve B x = -I' and B^T u - L x = -Vrelative together.
        // Keeping L intact also handles constrained ideal coupling.
        let mut basis = vec![0.; coils.len()];
        let voltage = |node: &str| {
            if node == GROUND {
                Ok(0.)
            } else {
                table
                    .column(&format!("V({node})"))
                    .and_then(|v| v.first().copied())
                    .ok_or(Error::DoesNotSettle)
            }
        };
        for (i, &coil) in coils.iter().enumerate() {
            let row = count + i;
            for (id, sign) in self.crossing(coil) {
                if id != 0 {
                    matrix[id - 1][row] += sign;
                    matrix[row][id - 1] += sign;
                }
            }
            let [from, to] = ends_of(coil);
            matrix[row][size] = voltage(to)? - voltage(from)?;
            if circuit.couplings.is_empty() {
                if let Part::Inductor { henries, .. } = coil {
                    matrix[row][row] = -*henries;
                }
            } else {
                basis[i] = 1.;
                for (j, m) in circuit.couplings.fluxes(&basis)?.into_iter().enumerate() {
                    matrix[row][count + j] = -m;
                }
                basis[i] = 0.;
            }
        }
        let answer = eliminate(matrix, size, circuit.pivoting)?;
        if answer.iter().any(|v| !v.is_finite()) {
            return Err(Error::DoesNotSettle);
        }
        Ok(answer[..count].to_vec())
    }
}

fn supported(circuit: &Circuit) -> bool {
    !circuit.has_device_models()
        && circuit.clamps.is_empty()
        && circuit
            .parts
            .iter()
            .any(|p| matches!(p, Part::Inductor { .. }))
        && circuit.parts.iter().all(|p| {
            matches!(
                p,
                Part::Voltage { .. }
                    | Part::Current { .. }
                    | Part::Resistor { .. }
                    | Part::Inductor { .. }
                    | Part::Capacitor { .. }
            )
        })
}

// An ideal winding cannot change its current instantaneously. Across a
// cutset, subtract left KCL from right KCL: the winding terms cancel,
// so the independent current jumps must sum to zero. Check even when
// the edge is between two output samples.
pub(super) fn check_jump(circuit: &Circuit, at: f64) -> Result<(), Error> {
    if !supported(circuit) {
        return Ok(());
    }
    let mut jumps = circuit
        .drives
        .iter()
        .filter_map(|(index, wave)| {
            let part = &circuit.parts[*index];
            if !matches!(part, Part::Current { .. }) {
                return None;
            }
            let delta = wave.at(at) - wave.approaching(at);
            (delta != 0.).then_some((part, delta))
        })
        .peekable();
    if jumps.peek().is_none() {
        return Ok(());
    }
    Islands::find(&circuit.parts)?.check_balance(jumps)
}

pub(super) fn resolve(circuit: &Circuit, parts: &[Part], at: f64) -> Result<Option<Table>, Error> {
    // Other devices can supply current or tie two islands together.
    // Preserve their normal startup equations.
    if !supported(circuit) {
        return Ok(None);
    }
    let islands = Islands::find(parts)?;
    if islands.root.len() == 1 {
        return Ok(None);
    }
    islands.check_balance(parts.iter().filter_map(|p| match p {
        Part::Current { amps, .. } => Some((p, *amps)),
        _ => None,
    }))?;
    let mut table = islands.relative(parts, circuit.pivoting)?;
    let offsets = islands.offsets(circuit, &table, at)?;
    for (column, value) in table.columns.iter().zip(&mut table.rows[0]) {
        if let Some(node) = column.strip_prefix("V(").and_then(|n| n.strip_suffix(')')) {
            let id = islands.group[node];
            if id != 0 {
                *value += offsets[id - 1];
            }
            if !value.is_finite() {
                return Err(Error::DoesNotSettle);
            }
        }
    }
    Ok(Some(table))
}
