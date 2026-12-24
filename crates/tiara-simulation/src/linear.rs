//! Adapt TIARA's validated cards to the MIT Rust port of `SpiceSharp`.
//! Part IDs are local to one solve. TIARA's public columns retain schematic
//! node order and one-based voltage-source ordinals, even for injected probes.

use crate::dc_solver::{DC_INDUCTOR_CONDUCTANCE, Error, Part, ends_of, nodes_of};
use crate::simulator::Table;
use spicesharp::{Circuit, Element, Point};

pub struct Linear<'a> {
    pub circuit: Circuit<'a>,
    pub nodes: Vec<String>,
    pub branches: Vec<&'a str>,
}

pub fn labels(parts: &[Part]) -> Vec<String> {
    (0..parts.len()).map(|i| i.to_string()).collect()
}

// None means the original solver has semantics that the library cannot
// represent. In particular, never silently clamp a TIARA resistor.
fn element(part: &Part) -> Option<Element<'_>> {
    Some(match part {
        Part::Resistor { ohms, .. } if *ohms >= spicesharp::MIN_RESISTANCE => {
            Element::Resistor(*ohms)
        }
        Part::Capacitor { farads, .. } if *farads > 0.0 => Element::Capacitor(*farads),
        Part::Inductor { henries, .. } if *henries > 0.0 => Element::Inductor(*henries),
        Part::Voltage { volts, .. } => Element::Voltage(*volts),
        Part::Current { amps, .. } => Element::Current(*amps),
        Part::Vccs {
            sense_from,
            sense_to,
            gain,
            ..
        } => Element::Vccs(sense_from, sense_to, *gain),
        _ => return None,
    })
}

impl From<spicesharp::Error> for Error {
    fn from(error: spicesharp::Error) -> Self {
        match error {
            spicesharp::Error::MissingGround => Self::NoGround,
            spicesharp::Error::TooLarge(_) => Self::Beyond(error.to_string()),
            spicesharp::Error::Singular(_) | spicesharp::Error::NonFinite => Self::DoesNotSettle,
            _ => Self::Unreadable(error.to_string()),
        }
    }
}

impl<'a> Linear<'a> {
    pub fn new(parts: &'a [Part], names: &'a [String], bias: bool) -> Result<Option<Self>, Error> {
        debug_assert_eq!(parts.len(), names.len());
        let mut devices = Vec::with_capacity(parts.len());
        let mut branches = Vec::new();
        for (part, name) in parts.iter().zip(names) {
            let Some(mut model) = element(part) else {
                return Ok(None);
            };
            if bias && matches!(model, Element::Inductor(_)) {
                // DC in TIARA models even parallel coils as very short wires.
                model = Element::Resistor(DC_INDUCTOR_CONDUCTANCE.recip());
            }
            if matches!(model, Element::Voltage(_)) {
                branches.push(name.as_str());
            }
            let [from, to] = ends_of(part);
            devices.push((name.as_str(), from, to, model));
        }
        let circuit = Circuit::new(devices).map_err(Error::from)?;
        let mut nodes: Vec<_> = nodes_of(parts).into_iter().collect();
        nodes.sort_unstable_by_key(|(_, index)| *index);
        let nodes: Vec<_> = nodes.into_iter().map(|(name, _)| name).collect();
        if nodes.is_empty() {
            return Err(Error::DoesNotSettle);
        }
        Ok(Some(Self {
            circuit,
            nodes,
            branches,
        }))
    }

    pub fn values<T: Copy>(&self, point: &Point<'_, T>) -> Result<Vec<T>, Error> {
        self.nodes
            .iter()
            .map(|node| point.voltage(node))
            .chain(self.branches.iter().map(|name| point.current(name)))
            .collect::<Result<_, _>>()
            .map_err(Error::from)
    }
}

pub fn bias(parts: &[Part]) -> Option<Result<Table, Error>> {
    bias_model(parts, true, false)
}

pub fn bias_with_ideal_coils(parts: &[Part], measure_coils: bool) -> Option<Result<Table, Error>> {
    bias_model(parts, false, measure_coils)
}

fn bias_model(
    parts: &[Part],
    regularize_coils: bool,
    measure_coils: bool,
) -> Option<Result<Table, Error>> {
    let names = labels(parts);
    let model = match Linear::new(parts, &names, regularize_coils) {
        Ok(model) => model?,
        Err(why) => return Some(Err(why)),
    };
    let point = model.circuit.op().map_err(Error::from);
    Some(point.and_then(|point| {
        let mut columns: Vec<_> = model
            .nodes
            .iter()
            .map(|n| format!("V({n})"))
            .chain((1..=model.branches.len()).map(|i| format!("I(V{i})")))
            .collect();
        let mut row = model.values(&point)?;
        if measure_coils {
            // Keep the solved ideal branch current for transient initialization.
            // Voltage across an ideal DC short cannot recover this value.
            let mut coil = 0;
            for (part, name) in parts.iter().zip(&names) {
                if matches!(part, Part::Inductor { .. }) {
                    coil += 1;
                    columns.push(format!("I(L{coil})"));
                    row.push(point.current(name)?);
                }
            }
        }
        Ok(Table {
            columns,
            rows: vec![row],
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dc_solver, spice_netlist::Netlist};

    fn deck(lines: &[&str]) -> Netlist {
        Netlist {
            title: "Linear network".into(),
            lines: lines.iter().map(ToString::to_string).collect(),
            wanting: Vec::new(),
            asking: None,
        }
    }

    #[test]
    fn bias_and_reverse_sweep_keep_order_and_signed_branch_currents() {
        let circuit = deck(&["Vref z 0 2", "R1 z out 1k", "R2 out a 3k", "Vdrive a 0 6"]);
        let parts = dc_solver::read_netlist(&circuit).unwrap();
        let table = bias(&parts).unwrap().unwrap();
        assert_eq!(table.columns, ["V(z)", "V(out)", "V(a)", "I(V1)", "I(V2)"]);
        assert_eq!(table, dc_solver::operating_point(&circuit).unwrap());
        let sweep = dc_solver::dc_sweep(&circuit, "Vdrive", 6.0, -2.0, -2.0).unwrap();
        assert_eq!(sweep.rows.len(), 5);
        for row in sweep.rows {
            let current = (row[0] - 2.0) / 4000.0;
            assert!((row[2] - current.mul_add(1000.0, 2.0)).abs() < 1e-12);
            assert!((row[4] - current).abs() < 1e-14);
            assert!((row[5] + current).abs() < 1e-14);
        }
    }

    #[test]
    fn topology_errors_and_unrepresentable_models_stay_distinct() {
        for line in ["D1 n 0 D", "R1 n 0 -1k", "R1 n 0 0", "R1 n 0 1e-15"] {
            let parts = dc_solver::read_netlist(&deck(&[line])).unwrap();
            assert!(bias(&parts).is_none());
        }
        assert_eq!(
            dc_solver::operating_point(&deck(&["R1 a b 10"])),
            Err(Error::NoGround)
        );
        assert_eq!(
            dc_solver::operating_point(&deck(&["V1 a 0 2", "R1 x y 1k"])),
            Err(Error::DoesNotSettle)
        );
    }
}
