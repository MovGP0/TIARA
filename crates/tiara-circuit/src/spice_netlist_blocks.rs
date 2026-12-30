//! Bind saved schematic block ports to the enclosing placement's nodes.
//! Each child document owns its part IDs, wires, ground symbols and jumpers.
use super::super::{
    BTreeMap, BTreeSet, Document, GROUND, Id, Net, native, netlist, number_the_nodes,
};
use super::{Bindings, Expansion, Part};
use crate::schematic_file::{self, ComponentFault};
use crate::stock_components::{JUMPER_TAG, MACRO_PIN_TAG};

#[cfg(test)]
#[path = "spice_netlist_block_tests.rs"]
mod tests;

/// Drafts preserve the original bytes, but deliberately skip native model
/// caches. Reconstruct them without accessing the path in the wizard. Never
/// solve a stale snapshot in place of a changed schematic.
fn verified_source(body: &Document, archive: &[u8]) -> Result<Document, String> {
    let source = schematic_file::macro_simulation_source(archive)?;
    if source.parts().len() != body.parts().len()
        || source.wires() != body.wires()
        || source.global_parameters() != body.global_parameters()
        || body.has_virtual_labels()
    {
        return Err("Native macro components, wiring or parameters changed. Rebuild the macro from its TSC.".into());
    }
    let saved: BTreeMap<_, _> = body.parts().iter().map(|p| (p.id, p)).collect();
    for part in source.parts() {
        let name = &part.label;
        let class = source
            .native_component_class(part.id)
            .ok_or_else(|| format!("{name}: missing native macro class."))?;
        if !part.has_verified_grid_origin() {
            return Err(format!(
                "{name}: native macro terminal geometry is off grid."
            ));
        }
        let current = saved
            .get(&part.id)
            .ok_or_else(|| format!("{name}: missing native macro component."))?;
        if body.native_component_class(part.id) != Some(class)
            || part.kind != current.kind
            || part.pins != current.pins
            || part.at != current.at
            || part.rotation != current.rotation
            || part.mirrored != current.mirrored
            || part.hidden != current.hidden
            || current.registry.is_some()
            || current.catalogue.is_some()
            || body.macro_body(part.id).is_some()
        {
            return Err(format!(
                "{name}: native macro class 0x{class:04X} or terminal geometry changed."
            ));
        }
        if part.value != current.value || part.label != current.label {
            return Err(format!(
                "{name}: native macro value or label changed. Rebuild from the edited TSC."
            ));
        }
        if !matches!(
            class,
            MACRO_PIN_TAG | JUMPER_TAG | 0x020a..=0x020c | 0x020e | 0x020f
        ) && !super::super::native_ground(class)
        {
            return Err(format!(
                "{name}: unsupported native macro class 0x{class:04X}."
            ));
        }
        if [part, *current].iter().any(|p| {
            p.component_fault()
                .is_some_and(|fault| fault != ComponentFault::Normal)
        }) {
            return Err(format!(
                "{name}: native macro fault settings are unsupported."
            ));
        }
        if current.native_storage_startup_bytes().is_some()
            && current.native_storage_startup_bytes() != part.native_storage_startup_bytes()
        {
            return Err(format!("{name}: native macro startup settings changed."));
        }
    }
    Ok(source)
}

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
                    && !body.is_power_marker(p)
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
        let source = body
            .native_macro_archive()
            .map(|bytes| verified_source(body, bytes))
            .transpose()?;
        let body = source.as_ref().unwrap_or(body);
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
        let mut environment = source
            .as_ref()
            .map(|doc| native::Environment::for_block(doc, bindings, &prefix))
            .transpose()?;
        for part in body.parts().iter().filter(|p| !p.hidden) {
            if ports.contains(&part.id) {
                continue;
            }
            if body.is_jumper(part) || body.is_power_marker(part) {
                netlist::validate_jumper(part, &wiring.nets)?;
                continue;
            }
            if let Some(class) = body.native_component_class(part.id) {
                let env = environment.as_mut().ok_or_else(|| {
                    format!(
                        "{}: missing native macro source for class 0x{class:04X}.",
                        part.label
                    )
                })?;
                if part
                    .saved_storage_initial_value(bindings)
                    .map_err(|why| format!("{}: {why}", part.label))?
                    .is_some_and(|v| v != 0.)
                {
                    return Err(format!(
                        "{}: native macro startup values are unsupported.",
                        part.label
                    ));
                }
                let mut cards = Vec::new();
                native::append(
                    class,
                    part,
                    &wiring.nets,
                    &wiring.numbers,
                    &mut self.names,
                    &mut cards,
                    env,
                )?;
                for card in cards {
                    self.emit(card)?;
                }
                continue;
            }
            if part.registry.is_some() || part.catalogue.is_some() {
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
