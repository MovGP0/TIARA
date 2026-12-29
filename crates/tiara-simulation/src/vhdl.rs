//! Vector and scalar VHDL for Digital Timing Analysis.
//!
//! The first nets are the entity ports in declaration order. The remaining
//! nets are private to each instance. Delays belong to signal assignments,
//! so intermediate gates within an expression have zero delay.

pub use crate::hdl::{Design, Gate, Port};
use crate::hdl::{Locations, Position, Signal};
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_vhdl::{DigitalType, Element as Scalar, Mode, Unit};
use tiara_hdl_syntax::{Language, group};

mod expressions;
mod process;

const MAX_NETS: usize = 32_768;

#[derive(Clone, Copy)]
struct Declaration {
    first: usize,
    ty: DigitalType,
}

struct Parser<'s, 't> {
    source: &'s str,
    words: &'t [&'s str],
    design: Design,
    names: BTreeMap<String, Declaration>,
    remaining_bits: usize,
    declarations: Vec<Position>,
    locations: Locations,
    error_at: Option<Position>,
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
    let words = crate::hdl::tokens(source, Language::Vhdl)?;
    if words.len() > 32_768
        || words
            .iter()
            .any(|word| word.len() > if word.starts_with('"') { 514 } else { 128 })
    {
        return Err(
            "VHDL source exceeds 32768 tokens, 128 bytes per identifier or 512 bits per literal."
                .into(),
        );
    }
    let mut parser = Parser {
        source,
        words: &words,
        design: Design {
            entity: String::new(),
            ports: Vec::new(),
            nets: 0,
            gates: Vec::new(),
            registers: Vec::new(),
            constants: Vec::new(),
            signals: Vec::new(),
            statements: Vec::new(),
        },
        names: BTreeMap::new(),
        remaining_bits: 4 * MAX_NETS,
        declarations: Vec::new(),
        locations: Locations::new(source, &words),
        error_at: None,
    };
    parser.parse().map_err(|why| {
        parser
            .error_at
            .unwrap_or_else(|| parser.locations.at(parser.words))
            .diagnostic("VHDL", &why)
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
            let mut names = Vec::new();
            loop {
                names.push((self.locations.at(self.words), self.name()?));
                if !self.take(",") {
                    break;
                }
            }
            self.require(":")?;
            let end = self
                .words
                .iter()
                .position(|&w| w == ";")
                .ok_or("Missing ';' after signal type.")?;
            let ty = DigitalType::parse(&self.words[..end]).map_err(|why| why.to_string())?;
            self.words = &self.words[end + 1..];
            for (pos, name) in names {
                self.declare(name, ty, pos)?;
            }
        }
        self.require("begin")?;
        let mut labels = BTreeSet::new();
        while !self.take("end") {
            if self.words.get(1) == Some(&":") {
                let label = self.name()?;
                if !labels.insert(label.to_ascii_lowercase()) {
                    return Err(format!("Duplicate process label '{label}'."));
                }
                self.require(":")?;
                self.require("process")?;
                self.process(Some(label))?;
            } else if self.take("process") {
                self.process(None)?;
            } else {
                self.assignment()?;
            }
        }
        self.take("architecture");
        self.take(arch);
        self.require(";")?;
        if !self.words.is_empty() {
            return Err("Only one entity and architecture per macro are supported.".into());
        }
        self.design
            .verify_drivers(&self.declarations)
            .map_err(|(pos, why)| {
                self.error_at = Some(pos);
                why
            })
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
        let mut port_words = self.words;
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
        self.error_at = Some(self.locations.at(port_words));
        let header = tiara_format_vhdl::Design::parse(&self.source.as_bytes()[..self.offset()])
            .map_err(|why| why.to_string())?;
        let [Unit::Entity { ports, .. }] = header.units() else {
            return Err("Expected one VHDL entity.".into());
        };
        self.design.entity = name.to_owned();
        for port in ports {
            let at = port_words
                .iter()
                .position(|&w| w == port.name)
                .ok_or("Missing VHDL port name.")?;
            let pos = self.locations.at(&port_words[at..]);
            self.error_at = Some(pos);
            port_words = &port_words[at + 1..];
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
            let ty = port.digital_type().map_err(|why| why.to_string())?;
            if self.design.ports.len() + ty.width() > 512 {
                return Err("A VHDL macro can have at most 512 terminals.".into());
            }
            let first = self.design.nets;
            self.declare(&port.name, ty, pos)?;
            for signal in &self.design.signals[first..] {
                self.design.ports.push(Port {
                    name: signal.name.clone(),
                    input,
                });
            }
        }
        if self.design.ports.iter().all(|p| p.input) {
            return Err("Declare at least one output port.".into());
        }
        self.error_at = None;
        Ok(())
    }

    fn declare(&mut self, name: &str, ty: DigitalType, pos: Position) -> Result<(), String> {
        if self.design.nets + ty.width() > MAX_NETS {
            return Err("VHDL design exceeds 32768 expanded nets.".into());
        }
        if self
            .names
            .insert(
                name.to_ascii_lowercase(),
                Declaration {
                    first: self.design.nets,
                    ty,
                },
            )
            .is_some()
        {
            self.error_at = Some(pos);
            return Err(format!("Duplicate signal '{name}'."));
        }
        for terminal in ty.terminal_names(name).map_err(|why| why.to_string())? {
            self.design.signals.push(Signal {
                name: terminal,
                net: self.design.nets,
            });
            self.design.nets += 1;
            self.declarations.push(pos);
        }
        Ok(())
    }

    fn charge(&mut self, width: usize) -> Result<(), String> {
        self.remaining_bits = self
            .remaining_bits
            .checked_sub(width)
            .ok_or("VHDL vector expansion exceeds 131072 bits of operands.")?;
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
