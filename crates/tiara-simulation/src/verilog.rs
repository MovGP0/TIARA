//! Scalar Verilog modules for Digital Timing Analysis.
//!
//! The module header fixes terminal order for both styles of port declaration.
//! Internal wires, constants and expression nodes have instance-local IDs.

use crate::hdl::{Design, Gate, Port};
use std::collections::{BTreeMap, BTreeSet};
use tiara_circuit::logic_gate::Logic;
use tiara_format_verilog::{Direction, Module};
use tiara_hdl_syntax::{Language, tokens};

mod expressions;
mod timing;

struct Parser<'s, 't> {
    source: &'s str,
    words: &'t [&'s str],
    design: Design,
    nets: BTreeMap<String, usize>,
    instances: BTreeSet<&'s str>,
    unit_ps: u64,
    precision_ps: u64,
}

/// Compile one combinational module to the shared gate network. In the
/// absence of a timescale directive the unit is 1 ns and precision is 1 ps.
///
/// # Errors
/// Returns diagnostics for invalid or unsupported source, conflicting
/// drivers, combinational loops and exceeded resource limits.
pub fn compile(source: &str) -> Result<Design, String> {
    if source.len() > 256 * 1024 {
        return Err("Verilog source exceeds 256 KiB.".into());
    }
    let words = tokens(source, Language::Verilog).map_err(|why| format!("Verilog: {why}"))?;
    if words.len() > 32_768 || words.iter().any(|w| w.len() > 128) {
        return Err("Verilog source exceeds 32768 tokens or 128 bytes per token.".into());
    }
    let file = tiara_format_verilog::Design::parse(source.as_bytes())
        .map_err(|why| format!("Verilog: {why}"))?;
    let [module] = file.modules() else {
        return Err("Use one Verilog module per macro.".into());
    };
    if module.analog || !module.parameters.is_empty() || !file.includes().is_empty() {
        return Err("Verilog macros cannot use analog blocks, parameters or includes.".into());
    }
    let mut parser = Parser {
        source,
        words: &words,
        design: Design {
            entity: module.name.clone(),
            ports: vec![],
            nets: 0,
            gates: vec![],
            constants: vec![],
        },
        nets: BTreeMap::new(),
        instances: BTreeSet::new(),
        unit_ps: 1000,
        precision_ps: 1,
    };
    parser.parse(module).map_err(|why| {
        let line = source[..parser.offset()].split('\n').count();
        format!("Verilog line {line}: {why}")
    })?;
    Ok(parser.design)
}

impl<'s> Parser<'s, '_> {
    fn peek(&self) -> &'s str {
        self.words.first().copied().unwrap_or("")
    }
    fn offset(&self) -> usize {
        self.words.first().map_or(self.source.len(), |t| {
            t.as_ptr().addr() - self.source.as_ptr().addr()
        })
    }
    fn take(&mut self, word: &str) -> bool {
        if self.words.first() == Some(&word) {
            self.words = &self.words[1..];
            true
        } else {
            false
        }
    }
    fn require(&mut self, word: &str) -> Result<(), String> {
        if self.take(word) {
            Ok(())
        } else {
            Err(format!("Expected '{word}', found '{}'.", self.peek()))
        }
    }
    fn name(&mut self) -> Result<&'s str, String> {
        let name = self.peek();
        let reserved="always and assign automatic begin buf bufif0 bufif1 case casex casez cell cmos config
        deassign default defparam design disable edge else end endcase endconfig endfunction endgenerate endmodule
        endprimitive endspecify endtable endtask event for force forever fork function generate genvar highz0 highz1
        if ifnone incdir include initial inout input instance integer join large liblist library localparam macromodule
        medium module nand negedge nmos nor noshowcancelled not notif0 notif1 or output parameter pmos posedge primitive
        pull0 pull1 pulldown pullup pulsestyle_onevent pulsestyle_ondetect rcmos real realtime reg release repeat rnmos
        rpmos rtran rtranif0 rtranif1 scalared showcancelled signed small specify specparam strong0 strong1 supply0
        supply1 table task time tran tranif0 tranif1 tri tri0 tri1 triand trior trireg unsigned use uwire vectored
        wait wand weak0 weak1 while wire wor xnor xor";
        if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            || reserved.split_whitespace().any(|w| w == name)
        {
            return Err(format!(
                "Expected a simple Verilog identifier, found '{name}'."
            ));
        }
        self.words = &self.words[1..];
        Ok(name)
    }

    fn declare(&mut self, name: &str) -> Result<usize, String> {
        let net = self.design.nets;
        if self.instances.contains(name) || self.nets.insert(name.to_owned(), net).is_some() {
            return Err(format!("Duplicate declaration '{name}'."));
        }
        self.design.nets += 1;
        Ok(net)
    }

    fn signal(&mut self) -> Result<usize, String> {
        let name = self.name()?;
        self.nets
            .get(name)
            .copied()
            .ok_or_else(|| format!("Undeclared Verilog signal '{name}'."))
    }

    fn target(&mut self) -> Result<usize, String> {
        let output = self.signal()?;
        if let Some(port) = self.design.ports.get(output).filter(|p| p.input) {
            return Err(format!("Cannot drive input '{}'.", port.name));
        }
        Ok(output)
    }

    fn header(&mut self, module: &Module) -> Result<bool, String> {
        self.require("module")?;
        self.name()?;
        self.require("(")?;
        if !(1..=512).contains(&module.ports.len()) {
            return Err("Use between 1 and 512 Verilog ports.".into());
        }
        let ansi = matches!(self.peek(), "input" | "output");
        for (index, port) in module.ports.iter().enumerate() {
            if index > 0 {
                self.require(",")?;
            }
            if ansi && (self.take("input") || self.take("output")) {
                self.take("wire");
            }
            if port.electrical
                || port.direction == Direction::InOut
                || !matches!(port.qualifiers.as_str(), "" | "wire")
            {
                return Err(format!(
                    "Use scalar input or output wires for '{}'.",
                    port.name
                ));
            }
            let name = self.name()?;
            if name != port.name {
                return Err("Inconsistent Verilog port order.".into());
            }
            self.declare(name)?;
            self.design.ports.push(Port {
                name: port.name.clone(),
                input: port.direction == Direction::Input,
            });
        }
        self.require(")")?;
        self.require(";")?;
        if self.design.ports.iter().all(|p| p.input) {
            return Err("Declare at least one Verilog output.".into());
        }
        Ok(ansi)
    }

    fn parse(&mut self, module: &Module) -> Result<(), String> {
        if self.take("\x60timescale") {
            self.timescale()?;
        }
        let ansi = self.header(module)?;
        while !self.take("endmodule") {
            match self.peek() {
                "input" | "output" if !ansi => {
                    self.words = &self.words[1..];
                    self.take("wire");
                    self.name()?;
                    while self.take(",") {
                        self.name()?;
                    }
                }
                "wire" => {
                    self.take("wire");
                    loop {
                        let name = self.name()?;
                        let output = self.declare(name)?;
                        if self.take("=") {
                            self.assign(output, 0)?;
                        }
                        if !self.take(",") {
                            break;
                        }
                    }
                }
                "assign" => {
                    self.take("assign");
                    let delay = self.delay()?;
                    loop {
                        let output = self.target()?;
                        self.require("=")?;
                        self.assign(output, delay)?;
                        if !self.take(",") {
                            break;
                        }
                    }
                }
                "and" | "or" | "xor" | "nand" | "nor" | "xnor" | "buf" | "not" => {
                    self.primitive()?;
                }
                other => {
                    return Err(format!(
                        "Unsupported Verilog statement '{other}'. Use wire, assign or gate primitives."
                    ));
                }
            }
            self.require(";")?;
        }
        if !self.words.is_empty() {
            return Err("Unexpected text after endmodule.".into());
        }
        self.verify()
    }

    fn verify(&self) -> Result<(), String> {
        let mut driven = vec![false; self.design.nets];
        for gate in &self.design.gates {
            if std::mem::replace(&mut driven[gate.output], true) {
                let name = self
                    .nets
                    .iter()
                    .find(|&(_, &n)| n == gate.output)
                    .map_or("?", |(k, _)| k.as_str());
                return Err(format!("Multiple drivers for '{name}'."));
            }
        }
        for (name, &id) in &self.nets {
            if !driven[id] && !self.design.ports.get(id).is_some_and(|p| p.input) {
                return Err(format!("Signal '{name}' has no driver."));
            }
        }
        self.design.verify_acyclic(&self.nets)
    }
}

#[cfg(test)]
mod tests;
