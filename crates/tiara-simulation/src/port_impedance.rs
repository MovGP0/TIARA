use std::collections::BTreeMap;

use serde::Serialize;

use super::{
    Complex, Error, Netlist, Part, ac_admittance, eliminate, ends_of, read_netlist,
    stamp_two_terminal,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ComplexQuantity {
    pub real: f64,
    pub imaginary: f64,
    pub magnitude: f64,
    pub phase: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PortImpedance {
    Open,
    Short,
    Finite {
        impedance: ComplexQuantity,
        admittance: ComplexQuantity,
    },
}

impl PortImpedance {
    /// Complex impedance and admittance. A missing quantity represents infinity.
    #[must_use]
    pub const fn quantities(self) -> (Option<ComplexQuantity>, Option<ComplexQuantity>) {
        const ZERO: ComplexQuantity = ComplexQuantity {
            real: 0.0,
            imaginary: 0.0,
            magnitude: 0.0,
            phase: 0.0,
        };
        match self {
            Self::Open => (None, Some(ZERO)),
            Self::Short => (Some(ZERO), None),
            Self::Finite {
                impedance,
                admittance,
            } => (Some(impedance), Some(admittance)),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Admittance {
    nodes: [usize; 2],
    value: Complex,
}

/// Linearized passive test network with independent sources suppressed.
#[derive(Debug)]
pub struct ImpedanceNetwork {
    nodes: BTreeMap<String, usize>,
    branches: Vec<Admittance>,
    neighbors: Vec<Vec<usize>>,
}

impl ImpedanceNetwork {
    /// Builds the network at a single frequency or at DC when frequency is absent.
    ///
    /// # Errors
    /// Refuses unrecognized cards, nonlinear devices and unsupported controlled sources.
    pub fn from_netlist(netlist: &Netlist, frequency: Option<f64>) -> Result<Self, Error> {
        Self::build(netlist, frequency, false)
    }

    /// A live meter provides its own test signal. Unlike a small-signal
    /// nodal probe it cannot silently suppress a source in the circuit.
    ///
    /// # Errors
    /// Rejects powered or unsupported circuits and invalid test frequencies.
    pub fn for_active_meter(
        netlist: &Netlist,
        frequency: impl Into<Option<f64>>,
    ) -> Result<Self, Error> {
        Self::build(netlist, frequency.into(), true)
    }

    fn build(netlist: &Netlist, frequency: Option<f64>, active_meter: bool) -> Result<Self, Error> {
        let angular = frequency.map(|hertz| std::f64::consts::TAU * hertz);
        if angular.is_some_and(|value| !value.is_finite() || value <= 0.0) {
            return Err(Error::DoesNotSettle);
        }
        let parts = read_netlist(netlist)?;
        let mut nodes = BTreeMap::new();
        let mut cards = Vec::new();
        for (part, line) in parts.iter().zip(&netlist.lines) {
            if active_meter && matches!(part, Part::Voltage { .. } | Part::Current { .. }) {
                return Err(Error::Beyond(
                    line.split_whitespace().next().unwrap_or(line).to_owned(),
                ));
            }
            let pair = ends_of(part).map(|name| {
                let next = nodes.len();
                *nodes.entry(name.to_owned()).or_insert(next)
            });
            let value = branch_value(part, angular).map_err(|error| {
                if matches!(error, Error::Beyond(_)) {
                    Error::Beyond(line.split_whitespace().next().unwrap_or(line).to_owned())
                } else {
                    error
                }
            })?;
            cards.push((pair, value));
        }
        let mut parents: Vec<_> = (0..nodes.len()).collect();
        for &([a, b], value) in &cards {
            if value.is_none() {
                let a = root(&parents, a);
                let b = root(&parents, b);
                parents[a] = b;
            }
        }
        for node in nodes.values_mut() {
            *node = root(&parents, *node);
        }

        let mut neighbors = vec![Vec::new(); nodes.len()];
        let mut branches = Vec::new();
        for ([a, b], value) in cards {
            let Some(value) = value.filter(|value| *value != Complex::ZERO) else {
                continue;
            };
            let [a, b] = [root(&parents, a), root(&parents, b)];
            if a != b {
                neighbors[a].push(b);
                neighbors[b].push(a);
                branches.push(Admittance {
                    nodes: [a, b],
                    value,
                });
            }
        }
        Ok(Self {
            nodes,
            branches,
            neighbors,
        })
    }

    /// Measures the differential port independently of its common-mode ground.
    ///
    /// # Errors
    /// Refuses a structurally connected network with no usable finite solution.
    pub fn measure(&self, terminals: [Option<&str>; 2]) -> Result<PortImpedance, Error> {
        let [Some(a), Some(b)] = terminals else {
            return Ok(PortImpedance::Open);
        };
        if a == b {
            return Ok(PortImpedance::Short);
        }
        let [Some(&a), Some(&b)] = [self.nodes.get(a), self.nodes.get(b)] else {
            return Ok(PortImpedance::Open);
        };
        if a == b {
            return Ok(PortImpedance::Short);
        }
        let connected = self.reachable(a, None);
        if !connected[b] {
            return Ok(PortImpedance::Open);
        }
        let mut indices = vec![None; connected.len()];
        let mut size = 0;
        for (node, connected) in connected.into_iter().enumerate() {
            if connected && node != b {
                indices[node] = Some(size);
                size += 1;
            }
        }
        let positive = indices[a].ok_or(Error::DoesNotSettle)?;
        match solve_current(self.matrix(&indices, size)?, positive) {
            Ok(value) if value == Complex::ZERO => Ok(PortImpedance::Short),
            Ok(impedance) => finite_port(impedance, reciprocal(impedance)),
            Err(_) => {
                // At a parallel resonance a current drive can be singular.
                // A voltage drive still measures the zero input admittance.
                let admittance = solve_voltage(self.matrix(&indices, size + 1)?, positive)?;
                if admittance == Complex::ZERO {
                    Ok(PortImpedance::Open)
                } else {
                    finite_port(reciprocal(admittance), admittance)
                }
            }
        }
    }

    /// Apply a 1 mA floating DC stimulus, then sample the unloaded sense pair.
    /// Reversing the sense leads reverses the sign of the transfer resistance.
    pub(crate) fn kelvin(
        &self,
        force: [Option<&str>; 2],
        sense: [Option<&str>; 2],
    ) -> Result<PortImpedance, String> {
        const AMPS: f64 = 0.001;
        let pair = |pins: [Option<&str>; 2], label: &str| {
            let [Some(a), Some(b)] = pins.map(|p| p.and_then(|name| self.nodes.get(name).copied()))
            else {
                return Err(format!(
                    "Connect both Kelvin {label} leads to the resistor network"
                ));
            };
            Ok([a, b])
        };
        let [hi, lo] = pair(force, "force")?;
        let [plus, minus] = pair(sense, "sense")?;
        let connected = self.reachable(hi, None);
        if !connected[lo] {
            return Err("Open Kelvin force circuit".into());
        }
        if !connected[plus] || !connected[minus] {
            return Err("Kelvin sense leads must be on the driven network".into());
        }
        if hi == lo || plus == minus {
            return Ok(PortImpedance::Short);
        }
        let mut size = 0;
        let mut indices = vec![None; connected.len()];
        for (node, present) in connected.into_iter().enumerate() {
            if present && node != lo {
                indices[node] = Some(size);
                size += 1;
            }
        }
        let mut matrix = self.matrix(&indices, size).map_err(|why| why.to_string())?;
        matrix[indices[hi].ok_or("Missing Kelvin force channel")?][size] = Complex::of(AMPS);
        let volts = solve_scaled(matrix).map_err(|why| why.to_string())?;
        let at = |node: usize| indices[node].map_or(0.0, |row| volts[row].real);
        let ohms = (at(plus) - at(minus)) / AMPS;
        if ohms == 0.0 {
            return Ok(PortImpedance::Short);
        }
        let z = Complex::of(ohms);
        finite_port(z, reciprocal(z)).map_err(|why| why.to_string())
    }

    /// Index of the first meter whose test signal may interact with another.
    /// Check the entire set, including open ports on otherwise separate islands.
    #[must_use]
    pub fn coupled_meter(&self, ports: &[[Option<&str>; 2]]) -> Option<usize> {
        if ports.len() < 2 {
            return None;
        }
        let mut islands: Vec<_> = (0..self.neighbors.len()).collect();
        for branch in &self.branches {
            let [a, b] = branch.nodes.map(|node| root(&islands, node));
            islands[a] = b;
        }
        // A named wire between two meters can have no passive part on it.
        let mut wires = BTreeMap::new();
        let mut combined = islands.clone();
        let mut closed = Vec::new();
        for (index, &pair) in ports.iter().enumerate() {
            let [Some(left), Some(right)] = pair else {
                continue;
            };
            let [a, b] = [left, right].map(|name| {
                self.nodes.get(name).copied().unwrap_or_else(|| {
                    *wires.entry(name).or_insert_with(|| {
                        let node = islands.len();
                        islands.push(node);
                        combined.push(node);
                        node
                    })
                })
            });
            if a == b {
                continue;
            }
            let island = root(&islands, a);
            if island == root(&islands, b) {
                if closed
                    .iter()
                    .any(|&(other, pair)| other == island && !self.separate_returns([a, b], pair))
                {
                    return Some(index);
                }
                closed.push((island, [a, b]));
            } else {
                // An individually open meter may complete a cycle through
                // other test sources. Join each pair only after this check.
                let [from, to] = [a, b].map(|node| root(&combined, node));
                if from == to {
                    return Some(index);
                }
                combined[from] = to;
            }
        }
        None
    }

    // On one passive island a common return is safe only when removing it
    // leaves no path between the other two terminals.
    fn separate_returns(&self, [a, b]: [usize; 2], [c, d]: [usize; 2]) -> bool {
        for (common, other) in [(a, b), (b, a)] {
            if common == c || common == d {
                let opposite = if common == c { d } else { c };
                return !self.reachable(other, Some(common))[opposite];
            }
        }
        false
    }

    fn reachable(&self, start: usize, excluded: Option<usize>) -> Vec<bool> {
        let mut found = vec![false; self.neighbors.len()];
        found[start] = true;
        let mut pending = vec![start];
        while let Some(node) = pending.pop() {
            for &next in &self.neighbors[node] {
                if Some(next) != excluded && !found[next] {
                    found[next] = true;
                    pending.push(next);
                }
            }
        }
        found
    }

    fn matrix(&self, indices: &[Option<usize>], size: usize) -> Result<Vec<Vec<Complex>>, Error> {
        crate::dc_solver::check_dense_size(size)?;
        let mut matrix = vec![vec![Complex::ZERO; size + 1]; size];
        for branch in &self.branches {
            stamp_two_terminal(
                branch.nodes.map(|node| indices[node]),
                branch.value,
                &mut matrix,
            );
        }
        Ok(matrix)
    }
}

const fn root(parents: &[usize], mut at: usize) -> usize {
    while parents[at] != at {
        at = parents[at];
    }
    at
}

/// A missing admittance represents an ideal short to contract before solving.
fn branch_value(part: &Part, angular: Option<f64>) -> Result<Option<Complex>, Error> {
    let value = match part {
        Part::Voltage { .. }
        | Part::Resistor { ohms: 0.0, .. }
        | Part::Inductor { henries: 0.0, .. } => return Ok(None),
        Part::Inductor { .. } if angular.is_none() => return Ok(None),
        Part::Capacitor { .. } if angular.is_none() => Complex::ZERO,
        Part::Vccs {
            from,
            to,
            sense_from,
            sense_to,
            gain,
        } if from == sense_from && to == sense_to => {
            // Native saved ground shunts are written as self-controlled sources.
            Complex::of(*gain)
        }
        Part::Vccs {
            from,
            to,
            sense_from,
            sense_to,
            gain,
        } if from == sense_to && to == sense_from => Complex::of(-gain),
        _ => ac_admittance(part, angular.unwrap_or_default())?.unwrap_or(Complex::ZERO),
    };
    if !value.real.is_finite() || !value.imaginary.is_finite() {
        return Err(Error::DoesNotSettle);
    }
    Ok(Some(value))
}

fn solve_current(mut matrix: Vec<Vec<Complex>>, positive: usize) -> Result<Complex, Error> {
    let size = matrix.len();
    matrix[positive][size] = Complex::of(1.0);
    Ok(solve_scaled(matrix)?[positive])
}

fn solve_voltage(mut matrix: Vec<Vec<Complex>>, positive: usize) -> Result<Complex, Error> {
    let size = matrix.len();
    let drive = size - 1;
    matrix[positive][drive] = Complex::of(1.0);
    matrix[drive][positive] = Complex::of(1.0);
    matrix[drive][size] = Complex::of(1.0);
    Ok(Complex::ZERO.minus(solve_scaled(matrix)?[drive]))
}

fn solve_scaled(mut matrix: Vec<Vec<Complex>>) -> Result<Vec<Complex>, Error> {
    let size = matrix.len();
    // Scale each equation by its coefficients so a small conductance alone
    // does not trip the common solver's absolute pivot threshold.
    for row in &mut matrix {
        let largest = row[..size]
            .iter()
            .map(|value| value.size())
            .fold(0.0_f64, f64::max);
        if largest == 0.0 || !largest.is_finite() {
            return Err(Error::DoesNotSettle);
        }
        for cell in row {
            cell.real /= largest;
            cell.imaginary /= largest;
        }
    }
    eliminate(matrix, size)
}

fn reciprocal(value: Complex) -> Complex {
    let scale = value.real.abs().max(value.imaginary.abs());
    let real = value.real / scale;
    let imaginary = value.imaginary / scale;
    let norm_squared = real.mul_add(real, imaginary * imaginary);
    Complex {
        real: (real / norm_squared) / scale,
        imaginary: (-imaginary / norm_squared) / scale,
    }
}

fn finite_port(impedance: Complex, admittance: Complex) -> Result<PortImpedance, Error> {
    let quantity = |value: Complex| {
        let magnitude = value.size();
        if !magnitude.is_finite() {
            return Err(Error::DoesNotSettle);
        }
        Ok(ComplexQuantity {
            real: value.real,
            imaginary: value.imaginary,
            magnitude,
            phase: value.angle(),
        })
    };
    Ok(PortImpedance::Finite {
        impedance: quantity(impedance)?,
        admittance: quantity(admittance)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck(lines: &[&str]) -> Netlist {
        Netlist {
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            ..Netlist::default()
        }
    }

    #[test]
    fn dense_limit_only_counts_the_measured_island() -> Result<(), String> {
        let mut circuit = deck(&["Rsmall a b 2k"]);
        for i in 0..=tiara_spice::MAX_DENSE_UNKNOWNS {
            circuit.lines.push(format!("R{i} p{i} common 1k"));
        }
        let graph =
            ImpedanceNetwork::for_active_meter(&circuit, None).map_err(|e| e.to_string())?;
        let large = [Some("p0"), Some("common")];
        assert!(
            matches!(graph.measure(large), Err(Error::Beyond(reason)) if reason.contains("dense solver limit"))
        );
        assert!(
            graph
                .kelvin(large, large)
                .unwrap_err()
                .contains("dense solver limit")
        );

        let small = [Some("a"), Some("b")];
        for result in [
            graph.measure(small).map_err(|e| e.to_string())?,
            graph.kelvin(small, small)?,
        ] {
            let PortImpedance::Finite { impedance, .. } = result else {
                panic!("expected the isolated resistor");
            };
            assert!((impedance.real - 2000.).abs() < 1e-10);
        }
        Ok(())
    }

    #[test]
    fn dense_limit_counts_the_resonant_voltage_drive_branch() -> Result<(), Error> {
        // At resonance the first current-drive equation cancels exactly.
        // The extra voltage-drive branch then exceeds the matrix budget.
        let mut circuit = deck(&["L1 p n 1", "C1 p n 1"]);
        for i in 1..tiara_spice::MAX_DENSE_UNKNOWNS {
            circuit.lines.push(format!("R{i} n load{i} 1k"));
        }
        let graph = ImpedanceNetwork::from_netlist(&circuit, Some(std::f64::consts::TAU.recip()))?;
        let error = graph.measure([Some("p"), Some("n")]).unwrap_err();
        assert_eq!(
            error,
            Error::from(tiara_spice::Error::TooLarge(
                tiara_spice::MAX_DENSE_UNKNOWNS + 1
            ))
        );
        Ok(())
    }

    #[test]
    fn native_loss_branches_preserve_terminal_impedance_and_real_power() -> Result<(), Error> {
        // At omega=1000, Xc=-1000 ohms and Xl=10 ohms. Test both lead
        // orientations and calculate dissipation independently at 2 V RMS.
        for (cards, real, imaginary, watts) in [
            (
                ["C1 a 0 1u", "R_TIARA_RPAR_7 a 0 1k"],
                500.0,
                -500.0,
                4.0 / 1000.0,
            ),
            (
                ["L1 tiara_rser_7 0 10m", "R_TIARA_RSER_7 a tiara_rser_7 5"],
                5.0,
                10.0,
                4.0 * 5.0 / (25.0 + 100.0),
            ),
        ] {
            let graph =
                ImpedanceNetwork::for_active_meter(&deck(&cards), 1000.0 / std::f64::consts::TAU)?;
            for terminals in [[Some("a"), Some("0")], [Some("0"), Some("a")]] {
                let PortImpedance::Finite {
                    impedance,
                    admittance,
                } = graph.measure(terminals)?
                else {
                    panic!("expected finite impedance for {cards:?}");
                };
                assert!((impedance.real - real).abs() < 1e-10);
                assert!((impedance.imaginary - imaginary).abs() < 1e-10);
                let power = 2.0_f64.powi(2) * admittance.real;
                assert!((power - watts).abs() < 1e-12);
            }
        }
        Ok(())
    }

    #[test]
    fn active_meter_rejects_power_and_distinguishes_shared_returns_from_coupling()
    -> Result<(), Error> {
        for source in ["V1 a 0 DC 3", "I1 b 0 DC 1"] {
            let powered = deck(&[source, "R1 a b 10"]);
            assert!(matches!(
                ImpedanceNetwork::for_active_meter(&powered, 50.0),
                Err(Error::Beyond(_))
            ));
        }
        let left = [Some("a"), Some("0")];
        let right = [Some("0"), Some("b")];
        let separate = [Some("c"), Some("d")];
        for bridge in [false, true] {
            let mut cards = vec!["L1 a 0 3m", "R1 b 0 4k", "C1 c d 1u"];
            if bridge {
                cards.push("R2 a b 1k");
            }
            let graph = ImpedanceNetwork::for_active_meter(&deck(&cards), 50.0)?;
            assert_eq!(graph.coupled_meter(&[left, right]), bridge.then_some(1));
            assert_eq!(graph.coupled_meter(&[right, left]), bridge.then_some(1));
            assert_eq!(graph.coupled_meter(&[left, left]), Some(1));
            assert_eq!(graph.coupled_meter(&[left, separate]), None);
            assert_eq!(graph.coupled_meter(&[left, [None, Some("0")]]), None);
        }
        Ok(())
    }

    #[test]
    fn open_ports_cannot_drive_each_other_through_a_loop() -> Result<(), Error> {
        let circuit = deck(&["R1 a b 10", "R2 c d 20", "R3 e f 30"]);
        let graph = ImpedanceNetwork::for_active_meter(&circuit, 1000.0)?;
        let floating = [Some("wire1"), Some("wire2")];
        assert_eq!(graph.coupled_meter(&[floating, floating]), Some(1));
        let ports = [
            [Some("b"), Some("c")],
            [Some("d"), Some("e")],
            [Some("f"), Some("a")],
        ];
        for pair in ports {
            assert_eq!(graph.measure(pair)?, PortImpedance::Open);
        }
        assert_eq!(graph.coupled_meter(&ports[..2]), None);
        assert_eq!(graph.coupled_meter(&ports), Some(2));
        assert_eq!(
            graph.coupled_meter(&[ports[0], [Some("b"), Some("b")], [Some("a"), None]]),
            None
        );
        Ok(())
    }

    #[test]
    fn resistance_is_differential_and_suppresses_independent_sources() -> Result<(), Error> {
        let circuit = deck(&[
            "V1 supply low DC 9 AC 4 25",
            "I1 high low DC 2 AC 8",
            "R1 supply high 3k",
            "R2 high low 6k",
            "L1 low return 1m",
            "C1 high low 1u",
            "R3 island-a island-b 5",
        ]);
        let original = circuit.clone();
        let network = ImpedanceNetwork::from_netlist(&circuit, None)?;
        let PortImpedance::Finite {
            impedance,
            admittance,
        } = network.measure([Some("high"), Some("return")])?
        else {
            return Err(Error::DoesNotSettle);
        };
        let resistance: f64 = 1.0 / (1.0 / 3000.0 + 1.0 / 6000.0);
        assert!((impedance.real - resistance).abs() < 1e-10);
        assert!((admittance.real - resistance.recip()).abs() < 1e-15);
        assert!(impedance.imaginary.abs() < 1e-14);
        assert_eq!(circuit, original);
        Ok(())
    }

    #[test]
    fn parallel_rc_reports_both_complex_quantities() -> Result<(), Error> {
        let circuit = deck(&["R1 p n 20", "C1 p n 5u"]);
        let frequency = 20_000.0;
        let network = ImpedanceNetwork::from_netlist(&circuit, Some(frequency))?;
        let PortImpedance::Finite {
            impedance,
            admittance,
        } = network.measure([Some("p"), Some("n")])?
        else {
            return Err(Error::DoesNotSettle);
        };
        let conductance: f64 = 20.0_f64.recip();
        let susceptance = std::f64::consts::TAU * frequency * 5e-6;
        let denominator = conductance.hypot(susceptance).powi(2);
        assert!((admittance.real - conductance).abs() < 1e-12);
        assert!((admittance.imaginary - susceptance).abs() < 1e-12);
        assert!((impedance.real - conductance / denominator).abs() < 1e-12);
        assert!((impedance.imaginary + susceptance / denominator).abs() < 1e-12);
        assert!((impedance.phase + susceptance.atan2(conductance).to_degrees()).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn dc_open_short_and_high_resistance_remain_distinct() -> Result<(), Error> {
        let circuit = deck(&["R1 p n 1e15", "R2 n short 0", "C1 n open 1u"]);
        let network = ImpedanceNetwork::from_netlist(&circuit, None)?;
        assert_eq!(
            network.measure([Some("n"), Some("short")])?,
            PortImpedance::Short
        );
        assert_eq!(
            network.measure([Some("n"), Some("open")])?,
            PortImpedance::Open
        );
        assert_eq!(network.measure([Some("p"), None])?, PortImpedance::Open);
        let PortImpedance::Finite { impedance, .. } = network.measure([Some("p"), Some("n")])?
        else {
            return Err(Error::DoesNotSettle);
        };
        assert!((impedance.real / 1e15 - 1.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn ideal_parallel_and_series_resonance_have_opposite_port_limits() -> Result<(), Error> {
        let frequency = Some(std::f64::consts::TAU.recip());
        let parallel = ImpedanceNetwork::from_netlist(&deck(&["L1 p n 1", "C1 p n 1"]), frequency)?;
        assert_eq!(
            parallel.measure([Some("p"), Some("n")])?,
            PortImpedance::Open
        );
        let series =
            ImpedanceNetwork::from_netlist(&deck(&["L1 p mid 1", "C1 mid n 1"]), frequency)?;
        assert_eq!(
            series.measure([Some("p"), Some("n")])?,
            PortImpedance::Short
        );
        Ok(())
    }

    #[test]
    fn nonlinear_port_names_the_part() {
        let circuit = deck(&["R1 p n 1k", "Dload p n D"]);
        assert_eq!(
            ImpedanceNetwork::from_netlist(&circuit, None).unwrap_err(),
            Error::Beyond("Dload".into())
        );
    }
}
