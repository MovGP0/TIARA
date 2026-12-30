//! Recover the potential of floating linear subcircuits at fixed storage.
//! At an initial condition or a source edge, replacing inductors by held
//! currents can leave one undetermined voltage per current cutset. KCL must
//! hold for both the currents and their right derivatives (TIARA-klgf.48).
use super::{
    BoundLine, Circuit, Error, GROUND, Part, Table, TransientHistory, bound, eliminate, ends_of,
};
use std::collections::{BTreeMap, btree_map::Entry};
use tiara_spice::LumpedLine;

// A single current enters port one and leaves port two. Reversing
// port two lets both its incidence and its differential voltage enter
// the winding equation with the correct sign.
struct Series<'a> {
    branches: [[&'a str; 2]; 2],
    current: f64,
    resistance: f64,
    inductance: f64,
}

fn series_lines<'a>(circuit: &'a Circuit, history: &TransientHistory) -> Vec<Series<'a>> {
    circuit
        .lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let LumpedLine::Series {
                resistance,
                inductance,
            } = line.lumped()?
            else {
                return None;
            };
            let [near, [p, n]] = line.ports();
            Some(Series {
                branches: [near, [n, p]],
                current: history.at(circuit.line_base() + i).value,
                resistance,
                inductance,
            })
        })
        .collect()
}

struct Islands<'a> {
    root: Vec<&'a str>,
    group: BTreeMap<&'a str, usize>,
}

impl<'a> Islands<'a> {
    fn find(parts: &'a [Part], lines: &'a [BoundLine]) -> Result<Self, Error> {
        let mut edges: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut port = |[from, to]: [&'a str; 2], held: bool| {
            for (a, b) in [(from, to), (to, from)] {
                let adj = edges.entry(a).or_default();
                if !held {
                    adj.push(b);
                }
            }
        };
        for part in parts {
            port(
                ends_of(part),
                matches!(part, Part::Current { .. } | Part::Inductor { .. }),
            );
        }
        // A series winding holds both currents. Other line models can
        // supply current within each port, never between their returns.
        for line in lines {
            // Modal windings are internal. Each physical signal exchanges
            // current with the shared return at its own end of the line.
            let pins = line.pins();
            let held = matches!(line.lumped(), Some(LumpedLine::Series { .. }));
            for end in pins.chunks_exact(pins.len() / 2) {
                if let Some((reference, signals)) = end.split_last() {
                    for signal in signals {
                        port([signal, reference], held);
                    }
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

    fn crossing(&self, [from, to]: [&str; 2]) -> [(usize, f64); 2] {
        [(self.group[from], 1.), (self.group[to], -1.)]
    }

    fn check_balance<'b>(
        &self,
        currents: impl Iterator<Item = ([&'b str; 2], f64)>,
    ) -> Result<(), Error> {
        let mut balance = vec![(0_f64, 0_f64); self.root.len()];
        for (pins, amps) in currents {
            let ports = self.crossing(pins);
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
    fn relative(
        &self,
        circuit: &Circuit,
        parts: &[Part],
        history: &mut TransientHistory,
    ) -> Result<Table, Error> {
        let mut anchored = parts.to_vec();
        anchored.extend(self.root.iter().skip(1).map(|name| Part::Voltage {
            from: (*name).into(),
            to: GROUND.into(),
            volts: 0.,
        }));
        let mut table = if circuit.lines.is_empty() {
            crate::linear::configured_bias(&anchored, false, circuit.pivoting)?
        } else {
            // Held line currents are already stamped by the edge solver.
            // Port voltages of delayed lines are invariant to island shifts.
            bound::solve(circuit, &anchored, history, bound::Mode::Edge)?
        };
        if history.waves.singular {
            return Err(Error::Beyond(
                "a singular diffusive step across floating storage islands".into(),
            ));
        }
        let keep = table.columns.len() - (self.root.len() - 1);
        table.columns.truncate(keep);
        table.rows[0].truncate(keep);
        Ok(table)
    }

    fn offsets(
        &self,
        circuit: &Circuit,
        series: &[Series<'_>],
        table: &Table,
        at: f64,
    ) -> Result<Vec<f64>, Error> {
        let coils = circuit
            .parts
            .iter()
            .filter(|part| matches!(part, Part::Inductor { .. }))
            .collect::<Vec<_>>();
        let count = self.root.len() - 1;
        let size = count + coils.len() + series.len();
        if size > tiara_spice::MAX_DENSE_UNKNOWNS {
            return Err(Error::Beyond("too many winding and cutset unknowns".into()));
        }
        let mut matrix = vec![vec![0.; size + 1]; size];
        for (index, wave) in &circuit.drives {
            let part = &circuit.parts[*index];
            if matches!(part, Part::Current { .. }) {
                let ports = self.crossing(ends_of(part));
                if ports[0].0 == ports[1].0 {
                    continue;
                }
                let slope = wave.right_slope(at)?;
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
        let stamp = |matrix: &mut [Vec<f64>],
                     row: usize,
                     pins @ [from, to]: [&str; 2]|
         -> Result<(), Error> {
            for (id, sign) in self.crossing(pins) {
                if id != 0 {
                    matrix[id - 1][row] += sign;
                    matrix[row][id - 1] += sign;
                }
            }
            matrix[row][size] += voltage(to)? - voltage(from)?;
            Ok(())
        };
        for (i, &coil) in coils.iter().enumerate() {
            let row = count + i;
            stamp(&mut matrix, row, ends_of(coil))?;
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
        // V1 - V2 = R I + L dI/dt. Include R I at later edges, even
        // when the applied source has zero slope after the edge.
        for (i, line) in series.iter().enumerate() {
            let row = count + coils.len() + i;
            matrix[row][row] = -line.inductance;
            matrix[row][size] = line.resistance * line.current;
            for pins in line.branches {
                stamp(&mut matrix, row, pins)?;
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
    !circuit.has_nonlinear_models()
        && circuit.clamps.is_empty()
        && (circuit
            .parts
            .iter()
            .any(|p| matches!(p, Part::Inductor { .. }))
            || circuit
                .lines
                .iter()
                .any(|line| matches!(line.lumped(), Some(LumpedLine::Series { .. }))))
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
            if matches!(wave, super::Waveform::Program(_)) {
                // Programs have one value at each time, with no paired edge samples.
                return None;
            }
            let delta = wave.at(at) - wave.approaching(at);
            (delta != 0.).then_some((ends_of(part), delta))
        })
        .peekable();
    if jumps.peek().is_none() {
        return Ok(());
    }
    Islands::find(&circuit.parts, &circuit.lines)?.check_balance(jumps)
}

pub(super) fn resolve(
    circuit: &Circuit,
    parts: &[Part],
    history: &mut TransientHistory,
    at: f64,
) -> Result<Option<Table>, Error> {
    // Other devices can supply current or tie two islands together.
    // Preserve their normal startup equations.
    if !supported(circuit) {
        return Ok(None);
    }
    let islands = Islands::find(parts, &circuit.lines)?;
    if islands.root.len() == 1 {
        return Ok(None);
    }
    let series = series_lines(circuit, history);
    let held = parts.iter().filter_map(|p| match p {
        Part::Current { amps, .. } => Some((ends_of(p), *amps)),
        _ => None,
    });
    let line_currents = series
        .iter()
        .flat_map(|line| line.branches.map(|pair| (pair, line.current)));
    islands.check_balance(held.chain(line_currents))?;
    let mut table = islands.relative(circuit, parts, history)?;
    let offsets = islands.offsets(circuit, &series, &table, at)?;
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
