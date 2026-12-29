//! Combinational VHDL for Digital Timing Analysis.
//!
//! The first nets are the entity ports in declaration order. The remaining
//! nets are private to each instance. Delays belong to signal assignments,
//! so intermediate gates within an expression have zero delay.

use std::collections::{BTreeMap, VecDeque};
use tiara_circuit::logic_gate::Logic;
use tiara_format_vhdl::{Mode, Unit};
use tiara_hdl_syntax::{Language, group, tokens};

mod expressions;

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scalar {
    Bit,
    Logic,
}

impl Scalar {
    fn parse(name: &str) -> Result<Self, String> {
        match name.to_ascii_lowercase().as_str() {
            "bit" => Ok(Self::Bit),
            "std_logic" => Ok(Self::Logic),
            _ => Err(format!(
                "Unsupported VHDL type '{name}'. Use scalar bit or std_logic."
            )),
        }
    }
}

struct Parser<'s, 't> {
    source: &'s str,
    words: &'t [&'s str],
    design: Design,
    names: BTreeMap<String, usize>,
    types: Vec<Scalar>,
    driven: Vec<bool>,
}

/// Compile one VHDL entity and its architecture to a local digital network.
///
/// # Errors
/// Returns diagnostics for syntax errors, unsupported features, invalid
/// connectivity or resource limits. No partially compiled circuit is returned.
pub fn compile(source: &str) -> Result<Design, String> {
    if source.len() > 256 * 1024 {
        return Err("VHDL source exceeds 256 KiB.".into());
    }
    let words = tokens(source, Language::Vhdl).map_err(|why| format!("VHDL: {why}"))?;
    if words.len() > 32_768 || words.iter().any(|word| word.len() > 128) {
        return Err("VHDL source exceeds 32768 tokens or 128 bytes per token.".into());
    }
    let mut parser = Parser {
        source,
        words: &words,
        design: Design {
            entity: String::new(),
            ports: Vec::new(),
            nets: 0,
            gates: Vec::new(),
            constants: Vec::new(),
        },
        names: BTreeMap::new(),
        types: Vec::new(),
        driven: Vec::new(),
    };
    parser.parse().map_err(|why| {
        let start = parser.offset();
        let line = source[..start].lines().count()
            + usize::from(start == 0 || source[..start].ends_with('\n'));
        format!("VHDL line {line}: {why}")
    })?;
    Ok(parser.design)
}

impl<'s> Parser<'s, '_> {
    fn peek(&self) -> &'s str {
        self.words.first().copied().unwrap_or("")
    }

    fn offset(&self) -> usize {
        self.words.first().map_or(self.source.len(), |token| {
            token.as_ptr().addr() - self.source.as_ptr().addr()
        })
    }

    fn take(&mut self, expected: &str) -> bool {
        if self.peek().eq_ignore_ascii_case(expected) && !self.words.is_empty() {
            self.words = &self.words[1..];
            true
        } else {
            false
        }
    }

    fn require(&mut self, expected: &str) -> Result<(), String> {
        if self.take(expected) {
            Ok(())
        } else if self.words.is_empty() {
            Err(format!("Expected '{expected}' before end of file."))
        } else {
            Err(format!("Expected '{expected}', found '{}'.", self.peek()))
        }
    }

    fn name(&mut self) -> Result<&'s str, String> {
        let name = self.peek();
        valid_name(name)?;
        self.words = &self.words[1..];
        Ok(name)
    }

    fn parse(&mut self) -> Result<(), String> {
        self.context()?;
        self.entity()?;
        self.context()?;
        self.require("architecture")?;
        let arch = self.name()?;
        self.require("of")?;
        let entity = self.name()?;
        if !self.design.entity.eq_ignore_ascii_case(entity) {
            return Err(format!(
                "Architecture '{arch}' names '{entity}', expected '{}'.",
                self.design.entity
            ));
        }
        self.require("is")?;
        while self.take("signal") {
            let mut names = vec![self.name()?];
            while self.take(",") {
                names.push(self.name()?);
            }
            self.require(":")?;
            let ty = Scalar::parse(self.peek())?;
            self.words = &self.words[1..];
            self.require(";")?;
            for name in names {
                self.declare(name, ty, false)?;
            }
        }
        self.require("begin")?;
        while !self.take("end") {
            let target = self.peek();
            if target.eq_ignore_ascii_case("process") {
                return Err("Processes are unsupported. Use concurrent signal assignments.".into());
            }
            self.assignment()?;
        }
        self.take("architecture");
        self.take(arch);
        self.require(";")?;
        if !self.words.is_empty() {
            return Err("Only one entity and architecture per macro are supported.".into());
        }
        self.verify()
    }

    fn context(&mut self) -> Result<(), String> {
        loop {
            if self.take("library") {
                self.require("ieee")?;
            } else if self.take("use") {
                self.require("ieee")?;
                self.require(".")?;
                if !self.take("numeric_std") {
                    self.require("std_logic_1164")?;
                }
                self.require(".")?;
                self.require("all")?;
            } else {
                return Ok(());
            }
            self.require(";")?;
        }
    }

    fn entity(&mut self) -> Result<(), String> {
        self.require("entity")?;
        let name = self.name()?;
        self.require("is")?;
        self.require("port")?;
        // Bound declarator expansion before invoking the shared interface reader.
        let (ports, tail) = group(self.words).map_err(|why| why.to_string())?;
        if ports.iter().filter(|w| matches!(**w, "," | ";")).count() >= 512 {
            return Err("A VHDL macro can have at most 512 terminals.".into());
        }
        self.words = tail;
        self.require(";")?;
        self.require("end")?;
        self.take("entity");
        self.take(name);
        self.require(";")?;
        let header = tiara_format_vhdl::Design::parse(&self.source.as_bytes()[..self.offset()])
            .map_err(|why| why.to_string())?;
        let [Unit::Entity { ports, .. }] = header.units() else {
            return Err("Expected one VHDL entity.".into());
        };
        self.design.entity = name.to_owned();
        for port in ports {
            valid_name(&port.name)?;
            let input = match port.mode {
                Mode::In => true,
                Mode::Buffer | Mode::Out => false,
                Mode::InOut | Mode::Linkage => {
                    return Err(format!(
                        "Port '{}' requires mode in, out or buffer.",
                        port.name
                    ));
                }
            };
            self.declare(&port.name, Scalar::parse(&port.subtype_and_default)?, input)?;
            self.design.ports.push(Port {
                name: port.name.clone(),
                input,
            });
        }
        if self.design.ports.iter().all(|p| p.input) {
            return Err("Declare at least one output port.".into());
        }
        Ok(())
    }

    fn declare(&mut self, name: &str, ty: Scalar, input: bool) -> Result<(), String> {
        if self
            .names
            .insert(name.to_ascii_lowercase(), self.design.nets)
            .is_some()
        {
            return Err(format!("Duplicate signal '{name}'."));
        }
        self.design.nets += 1;
        self.types.push(ty);
        self.driven.push(input);
        Ok(())
    }

    fn lookup(&self, name: &str) -> Result<usize, String> {
        self.names
            .get(&name.to_ascii_lowercase())
            .copied()
            .ok_or_else(|| format!("Unknown VHDL signal '{name}'."))
    }

    // Reject feedback even if an external input can reach it. Combinational
    // macros must settle without assuming an initial state.
    fn verify(&self) -> Result<(), String> {
        if let Some((name, _)) = self.names.iter().find(|&(_, id)| !self.driven[*id]) {
            return Err(format!("Signal '{name}' has no driver."));
        }
        let mut consumers = vec![Vec::new(); self.design.nets];
        let mut remaining = vec![0; self.design.nets];
        for gate in &self.design.gates {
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
        if let Some((name, _)) = self.names.iter().find(|&(_, id)| remaining[*id] > 0) {
            return Err(format!("Signal '{name}' depends on a combinational loop."));
        }
        Ok(())
    }
}

fn valid_name(name: &str) -> Result<(), String> {
    const RESERVED: &str = "abs access after alias all and architecture array assert assume assume_guarantee attribute begin block body buffer bus case component configuration constant context cover default disconnect downto else elsif end entity exit fairness file for force function generate generic group guarded if impure in inertial inout is label library linkage literal loop map mod nand new next nor not null of on open or others out package parameter port postponed procedure process property protected pure range record register reject release rem report restrict restrict_guarantee return rol ror select sequence severity shared signal sla sll sra srl strong subtype then to transport type unaffected units until use variable vmode vprop vunit wait when while with xnor xor";
    if !name.starts_with(|c: char| c.is_ascii_alphabetic())
        || name.ends_with('_')
        || name.contains("__")
        || name.contains('$')
        || RESERVED
            .split_whitespace()
            .any(|word| name.eq_ignore_ascii_case(word))
    {
        return Err(format!("Expected a basic VHDL identifier, found '{name}'."));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
