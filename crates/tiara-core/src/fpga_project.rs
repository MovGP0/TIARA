//! Scalar combinational FPGA projects built from the same pin connections
//! used by digital simulation.
//!
//! A stimulus becomes an external input. Its
//! timing, switch position and simulation delays do not become hardware.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;

use crate::ddb_device::Facing;
use crate::digital_solver::Wired;
use crate::fpga_constraints::{
    ConstraintTarget, FpgaDevice, FpgaPin, FpgaPinGroup, FpgaVendor, PinGroupKind, PinMapping,
    generate_fpga_constraints,
};
use crate::logic_gate::{self, Gate, Logic};
use crate::netlist::{self, Net};
use crate::schematic_document::{Document, Id, NoteKind, Part, Point};
use crate::schematic_file::digital::{self, Device, GateModel};
use crate::spice_netlist;
use tiara_format_vhdl::{Design, Mode, Unit};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub name: String,
    pub input: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub vhdl: String,
    pub constraints: String,
}

/// List scalar inputs, then outputs, in stable schematic order.
///
/// # Errors
/// Rejects unsupported parts, invalid connections, feedback and ambiguous names.
pub fn ports(document: &Document) -> Result<Vec<Port>, String> {
    Ok(Circuit::read(document)?.into_ports())
}

/// Check the selected FPGA tool before requesting any physical locations.
///
/// # Errors
/// Rejects invalid circuits and incompatible board assignments.
pub fn ports_for(document: &Document, target: ConstraintTarget) -> Result<Vec<Port>, String> {
    let circuit = Circuit::read(document)?;
    circuit.vendor(target)?;
    Ok(circuit.into_ports())
}

/// Generate the paired files from one checked circuit. Locations must be in
/// the order returned by [`ports`] for this same document.
///
/// # Errors
/// Rejects invalid circuits, identifiers or package pin assignments.
pub fn generate(
    document: &Document,
    target: ConstraintTarget,
    entity: &str,
    locations: &[String],
) -> Result<Project, String> {
    identifier(entity)?;
    let circuit = Circuit::read(document)?;
    if circuit
        .ports
        .iter()
        .any(|(_, port)| port.name.eq_ignore_ascii_case(entity))
    {
        return Err(format!("Entity {entity} conflicts with a port name."));
    }
    Ok(Project {
        constraints: circuit.constraints(target, locations)?,
        vhdl: circuit.vhdl(entity)?,
    })
}

// A basic identifier travels unescaped through VHDL and all three constraint
// syntaxes. Reserve the generated signal prefix and the names used in scope.
fn identifier(name: &str) -> Result<(), String> {
    const RESERVED: &str = "
        abs access after alias all and architecture array assert assume assume_guarantee
        attribute begin block body buffer bus case component configuration constant context
        cover default disconnect downto else elsif end entity exit fairness file for force
        function generate generic group guarded if impure in inertial inout is label library
        linkage literal loop map mod nand new next nor not null of on open or others out
        package parameter port postponed procedure process property protected pure range
        record register reject release rem report restrict restrict_guarantee return rol
        ror select sequence severity shared signal sla sll sra srl strong subtype then to
        transport type unaffected units until use variable vmode vprop vunit wait when
        while with xnor xor view private ieee std_logic std_logic_1164 rtl";
    if !name.starts_with(|c: char| c.is_ascii_alphabetic())
        || name
            .bytes()
            .any(|b| !b.is_ascii_alphanumeric() && b != b'_')
        || name.contains("__")
        || name.ends_with('_')
        || name.to_ascii_lowercase().starts_with("tiara_net_")
        || RESERVED
            .split_ascii_whitespace()
            .any(|word| name.eq_ignore_ascii_case(word))
    {
        return Err(format!("Invalid or reserved VHDL identifier {name:?}."));
    }
    Ok(())
}

fn location(target: ConstraintTarget, text: &str) -> Result<String, String> {
    let uppercase = text.to_ascii_uppercase();
    let intel = target == ConstraintTarget::IntelQsf;
    let name = if intel {
        uppercase.strip_prefix("PIN_").unwrap_or(&uppercase)
    } else {
        &uppercase
    };
    let digits = name.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("Invalid FPGA package pin location {text:?}."));
    }
    Ok(if intel {
        format!("PIN_{name}")
    } else {
        name.to_owned()
    })
}

// The same supported push-pull models and fan-ins as digital timing.
// Open collector/drain outputs require electrical resolution outside this subset.
fn native_gate(kind: GateModel) -> Result<Gate, String> {
    use GateModel::{
        Cmos4001, Cmos4069, Cmos4081, Cmos4082, Cmos40106, Sn74als04, Sn74hc00, Sn74hc02, Sn74hc04,
        Sn74hc08, Sn74hc10, Sn74hc11, Sn74hc20, Sn74hc21, Sn74hc32, Sn74hc86, Sn74hct00, Sn74hct04,
        Sn74hct05, Sn74hct08, Sn74hct32, Sn74ls00, Sn74ls04, Sn74ls08, Sn7400, Sn7402, Sn7404,
        Sn7408, Sn7410, Sn7411, Sn7420, Sn7421, Sn7432, Sn7486, Sn74136,
    };
    let (logic, inputs) = match kind {
        Sn74136 | Sn74hct05 => return Err("unsupported open-collector or open-drain gate".into()),
        Sn7404 | Sn74als04 | Sn74hc04 | Sn74hct04 | Sn74ls04 | Cmos40106 | Cmos4069 => {
            (Logic::Not, 1)
        }
        Sn7408 | Sn74hc08 | Sn74hct08 | Sn74ls08 | Cmos4081 => (Logic::And, 2),
        Sn7411 | Sn74hc11 => (Logic::And, 3),
        Sn7421 | Sn74hc21 | Cmos4082 => (Logic::And, 4),
        Sn7400 | Sn74hc00 | Sn74hct00 | Sn74ls00 => (Logic::Nand, 2),
        Sn7410 | Sn74hc10 => (Logic::Nand, 3),
        Sn7420 | Sn74hc20 => (Logic::Nand, 4),
        Sn7402 | Sn74hc02 | Cmos4001 => (Logic::Nor, 2),
        Sn7432 | Sn74hc32 | Sn74hct32 => (Logic::Or, 2),
        Sn7486 | Sn74hc86 => (Logic::Xor, 2),
    };
    Ok(Gate { logic, inputs })
}

struct Connections {
    pins: BTreeMap<(Id, String), u32>,
    grounds: BTreeSet<u32>,
}

fn ground(document: &Document, part: &Part) -> bool {
    part.kind.eq_ignore_ascii_case("GND")
        && part.registry.is_none()
        && part.catalogue.is_none()
        && !document.is_jumper(part)
}

impl Connections {
    fn new(document: &Document, nets: &[Net]) -> Result<Self, String> {
        let mut wires = Self {
            pins: BTreeMap::new(),
            grounds: BTreeSet::new(),
        };
        for net in nets {
            if net.is_a_bus {
                return Err(format!(
                    "N{} is a bus. FPGA export requires scalar pins.",
                    net.number
                ));
            }
            for (id, name) in &net.pins {
                if wires.pins.insert((*id, name.clone()), net.number).is_some() {
                    return Err(format!("Part #{} has ambiguous pin {name}.", id.number()));
                }
            }
        }
        for part in document
            .parts()
            .iter()
            .filter(|p| !p.hidden && ground(document, p))
        {
            wires.grounds.insert(wires.single(part, None)?);
        }
        Ok(wires)
    }

    fn net(&self, part: &Part, pin: &str) -> Result<u32, String> {
        self.pins
            .get(&(part.id, pin.to_owned()))
            .copied()
            .ok_or_else(|| format!("{} has unconnected pin {pin}.", part.label))
    }

    fn single(&self, part: &Part, expected: Option<&str>) -> Result<u32, String> {
        if let [pin] = part.pins.as_slice()
            && expected.is_none_or(|name| pin.name == name)
        {
            self.net(part, &pin.name)
        } else {
            Err(format!("{} needs a single scalar terminal.", part.label))
        }
    }

    fn source(&self, part: &Part, class: u16) -> Result<u32, String> {
        if digital::single_terminal(class) {
            self.single(
                part,
                Some(if class == digital::HIGH_LOW_SWITCH {
                    "3"
                } else {
                    "1"
                }),
            )
        } else {
            self.referenced(part, "2", "1")
        }
    }

    fn referenced(&self, part: &Part, positive: &str, negative: &str) -> Result<u32, String> {
        if part.pins.len() != 2 || !self.grounds.contains(&self.net(part, negative)?) {
            return Err(format!(
                "{} needs a ground reference at pin {negative}.",
                part.label
            ));
        }
        self.net(part, positive)
    }

    fn gate(&self, part: &Part, gate: Gate) -> Result<Wired, String> {
        let facings: Vec<_> = part.pins.iter().map(|pin| pin.facing).collect();
        let which = match facings.as_slice() {
            [Facing::Left, Facing::Right] => Some(1),
            [Facing::Right, Facing::Left] => Some(0),
            _ => logic_gate::output_pin(&facings),
        }
        .filter(|_| facings.len() - 1 == gate.inputs)
        .ok_or_else(|| format!("{} has missing or ambiguous gate pins.", part.label))?;
        let mut inputs = part
            .pins
            .iter()
            .map(|pin| self.net(part, &pin.name))
            .collect::<Result<Vec<_>, _>>()?;
        let output = inputs.remove(which);
        Ok(Wired {
            part: part.id,
            gate,
            inputs,
            output,
        })
    }
}

#[derive(Default)]
struct Circuit {
    gates: Vec<Wired>,
    fixed: BTreeMap<u32, bool>,
    ports: Vec<(u32, Port)>,
    package: Option<u32>,
}

#[derive(Default)]
struct Terminals {
    sources: Vec<(u32, String)>,
    probes: Vec<(u32, String)>,
    boards: Vec<(u32, String)>,
    outputs: Vec<(u32, String)>,
    assignments: BTreeSet<(u32, u32)>,
}

fn probe_label(label: &str) -> &str {
    label
        .rsplit_once(':')
        .filter(|(_, suffix)| suffix.parse::<u32>().is_ok())
        .map_or(label, |(name, _)| name)
}

impl Circuit {
    fn into_ports(self) -> Vec<Port> {
        self.ports.into_iter().map(|(_, port)| port).collect()
    }

    fn vendor(&self, target: ConstraintTarget) -> Result<FpgaVendor, String> {
        let requested = match target {
            ConstraintTarget::IntelQsf => FpgaVendor::Intel,
            ConstraintTarget::XilinxUcf | ConstraintTarget::XilinxXdc => FpgaVendor::Xilinx,
        };
        // Native package selections identify families, not a universal pin map.
        // Spartan-3AN, Spartan-3 and Basys 3 are Xilinx. DE10-Lite is Intel.
        let actual = match self.package {
            None => requested,
            Some(0 | 2 | 3) => FpgaVendor::Xilinx,
            Some(4) => FpgaVendor::Intel,
            Some(id) => return Err(format!("Unknown FPGA board package {id}.")),
        };
        if actual != requested {
            return Err(format!(
                "The schematic's {actual:?} board is incompatible with {requested:?} constraints."
            ));
        }
        Ok(actual)
    }

    fn read(document: &Document) -> Result<Self, String> {
        if let Some(message) = document.virtual_connection_errors().into_iter().next() {
            return Err(message);
        }
        if document.has_spice_command_data() || document.macro_interface().is_some() {
            return Err(
                "SPICE commands and macro interfaces are unsupported for FPGA synthesis.".into(),
            );
        }
        let nets = netlist::nets(document);
        let wires = Connections::new(document, &nets)?;
        let devices = digital::devices(document)?;
        let mut circuit = Self::default();
        for &net in &wires.grounds {
            circuit.fixed.insert(net, false);
        }
        let mut terminals = Terminals::default();
        for part in document.parts().iter().filter(|p| !p.hidden) {
            if document.macro_body(part.id).is_some() {
                return Err(format!(
                    "{} is a macro. FPGA synthesis requires flat gates.",
                    part.label
                ));
            }
            if document.is_jumper(part) {
                netlist::validate_jumper(part, &nets)?;
            } else if !ground(document, part) {
                circuit
                    .add(
                        document,
                        &wires,
                        part,
                        devices.get(&part.id),
                        &mut terminals,
                    )
                    .map_err(|why| format!("{} ({}): {why}", part.label, part.kind))?;
            }
        }
        terminals.markers(document, &wires, &nets)?;
        circuit.resolve(terminals, &nets, &wires.grounds)?;
        Ok(circuit)
    }

    fn add(
        &mut self,
        document: &Document,
        wires: &Connections,
        part: &Part,
        model: Option<&Device>,
        terminals: &mut Terminals,
    ) -> Result<(), String> {
        let class = document.native_component_class(part.id);
        let source = || wires.source(part, class.ok_or("Missing source class.")?);
        match model {
            Some(Device::Gate(kind)) => self.gates.push(wires.gate(part, native_gate(*kind)?)?),
            Some(
                Device::Pulse(_)
                | Device::ReferencedPulse(..)
                | Device::Clock(_)
                | Device::ReferencedClock(..)
                | Device::HighLowSwitch(_),
            ) => {
                terminals.sources.push((source()?, part.label.clone()));
            }
            Some(Device::DigitalHigh | Device::DigitalLow | Device::DigitalSupply { .. }) => {
                let net = source()?;
                if self
                    .fixed
                    .insert(net, !matches!(model, Some(Device::DigitalLow)))
                    .is_some()
                {
                    return Err(format!("N{net} has multiple drivers."));
                }
            }
            Some(
                Device::LogicIndicator
                | Device::LogicIndicator2 { .. }
                | Device::LogicIndicatorDisplay { .. },
            ) => {
                terminals.probes.push((
                    wires.single(part, Some("1"))?,
                    probe_label(&part.label).into(),
                ));
            }
            Some(Device::FpgaPin(pin)) => {
                let net = wires.single(part, Some("1"))?;
                if part.pins[0].offset != Point::default() {
                    return Err("The board pin is not at its origin.".into());
                }
                pin.validate()?;
                if self
                    .package
                    .replace(pin.package)
                    .is_some_and(|p| p != pin.package)
                {
                    return Err("Mixed FPGA packages are unsupported.".into());
                }
                if !terminals.assignments.insert((pin.group, pin.pin)) {
                    return Err("Duplicate FPGA board pin assignment.".into());
                }
                terminals.boards.push((net, part.label.clone()));
            }
            Some(_) => return Err("Sequential devices are unsupported for FPGA synthesis.".into()),
            None if class == Some(crate::stock_components::TEST_POINT_TAG) => {
                wires.single(part, None)?;
            }
            None if part.catalogue.is_none()
                && part.registry.is_none()
                && part.kind.eq_ignore_ascii_case("Output") =>
            {
                terminals
                    .probes
                    .push((wires.single(part, None)?, probe_label(&part.label).into()));
            }
            None if class.is_none()
                && part.catalogue.is_none()
                && part.registry.is_none()
                && part.kind == "V" =>
            {
                // Match the Digital mode contract: a draft voltage stimulus
                // is a bit only with an exact 0/1 value and grounded minus.
                if !matches!(crate::expression::evaluate(&part.value), Ok(0.0 | 1.0)) {
                    return Err("A digital input needs a logical 0 or 1.".into());
                }
                terminals
                    .sources
                    .push((wires.referenced(part, "+", "-")?, part.label.clone()));
            }
            None => {
                let gate = part
                    .registry
                    .as_ref()
                    .filter(|_| class.is_none() && part.catalogue.is_none())
                    .and_then(|identity| logic_gate::of_class(&identity.handler))
                    .ok_or("Unsupported device for FPGA synthesis.")?;
                self.gates.push(wires.gate(part, gate)?);
            }
        }
        Ok(())
    }

    fn resolve(
        &mut self,
        terminals: Terminals,
        nets: &[Net],
        grounds: &BTreeSet<u32>,
    ) -> Result<(), String> {
        let mut driven: BTreeSet<_> = self.fixed.keys().copied().collect();
        let mut loads = BTreeSet::new();
        for gate in &self.gates {
            if !driven.insert(gate.output) {
                return Err(format!("N{} has multiple drivers.", gate.output));
            }
            loads.extend(gate.inputs.iter().copied());
        }
        let mut inputs = BTreeSet::new();
        for (net, _) in &terminals.sources {
            if !driven.insert(*net) {
                return Err(format!("N{net} has multiple drivers."));
            }
            inputs.insert(*net);
        }
        for net in nets {
            if !driven.contains(&net.number) {
                return Err(format!("N{} has no independent driver.", net.number));
            }
        }
        self.check_cycles()?;
        let mut labelled = BTreeSet::new();
        let mut names = BTreeSet::new();
        // Board assignments take precedence over observation captions.
        // On a stimulus net, a probe normally labels the corresponding
        // input. A directly observed stimulus can also drive an output.
        let mut named_inputs = BTreeSet::new();
        let mut named_outputs = BTreeSet::new();
        for (board, group) in [(true, terminals.boards), (false, terminals.probes)] {
            let mut seen = BTreeSet::new();
            for (net, name) in group {
                if !seen.insert(net) {
                    return Err(format!("N{net} has ambiguous FPGA port assignments."));
                }
                if !labelled.insert(net) {
                    continue;
                }
                let input = inputs.contains(&net) && (board || loads.contains(&net));
                if input {
                    named_inputs.insert(net);
                } else {
                    named_outputs.insert(net);
                    loads.insert(net);
                }
                self.port(net, name, input, &mut names)?;
            }
        }
        for (net, name) in terminals.sources {
            if !named_inputs.contains(&net) {
                self.port(net, name, true, &mut names)?;
            }
        }
        for (net, name) in terminals.outputs {
            if !named_outputs.insert(net) {
                return Err(format!("N{net} already has an FPGA output."));
            }
            loads.insert(net);
            self.port(net, name, false, &mut names)?;
        }
        self.ports.sort_by_key(|(_, port)| !port.input);
        if inputs.is_empty() || self.ports.iter().all(|(_, p)| p.input) {
            return Err(
                "FPGA synthesis needs at least one connected digital input and output.".into(),
            );
        }
        if let Some(net) = driven.difference(grounds).find(|net| !loads.contains(net)) {
            return Err(format!("N{net} is not connected to a gate or FPGA output."));
        }
        Ok(())
    }

    fn port(
        &mut self,
        net: u32,
        name: String,
        input: bool,
        names: &mut BTreeSet<String>,
    ) -> Result<(), String> {
        identifier(&name)?;
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(format!("Duplicate FPGA port name {name}."));
        }
        self.ports.push((net, Port { name, input }));
        Ok(())
    }

    // Topological removal, independent of logic levels. Even feedback that
    // settles for a particular input is not a combinational design.
    fn check_cycles(&self) -> Result<(), String> {
        let outputs: BTreeSet<_> = self.gates.iter().map(|g| g.output).collect();
        let mut pending = BTreeMap::new();
        let mut consumers = BTreeMap::<u32, Vec<u32>>::new();
        let mut ready = VecDeque::new();
        for gate in &self.gates {
            let mut dependencies = 0;
            for net in gate.inputs.iter().filter(|n| outputs.contains(n)) {
                consumers.entry(*net).or_default().push(gate.output);
                dependencies += 1;
            }
            if dependencies == 0 {
                ready.push_back(gate.output);
            }
            pending.insert(gate.output, dependencies);
        }
        while let Some(net) = ready.pop_front() {
            pending.remove(&net);
            for output in consumers.remove(&net).unwrap_or_default() {
                if let Some(count) = pending.get_mut(&output) {
                    *count -= 1;
                    if *count == 0 {
                        ready.push_back(output);
                    }
                }
            }
        }
        if let Some(net) = pending.keys().next() {
            return Err(format!("Combinational feedback loop involving N{net}."));
        }
        Ok(())
    }
}

impl Terminals {
    fn markers(
        &mut self,
        document: &Document,
        wires: &Connections,
        nets: &[Net],
    ) -> Result<(), String> {
        // Resolve crossed wires, references and sub-grid contacts with the
        // same rules as the analysis dialog. Its positive node numbers
        // follow netlist order, skipping the grounded nets.
        if !document
            .notes()
            .iter()
            .any(|note| note.kind != NoteKind::Text)
        {
            return Ok(());
        }
        let nodes: Vec<_> = nets
            .iter()
            .filter(|n| !wires.grounds.contains(&n.number))
            .collect();
        for kind in [NoteKind::Input, NoteKind::Output] {
            let mut seen = BTreeSet::new();
            for marker in spice_netlist::analysis_marker_nodes(document, kind)? {
                let name = &marker.note.text;
                let net = marker
                    .signal
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|index| nodes.get(index))
                    .ok_or_else(|| format!("{name} needs a non-ground signal."))?
                    .number;
                if marker.reference != spice_netlist::GROUND || !seen.insert(net) {
                    return Err(format!(
                        "{name} needs one unambiguous signal and a ground reference."
                    ));
                }
                if kind == NoteKind::Input {
                    let source = self
                        .sources
                        .iter_mut()
                        .find(|(n, _)| *n == net)
                        .ok_or_else(|| format!("{name} needs a digital input source."))?;
                    source.1.clone_from(name);
                } else {
                    self.outputs.push((net, name.clone()));
                }
            }
        }
        Ok(())
    }
}

fn expression(logic: Logic, inputs: &[&str]) -> Result<String, String> {
    Ok(match logic {
        Logic::Buffer => inputs.join(""),
        Logic::Not => format!("not {}", inputs.join("")),
        Logic::And => inputs.join(" and "),
        Logic::Or => inputs.join(" or "),
        Logic::Xor => inputs.join(" xor "),
        Logic::Nand => format!("not ({})", inputs.join(" and ")),
        Logic::Nor => format!("not ({})", inputs.join(" or ")),
        Logic::OpenCollectorXor | Logic::OpenDrainNot => {
            return Err("Unsupported high-impedance output.".into());
        }
    })
}

impl Circuit {
    fn vhdl(&self, entity: &str) -> Result<String, String> {
        let mut names: BTreeMap<_, _> = self
            .fixed
            .iter()
            .map(|(&n, &high)| (n, if high { "'1'" } else { "'0'" }.to_owned()))
            .collect();
        let mut source = format!(
            "-- Generated by TIARA\nlibrary ieee;\nuse ieee.std_logic_1164.all;\n\nentity {entity} is\n  port (\n"
        );
        for (index, (net, port)) in self.ports.iter().enumerate() {
            let mode = if port.input {
                names.insert(*net, port.name.clone());
                "in"
            } else {
                "out"
            };
            let end = if index + 1 == self.ports.len() {
                ""
            } else {
                ";"
            };
            writeln!(source, "    {} : {mode} std_logic{end}", port.name)
                .map_err(|e| e.to_string())?;
        }
        writeln!(
            source,
            "  );\nend entity {entity};\n\narchitecture rtl of {entity} is"
        )
        .map_err(|e| e.to_string())?;
        for gate in &self.gates {
            let name = format!("tiara_net_{}", gate.output);
            writeln!(source, "  signal {name} : std_logic;").map_err(|e| e.to_string())?;
            names.insert(gate.output, name);
        }
        source.push_str("begin\n");
        let signal = |net: &u32| {
            names
                .get(net)
                .map(String::as_str)
                .ok_or_else(|| format!("Missing signal N{net}."))
        };
        for gate in &self.gates {
            let inputs = gate
                .inputs
                .iter()
                .map(signal)
                .collect::<Result<Vec<_>, _>>()?;
            writeln!(
                source,
                "  {} <= {};",
                signal(&gate.output)?,
                expression(gate.gate.logic, &inputs)?
            )
            .map_err(|e| e.to_string())?;
        }
        for (net, port) in &self.ports {
            if !port.input {
                writeln!(source, "  {} <= {};", port.name, signal(net)?)
                    .map_err(|e| e.to_string())?;
            }
        }
        source.push_str("end architecture rtl;\n");
        let design =
            Design::parse(source.as_bytes()).map_err(|e| format!("Invalid generated VHDL: {e}"))?;
        if !matches!(design.units(), [Unit::Entity {name, ports, ..}, Unit::Architecture {entity: target, ..}]
            if name == entity && target == entity && ports.len() == self.ports.len() &&
                ports.iter().zip(&self.ports).all(|(p, (_, expected))|
                    p.name == expected.name && p.mode == if expected.input { Mode::In } else { Mode::Out } &&
                    p.subtype_and_default == "std_logic"))
        {
            return Err("Generated VHDL interface does not match the FPGA ports.".into());
        }
        Ok(source)
    }

    fn constraints(
        &self,
        target: ConstraintTarget,
        locations: &[String],
    ) -> Result<String, String> {
        if locations.len() != self.ports.len() {
            return Err(format!("Expected {} FPGA pin locations.", self.ports.len()));
        }
        let id = self.package.unwrap_or_default();
        let mut used = BTreeSet::new();
        let mut pins = Vec::new();
        let mut mappings = Vec::new();
        for ((_, port), raw) in self.ports.iter().zip(locations) {
            let location = location(target, raw)?;
            if !used.insert(location.clone()) {
                return Err(format!("Duplicate FPGA package pin {location}."));
            }
            mappings.push(PinMapping {
                device_id: id,
                group_index: 0,
                pin_index: pins.len(),
                port_name: port.name.clone(),
            });
            pins.push(FpgaPin {
                name: port.name.clone(),
                location,
            });
        }
        let device = FpgaDevice {
            id,
            name: "FPGA".into(),
            vendor: self.vendor(target)?,
            pin_groups: vec![FpgaPinGroup {
                name: "Package pins".into(),
                kind: PinGroupKind::General,
                ucf_pullup: false,
                pins,
            }],
        };
        let mut lines = generate_fpga_constraints(target, Some(&device), &mappings)
            .map_err(|e| e.to_string())?;
        // Package locations do not identify the bank supply or I/O family.
        // The legacy formatter's defaults apply only to its known boards.
        lines.retain(|line| {
            !line.starts_with("set_property IOSTANDARD ")
                && !line.starts_with("set_instance_assignment -name IO_STANDARD ")
        });
        lines.push(
            "# Configure I/O standards for the board in the vendor tools before programming.\n"
                .into(),
        );
        for line in &mut lines {
            if line == "#* Generated by TINA" {
                *line = "#* Generated by TIARA".into();
            }
        }
        Ok(lines.join("\n"))
    }
}

#[cfg(test)]
#[path = "fpga_project_tests.rs"]
mod tests;
