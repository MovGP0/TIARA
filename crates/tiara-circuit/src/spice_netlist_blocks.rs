//! Bind saved schematic block ports to the enclosing placement's nodes.
//! Each child document owns its part IDs, wires, ground symbols and jumpers.
use super::super::{BTreeMap, BTreeSet, Document, GROUND, Id, Net, netlist, number_the_nodes};
use super::{Bindings, Expansion, Part};

#[cfg(test)]
#[path = "spice_netlist_block_tests.rs"]
mod tests;

#[derive(Debug)]
struct Wiring {
    nets: Vec<Net>,
    numbers: BTreeMap<u32, String>,
}

impl Wiring {
    /// The interface has already validated port identities and pin geometry.
    fn bind(
        body: &Document,
        ports: &[Id],
        ordered: &[&String],
        prefix: &str,
    ) -> Result<Self, String> {
        if ports.len() != ordered.len() {
            return Err("The number of block connections changed.".into());
        }
        if let Some(message) = body.virtual_connection_errors().into_iter().next() {
            return Err(message);
        }
        let nets = netlist::nets(body);
        if nets.iter().any(|net| net.is_a_bus) {
            return Err("A block contains a bus. Only scalar wires can be simulated.".into());
        }
        if let Some(message) = super::super::missing_supply_messages(body, &nets)
            .into_iter()
            .next()
        {
            return Err(message);
        }
        let mut numbers = number_the_nodes(body, &nets);
        for node in numbers.values_mut().filter(|n| n.as_str() != GROUND) {
            *node = format!("{prefix}N{node}");
        }
        let terminals: BTreeSet<_> = ports.iter().copied().collect();
        let devices: BTreeSet<_> = body
            .parts()
            .iter()
            .filter(|p| {
                !p.hidden
                    && !terminals.contains(&p.id)
                    && !body.is_jumper(p)
                    && !crate::library_symbol::power_marker(p)
            })
            .map(|p| p.id)
            .collect();
        let mut bound = BTreeMap::new();
        for (&id, &node) in ports.iter().zip(ordered) {
            // Interface::validate checked each ID against the sheet's visible
            // macro ports. A registry Macro Pin has a user-facing label and
            // a separate electrical pin name, unlike a generated BlockPin.
            let port = body
                .parts()
                .iter()
                .find(|p| p.id == id && !p.hidden)
                .ok_or("Missing inner block terminal.")?;
            let label = &port.label;
            let [pin] = port.pins.as_slice() else {
                return Err(format!(
                    "Block terminal {label} needs exactly one electrical pin."
                ));
            };
            let net = nets
                .iter()
                .find(|net| {
                    net.pins
                        .iter()
                        .any(|(part, name)| *part == id && name == &pin.name)
                })
                .ok_or_else(|| format!("Block terminal {label} has no inner wire."))?;
            if let Some(first) = bound.insert(net.number, label) {
                return Err(format!(
                    "Block terminals {first} and {label} are shorted inside the block."
                ));
            }
            let target = numbers.get_mut(&net.number).ok_or("Missing inner node.")?;
            if *target == GROUND && node != GROUND {
                return Err(format!(
                    "Block terminal {label} would short node {node} to ground."
                ));
            }
            target.clone_from(node);
        }
        for net in &nets {
            if let Some(label) = bound.get(&net.number)
                && !net.parts.iter().any(|id| devices.contains(id))
            {
                return Err(format!("Block terminal {label} has no inner component."));
            }
        }
        Ok(Self { nets, numbers })
    }
}

impl Expansion {
    pub(super) fn block(
        &mut self,
        body: &Document,
        ports: &[Id],
        ordered: &[&String],
        parent: &Bindings,
    ) -> Result<(), String> {
        if body.has_spice_command_data() {
            return Err(crate::spice_commands::PROCESSING_UNSUPPORTED.into());
        }
        let prefix = self.enter(None)?;
        let wiring = Wiring::bind(body, ports, ordered, &prefix)?;
        let locals;
        let rows = &body.global_parameters().rows;
        let bindings = if rows.is_empty() {
            parent
        } else {
            locals = parent.with_locals(rows)?;
            &locals
        };
        let start = self.lines.len();
        for part in body.parts().iter().filter(|p| !p.hidden) {
            if ports.contains(&part.id) {
                continue;
            }
            if body.is_jumper(part) || crate::library_symbol::power_marker(part) {
                netlist::validate_jumper(part, &wiring.nets)?;
                continue;
            }
            if part.registry.is_some()
                || part.catalogue.is_some()
                || body.native_component_class(part.id).is_some()
            {
                return Err(format!(
                    "{}: installed components in editable blocks have no verified mapping.",
                    part.label
                ));
            }
            if part.kind == "Macro" {
                self.placement(body, part, &wiring.nets, &wiring.numbers, bindings)
                    .map_err(|why| format!("{}: {why}", super::brief(&part.label)))?;
            } else {
                if body.macro_body(part.id).is_some() {
                    return Err(format!("{} has an unexpected macro body.", part.label));
                }
                if let Some(card) = wiring.device(part, &prefix, bindings, &mut self.names)? {
                    self.emit(card)?;
                }
            }
        }
        if self.lines.len() == start {
            return Err("The block has no supported electrical components.".into());
        }
        self.path.pop();
        Ok(())
    }
}

impl Wiring {
    /// Resolve in the stock terminal order even when a file lists pins in a
    /// different order. A scalar card has one spelling in solver and export.
    fn device(
        &self,
        part: &Part,
        prefix: &str,
        bindings: &Bindings,
        names: &mut BTreeSet<String>,
    ) -> Result<Option<String>, String> {
        let name = &part.label;
        let kind = part.kind.as_str();
        if crate::draft_symbols::is_bench_instrument(part) {
            return Ok(None);
        }
        // The stock VCCS declares its output pair first, then its control
        // pair. Use the same verified pin order even after rotation.
        if !matches!(kind, "R" | "L" | "C" | "V" | "I" | "G" | "GND") {
            return Err(format!("{name}: unsupported block component {kind}."));
        }
        let symbol = crate::draft_symbols::definition(kind)
            .filter(|s| s.matches(part))
            .ok_or_else(|| format!("{name} has no verified stock terminal mapping."))?;
        let pins = part.pin_places();
        let mut nodes = Vec::new();
        for pin in &symbol.pins {
            let node = pins
                .iter()
                .find(|(label, _)| *label == pin.name)
                .and_then(|(_, at)| {
                    self.nets
                        .iter()
                        .find(|net| net.holds_pin(*at, part.id, &pin.name))
                })
                .and_then(|net| self.numbers.get(&net.number))
                .ok_or_else(|| format!("{name} pin {} joins nothing.", pin.name))?;
            nodes.push(node.as_str());
        }
        if kind == "GND" {
            return Ok(None);
        }
        if !super::token(name) || !name.to_ascii_uppercase().starts_with(kind) {
            return Err(format!("{name} needs a SPICE label starting with {kind}."));
        }
        let id = format!("{kind}{prefix}{name}");
        if !names.insert(id.to_ascii_uppercase()) {
            return Err(format!("Duplicate element {name}."));
        }
        let value =
            super::super::draft_value(part, bindings).map_err(|why| format!("{name}: {why}"))?;
        let scalar = tiara_formats::numeric_format::parse_engineering_number(value.trim())
            .map_err(|_| format!("{name} needs a finite scalar value."))?;
        if !scalar.is_finite() || (matches!(kind, "R" | "C" | "L") && scalar <= 0.) {
            return Err(format!("{name} has an invalid {kind} value."));
        }
        Ok(Some(format!("{id} {} {scalar:e}", nodes.join(" "))))
    }
}
