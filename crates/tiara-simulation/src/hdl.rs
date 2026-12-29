//! Scalar logic shared by the HDL compilers and the digital event network.
//! Port nets come first in declaration order. Each instance gets private
//! internal nets and independent delayed drivers.
use crate::{logic_gate::Logic, verilog, vhdl};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use tiara_circuit::macro_interface::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Language {
    Vhdl,
    Verilog,
}

impl Language {
    #[must_use]
    pub const fn embedded(input: &Source) -> Option<(Self, &Arc<str>)> {
        match input {
            Source::Vhdl { source, .. } => Some((Self::Vhdl, source)),
            Source::Verilog { source, .. } => Some((Self::Verilog, source)),
            _ => None,
        }
    }

    /// # Errors
    /// Reports invalid or unsupported source before placement or simulation.
    pub fn compile(self, source: &str) -> Result<Design, String> {
        match self {
            Self::Vhdl => vhdl::compile(source),
            Self::Verilog => verilog::compile(source),
        }
    }

    #[must_use]
    pub const fn embed(self, name: String, source: Arc<str>) -> Source {
        match self {
            Self::Vhdl => Source::Vhdl {
                entity: name,
                source,
            },
            Self::Verilog => Source::Verilog {
                module: name,
                source,
            },
        }
    }
}

#[derive(Debug)]
pub struct Design {
    pub entity: String,
    pub ports: Vec<Port>,
    pub nets: usize,
    pub gates: Vec<Gate>,
    pub constants: Vec<(usize, bool)>,
}

#[derive(Debug)]
pub struct Port {
    pub name: String,
    pub input: bool,
}

#[derive(Debug)]
pub struct Gate {
    pub logic: Logic,
    pub inputs: Vec<usize>,
    pub output: usize,
    pub delay_ps: u64,
}

impl Design {
    // Combinational macros must settle without assuming an initial state.
    pub(crate) fn verify_acyclic(&self, names: &BTreeMap<String, usize>) -> Result<(), String> {
        let mut consumers = vec![Vec::new(); self.nets];
        let mut remaining = vec![0; self.nets];
        for gate in &self.gates {
            for &input in &gate.inputs {
                consumers[input].push(gate.output);
                remaining[gate.output] += 1;
            }
        }
        let mut ready: VecDeque<_> = remaining
            .iter()
            .enumerate()
            .filter_map(|(id, &n)| (n == 0).then_some(id))
            .collect();
        while let Some(net) = ready.pop_front() {
            for &output in &consumers[net] {
                remaining[output] -= 1;
                if remaining[output] == 0 {
                    ready.push_back(output);
                }
            }
        }
        if let Some((name, _)) = names.iter().find(|&(_, id)| remaining[*id] > 0) {
            return Err(format!("Signal '{name}' depends on a combinational loop."));
        }
        Ok(())
    }
}
