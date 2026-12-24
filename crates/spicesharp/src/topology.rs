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
            Inductor(l) => !dynamic || l == 0.0,
            Element::Line(line) => {
                // Both ports constrain differential voltage. Neither provides
                // the other port with a common-mode reference.
                paths.join(indices[line.far[0]], indices[line.far[1]]);
                false
            }
            Resistor(_) | Element::Diode(_) | Element::Switch(_) => false,
            Element::Mos1(gate, bulk, ref model) => {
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
