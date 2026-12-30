//! Detect floating nodes and loops of voltage constraints before rounding
//! during factorization can disguise them as small nonzero pivots.
use crate::{Device, Element};

struct Groups(Vec<usize>);

impl Groups {
    fn root(&mut self, mut index: usize) -> usize {
        while self.0[index] != index {
            self.0[index] = self.0[self.0[index]];
            index = self.0[index];
        }
        index
    }

    fn join(&mut self, a: usize, b: usize) -> bool {
        let first = self.root(a);
        let second = self.root(b);
        self.0[first] = second;
        first != second
    }
}

pub fn problem<'a>(
    devices: &[Device<'a>],
    indices: &std::collections::BTreeMap<&str, usize>,
    nodes: &[&'a str],
    storage: Option<&std::collections::BTreeMap<&str, crate::bipolar::Binding>>,
) -> Option<&'a str> {
    use Element::{Capacitor, Cccs, Ccvs, Current, Inductor, Resistor, Vccs, Vcvs, Voltage};
    let dynamic = storage.is_some();
    let mut paths = Groups((0..nodes.len()).collect());
    let mut constraints = Groups((0..nodes.len()).collect());
    for d in devices {
        let fixed = match d.element {
            Voltage(_) | Vcvs(..) | Ccvs(..) => true,
            Element::Transformer(a, b, _) => {
                // Only the differential voltages are coupled. The secondary
                // voltage is not independently fixed by an ideal source.
                paths.join(indices[a], indices[b]);
                false
            }
            Inductor(l) => !dynamic || l == 0.0,
            Element::DistributedLine(far, _) => {
                paths.join(indices[far[0]], indices[far[1]]);
                false
            }
            Element::Line(line) => {
                // Both ports constrain differential voltage. Neither provides
                // the other port with a common-mode reference.
                paths.join(indices[line.far[0]], indices[line.far[1]]);
                false
            }
            Resistor(_) | Element::Custom(_) | Element::Diode(_) | Element::Switch(_) => false,
            Element::Mos1(gate, bulk, ref model)
            | Element::Mos2(
                gate,
                bulk,
                crate::Mos2Model {
                    common: ref model, ..
                },
            )
            | Element::Mos3(
                gate,
                bulk,
                crate::Mos3Model {
                    common: ref model, ..
                },
            ) => {
                paths.join(indices[bulk], d.n);
                if dynamic && model.gate_storage() {
                    paths.join(indices[gate], d.n);
                }
                false
            }
            Element::Bipolar(base, _) | Element::Jfet(base, _) => {
                paths.join(indices[base], d.n);
                if let Some((s, params)) = storage
                    .and_then(|m| m.get(d.name))
                    .and_then(|b| b.substrate)
                    && params.cjs > 0.
                {
                    paths.join(s, d.p);
                }
                false
            }
            Capacitor(c) if dynamic && c > 0.0 => false,
            // Sensing the output terminals makes this source a conductance.
            // A remote control voltage does not constrain the output voltage.
            Vccs(a, b, g)
                if g != 0.0
                    && ((a, b) == (nodes[d.p], nodes[d.n])
                        || (b, a) == (nodes[d.p], nodes[d.n])) =>
            {
                false
            }
            Capacitor(_) | Current(_) | Vccs(..) | Cccs(..) => continue,
        };
        if fixed && !constraints.join(d.p, d.n) {
            return Some(d.name);
        }
        paths.join(d.p, d.n);
    }
    let ground = paths.root(0);
    nodes
        .iter()
        .enumerate()
        .find_map(|(i, &name)| (paths.root(i) != ground).then_some(name))
}

// Across a finite source jump, capacitor voltage and inductor current
// cannot change instantaneously. Check KVL around ideal source/capacitor
// loops and KCL across current source/inductor cutsets before stepping.
pub fn check_jumps(
    circuit: &crate::Circuit<'_>,
    jumps: &[(&str, f64)],
) -> Result<(), crate::Error> {
    use Element::{Capacitor, Current, Inductor, Voltage};
    let size = circuit.nodes.len();
    let mut groups = Groups((0..size).collect());
    let mut edges = vec![Vec::new(); size];
    let mut injections = Vec::new();
    let sharing = circuit.active_sharing();
    for device in &circuit.devices {
        let (p, n) = (device.p, device.n);
        let change = jumps
            .iter()
            .find(|(name, _)| *name == device.name)
            .map_or(0., |&(_, value)| value);
        match device.element {
            Current(_) => {
                injections.push((p, n, change));
            }
            // At a jump a series inductance holds both port currents.
            // A shunt capacitance holds both differential voltages.
            Element::DistributedLine(far, model) => {
                let (a, b) = (circuit.nodes[far[0]], circuit.nodes[far[1]]);
                match model.lumped() {
                    Some(crate::LumpedLine::Series { .. }) => continue,
                    Some(crate::LumpedLine::Shunt { .. }) => {
                        for (x, y) in [(p, n), (a, b)] {
                            edges[x].push((y, 0.));
                            edges[y].push((x, 0.));
                        }
                    }
                    _ => {}
                }
                groups.join(a, b);
                groups.join(p, n);
            }
            Element::Line(line) => {
                groups.join(circuit.nodes[line.far[0]], circuit.nodes[line.far[1]]);
                groups.join(p, n);
            }
            Element::Transformer(a, b, _) => {
                groups.join(circuit.nodes[a], circuit.nodes[b]);
                groups.join(p, n);
            }
            Inductor(l) if l > 0. => (),
            Capacitor(0.) => (),
            _ => {
                groups.join(p, n);
            }
        }
        if matches!(device.element, Voltage(_) | Inductor(0.))
            || (matches!(device.element, Capacitor(c) if c > 0.) && !sharing.contains(device.name))
        {
            edges[n].push((p, change));
            edges[p].push((n, -change));
        }
    }
    let mut balance = vec![(0_f64, 0_f64); size];
    for (p, n, change) in injections {
        let (a, b) = (groups.root(p), groups.root(n));
        if a != b {
            for (node, i) in [(a, change), (b, -change)] {
                balance[node].0 += i;
                balance[node].1 = balance[node].1.max(i.abs());
            }
        }
    }
    if balance
        .iter()
        .any(|&(i, scale)| !i.is_finite() || i.abs() > 64. * f64::EPSILON * scale)
    {
        return Err(crate::Error::InvalidValue(
            "source jump across held inductor currents".into(),
        ));
    }
    let mut potentials = vec![None; size];
    for root in 0..size {
        if potentials[root].is_some() {
            continue;
        }
        let mut stack = vec![(root, 0_f64, 0_f64)];
        while let Some((node, v, scale)) = stack.pop() {
            if let Some((old, previous_scale)) = potentials[node] {
                if f64::abs(v - old) > 64. * f64::EPSILON * scale.max(previous_scale) {
                    return Err(crate::Error::InvalidValue(
                        "source jump across held capacitor voltages".into(),
                    ));
                }
                continue;
            }
            if !f64::is_finite(v) {
                return Err(crate::Error::NonFinite);
            }
            potentials[node] = Some((v, scale));
            for &(next, increment) in &edges[node] {
                stack.push((next, v + increment, scale.max(increment.abs())));
            }
        }
    }
    Ok(())
}

// A path of imposed voltages and held charges fixes an RC port
// voltage during a jump. Dually, removing an LG port that separates
// the network into two current-source/held-flux cutsets fixes its
// inward current. Neither port shares its common-mode reference.
pub fn prescribed_port(
    circuit: &crate::Circuit<'_>,
    name: &str,
    port: usize,
    [p, n]: [&str; 2],
    dual: bool,
) -> bool {
    let mut groups = port_paths(circuit, name, port, dual, None);
    (groups.root(circuit.nodes[p]) == groups.root(circuit.nodes[n])) != dual
}

// During an imposed RC step the singular current travels through the
// ideal voltage path. Removing a sensing source on that path disconnects
// the two terminals. Dually, an LG step gives an unbounded voltage
// between the two islands separated by the prescribed current cutset.
pub fn singular_control<'a>(
    circuit: &crate::Circuit<'a>,
    name: &str,
    port: usize,
    [p, n]: [&str; 2],
    dual: bool,
) -> Option<&'a str> {
    use crate::SwitchControl;
    for d in &circuit.devices {
        let Element::Switch(sw) = d.element else {
            continue;
        };
        let (a, b, omit) = match sw.control {
            SwitchControl::Voltage(a, b) if dual => (a, b, None),
            SwitchControl::Current(sensor) if !dual => (p, n, Some(sensor)),
            _ => continue,
        };
        let mut paths = port_paths(circuit, name, port, dual, omit);
        if paths.root(circuit.nodes[a]) != paths.root(circuit.nodes[b]) {
            return Some(d.name);
        }
    }
    None
}

pub mod connected;
mod storage;
pub use storage::StoragePath;

// For LG use inductors spanning the two islands of the imposed
// current cutset. The sign follows the device pins.
pub fn storage_path(
    circuit: &crate::Circuit<'_>,
    name: &str,
    port: usize,
    [p, n]: [&str; 2],
    dual: bool,
) -> Option<StoragePath> {
    if !dual {
        return StoragePath::capacitive(circuit, circuit.nodes[p], circuit.nodes[n]);
    }
    let mut result = Vec::new();
    for (index, d) in circuit.devices.iter().enumerate() {
        if !matches!(d.element, Element::Inductor(l) if l > 0.) {
            continue;
        }
        let mut paths = port_paths(circuit, name, port, dual, Some(d.name));
        let a = paths.root(circuit.nodes[p]);
        let b = paths.root(circuit.nodes[n]);
        let pair = (paths.root(d.p), paths.root(d.n));
        if a != b && (pair == (a, b) || pair == (b, a)) {
            result.push((index, if pair == (a, b) { 1. } else { -1. }));
        }
    }
    (!result.is_empty()).then_some(StoragePath::Fixed(result))
}

fn port_paths(
    circuit: &crate::Circuit<'_>,
    name: &str,
    port: usize,
    dual: bool,
    omit: Option<&str>,
) -> Groups {
    use Element::{Capacitor, Current, DistributedLine, Inductor, Line, Voltage};
    let mut groups = Groups((0..circuit.nodes.len()).collect());
    for d in &circuit.devices {
        if omit == Some(d.name) {
            continue;
        }
        match d.element {
            Voltage(_) | Inductor(0.) => (),
            Capacitor(c) if c > 0. => (),
            // At a jump only the intrinsic junction voltage is held.
            // A series resistor lets the external voltage change.
            Element::Diode(m) if m.stores_charge() && m.resistance == 0. => (),
            Current(_) | Inductor(_) | Capacitor(_) => continue,
            DistributedLine(far, model) => {
                if matches!(model.lumped(), Some(crate::LumpedLine::Series { .. })) {
                    continue;
                }
                if !dual && !matches!(model.lumped(), Some(crate::LumpedLine::Shunt { .. })) {
                    continue;
                }
                if d.name != name || port != 1 {
                    groups.join(circuit.nodes[far[0]], circuit.nodes[far[1]]);
                }
                if d.name == name && port == 0 {
                    continue;
                }
            }
            Line(line) if dual => {
                groups.join(circuit.nodes[line.far[0]], circuit.nodes[line.far[1]]);
            }
            Element::Transformer(a, b, _) if dual => {
                groups.join(circuit.nodes[a], circuit.nodes[b]);
            }
            _ if !dual => continue,
            _ => (),
        }
        groups.join(d.p, d.n);
    }
    groups
}
