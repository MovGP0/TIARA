//! Elaborate embedded entities into the same event network as discrete gates.
//! Circuit net numbers and hierarchical aliases are assigned first. Every
//! invocation gets a disjoint range for local signals and intermediate values.
use super::super::{
    Low, X,
    storage::{Clocked, Register, Trigger},
};
use super::{
    BTreeMap, BTreeSet, Delay, Gate, Network, TimedGate, Wired, digital, fixed_source,
    hierarchy::Scope, title,
};
use crate::hdl::{Design, Language};
use tiara_circuit::{
    macro_interface::Interface,
    schematic_document::{Document, Part},
};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Outputs {
    pub labels: BTreeMap<u32, String>,
    pub internal: BTreeSet<u32>,
}

struct Instances<'a> {
    debug: Option<&'a mut super::super::Recorder>,
    network: &'a mut Network,
    last: u32,
    outputs: Outputs,
    ideal: bool,
    remaining: usize,
}

pub(super) fn instantiate(
    network: &mut Network,
    scopes: &[Scope<'_>],
    last: u32,
    ideal: bool,
    debug: Option<&mut super::super::Recorder>,
) -> Result<Outputs, String> {
    let mut group = Instances {
        debug,
        network,
        last,
        ideal,
        outputs: Outputs::default(),
        remaining: 100_000,
    };
    let mut designs = BTreeMap::new();
    for scope in scopes {
        for part in scope.document.parts().iter().filter(|part| !part.hidden) {
            let Some(body) = scope.document.macro_body(part.id) else {
                continue;
            };
            let Some(interface) = body.macro_interface() else {
                continue;
            };
            let Some((language, source)) = Language::embedded(&interface.source) else {
                continue;
            };
            let prefix = format!("{}{}", scope.path, title(part));
            let design = match designs.entry((language, source)) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    let compiled = language.compile(source);
                    entry.insert(compiled.map_err(|why| format!("{prefix}: {why}"))?)
                }
            };
            group
                .add(scope, part, body, interface, design)
                .map_err(|why| format!("{prefix}: {why}"))?;
        }
    }
    Ok(group.outputs)
}

impl Instances<'_> {
    fn allocate(&mut self) -> Result<u32, String> {
        self.last = self.last.checked_add(1).ok_or("Too many digital nets.")?;
        Ok(self.last)
    }

    fn add(
        &mut self,
        scope: &Scope<'_>,
        part: &Part,
        body: &Document,
        interface: &Interface,
        design: &Design,
    ) -> Result<(), String> {
        self.remaining = self
            .remaining
            .checked_sub(design.nets)
            .ok_or("The expanded design exceeds 100,000 HDL signals.")?;
        interface.validate(body)?;
        if !interface.matches_pins(&part.pins) || design.ports.len() != part.pins.len() {
            return Err("The HDL symbol no longer matches its saved pins.".into());
        }
        let mut nets = Vec::with_capacity(design.nets);
        for (port, pin) in design
            .ports
            .iter()
            .zip(interface.in_terminal_order(&part.pins)?)
        {
            // Each input must reach a real net. A deliberately unused output
            // can still be inspected in the default timing diagram.
            let net = match scope.connections.net(part, &pin.name) {
                Ok(net) => net,
                Err(why) if port.input => return Err(why),
                Err(_) => self.allocate()?,
            };
            if !port.input {
                self.outputs
                    .labels
                    .insert(net, format!("{}{}.{}", scope.path, title(part), port.name));
            }
            nets.push(net);
        }
        while nets.len() < design.nets {
            let net = self.allocate()?;
            self.outputs.internal.insert(net);
            nets.push(net);
        }
        if let Some(debug) = &mut self.debug {
            let path = format!("{}{}#{}", scope.path, title(part), part.id.number());
            debug.module(path, &interface.source, design, &nets)?;
        }
        for &(output, high) in &design.constants {
            let level = if high {
                digital::PulseLevel::High
            } else {
                digital::PulseLevel::Low
            };
            self.network
                .sources
                .push(fixed_source(nets[output], level)?);
        }
        let language = Language::embedded(&interface.source)
            .ok_or("Missing HDL source.")?
            .0;
        for reg in &design.registers {
            self.network.registers.push(Register {
                trigger: Trigger::Hdl(Clocked {
                    language,
                    data: nets[reg.data],
                    rising: reg.rising,
                    reset: reg.reset.map(|r| crate::hdl::Reset {
                        net: nets[r.net],
                        active_high: r.active_high,
                        asynchronous: r.asynchronous,
                        value: r.value,
                    }),
                    initial: if reg.initial_low { Low } else { X },
                }),
                clock: nets[reg.clock],
                outputs: [Some(nets[reg.output]), None],
                delay: Delay::default(),
            });
        }
        for gate in &design.gates {
            let delay = if self.ideal { 0 } else { gate.delay_ps };
            self.network.gates.push(TimedGate {
                wired: Wired {
                    part: part.id,
                    gate: Gate {
                        logic: gate.logic,
                        inputs: gate.inputs.len(),
                    },
                    inputs: gate.inputs.iter().map(|&index| nets[index]).collect(),
                    output: nets[gate.output],
                },
                delay: Delay {
                    rise_ps: delay,
                    fall_ps: delay,
                },
            });
        }
        Ok(())
    }
}
