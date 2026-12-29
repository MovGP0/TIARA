//! Parse one compilation unit without evaluating macros or opening files.
use super::{
    Argument, Direction, Edge, Expr, Instance, Kind, Message, Module, Op, Position, Process,
    Signal, Stmt, Task, Trigger,
};
use crate::hdl::Locations;
use std::collections::BTreeSet;
use tiara_hdl_syntax::Language;
use timing::Scale;

mod statements;
mod timing;

#[cfg(test)]
mod tests;

pub(super) fn parse(source: &str) -> Result<Vec<Module>, String> {
    if source.len() > 256 * 1024 {
        return Err("SystemVerilog source exceeds 256 KiB.".into());
    }
    let words = crate::hdl::tokens(source, Language::Verilog)
        .map_err(|why| why.replacen("Verilog line", "SystemVerilog line", 1))?;
    if words.len() > 32_768 {
        return Err("SystemVerilog source exceeds 32768 tokens.".into());
    }
    let mut parser = Parser {
        words: &words,
        locations: Locations::new(source, &words),
        scale: Scale::default(),
        names: BTreeSet::new(),
        error_at: None,
    };
    parser.modules().map_err(|why| {
        parser
            .error_at
            .unwrap_or_else(|| parser.pos())
            .diagnostic("SystemVerilog", &why)
    })
}

struct Parser<'s, 't> {
    words: &'t [&'s str],
    locations: Locations,
    scale: Scale,
    names: BTreeSet<&'s str>,
    error_at: Option<Position>,
}

#[derive(Clone, Copy)]
struct Declaration {
    direction: Direction,
    width: usize,
    wire: bool,
}

impl<'s> Parser<'s, '_> {
    fn pos(&self) -> Position {
        self.locations.at(self.words)
    }

    fn peek(&self) -> &'s str {
        self.words.first().copied().unwrap_or("<end of file>")
    }

    fn take(&mut self, word: &str) -> bool {
        if self.peek() == word && !self.words.is_empty() {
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
        if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') || reserved(name) {
            return Err(format!(
                "Unsupported '{name}', expected a simple identifier."
            ));
        }
        if name.len() > 256 {
            return Err("Identifier exceeds 256 bytes.".into());
        }
        self.words = &self.words[1..];
        Ok(name)
    }

    fn declare(&mut self) -> Result<String, String> {
        if self.names.len() >= 4096 {
            return Err("Module exceeds 4096 declarations.".into());
        }
        if !self.names.insert(self.peek()) {
            return Err(format!("Duplicate declaration '{}'.", self.peek()));
        }
        self.name().map(str::to_owned)
    }

    fn number(&mut self) -> Result<usize, String> {
        let n = self.peek().parse().map_err(|_| {
            format!(
                "Expected an unsigned decimal integer, found '{}'.",
                self.peek()
            )
        })?;
        self.words = &self.words[1..];
        Ok(n)
    }

    fn modules(&mut self) -> Result<Vec<Module>, String> {
        let mut modules = Vec::new();
        let mut names = BTreeSet::new();
        let mut defaults = self.time_declarations()?;
        while !self.words.is_empty() {
            if self.take("\x60timescale") {
                defaults = self.timescale()?;
                continue;
            }
            if modules.len() == 128 {
                return Err("Source exceeds 128 modules.".into());
            }
            self.require("module")?;
            if !names.insert(self.peek()) {
                return Err(format!("Duplicate module '{}'.", self.peek()));
            }
            self.scale = defaults;
            modules.push(self.module()?);
        }
        if modules.is_empty() {
            return Err("Expected at least one module.".into());
        }
        Ok(modules)
    }

    fn module(&mut self) -> Result<Module, String> {
        self.names.clear();
        let mut module = Module {
            name: self.name()?.to_owned(),
            unit_ps: 0,
            precision_ps: 0,
            signals: Vec::new(),
            processes: Vec::new(),
            instances: Vec::new(),
        };
        if self.take("(") && !self.take(")") {
            self.ports(&mut module)?;
        }
        self.require(";")?;
        self.scale = self.time_declarations()?;
        module.unit_ps = self.scale.unit_ps;
        module.precision_ps = self.scale.precision_ps;
        while !self.take("endmodule") {
            match self.peek() {
                "wire" | "logic" | "reg" => {
                    let decl = self.declaration(Direction::Local)?;
                    loop {
                        self.signal(&mut module, decl)?;
                        if !self.take(",") {
                            break;
                        }
                    }
                    self.require(";")?;
                }
                "initial" | "always" | "always_comb" | "always_ff" | "assign" => {
                    module.processes.push(self.process()?);
                }
                "<end of file>" => return Err(format!("Missing endmodule for '{}'.", module.name)),
                _ => module.instances.push(self.instance()?),
            }
        }
        if self.take(":") {
            self.require(&module.name)?;
        }
        Ok(module)
    }

    fn ports(&mut self, module: &mut Module) -> Result<(), String> {
        let mut previous = None;
        loop {
            let decl = if self.take("input") {
                self.declaration(Direction::Input)?
            } else if self.take("output") {
                self.declaration(Direction::Output)?
            } else {
                previous.ok_or_else(|| {
                    format!("Expected ANSI input or output, found '{}'.", self.peek())
                })?
            };
            self.signal(module, decl)?;
            previous = Some(decl);
            if self.take(")") {
                return Ok(());
            }
            self.require(",")?;
        }
    }

    fn declaration(&mut self, direction: Direction) -> Result<Declaration, String> {
        let explicit_wire = self.take("wire");
        let typed = self.take("logic") || (!explicit_wire && self.take("reg"));
        let wire = explicit_wire || !typed || direction == Direction::Input;
        self.take("unsigned");
        let width = if self.take("[") {
            let pos = self.pos();
            let msb = self.number()?;
            if msb > 63 {
                self.error_at = Some(pos);
                return Err(format!("Packed width [{msb}:0] exceeds 64 bits."));
            }
            self.require(":")?;
            self.require("0")?;
            self.require("]")?;
            msb + 1
        } else {
            1
        };
        Ok(Declaration {
            direction,
            width,
            wire,
        })
    }

    fn signal(&mut self, module: &mut Module, decl: Declaration) -> Result<(), String> {
        let pos = self.pos();
        let name = self.declare()?;
        let mut initial = None;
        if self.take("=") {
            if decl.direction != Direction::Local {
                return Err(format!("Port initializer on '{name}' is unsupported."));
            }
            let value = Expr::parse(&mut self.words)?;
            if decl.wire {
                module.processes.push(Process {
                    pos,
                    kind: Kind::Continuous(0),
                    body: Stmt {
                        pos,
                        op: Op::Assign {
                            name: name.clone(),
                            value,
                            nonblocking: false,
                            delay_ps: 0,
                        },
                    },
                });
            } else {
                initial = Some(value);
            }
        }
        module.signals.push(Signal {
            pos,
            name,
            direction: decl.direction,
            width: decl.width,
            wire: decl.wire,
            initial,
        });
        Ok(())
    }

    fn instance(&mut self) -> Result<Instance, String> {
        let pos = self.pos();
        let module = self.name()?.to_owned();
        let name = self.declare()?;
        self.require("(")?;
        let mut ports = Vec::new();
        let mut formals = BTreeSet::new();
        let named = self.peek() == ".";
        if !self.take(")") {
            loop {
                if named != (self.peek() == ".") {
                    return Err("Cannot mix positional and named port bindings.".into());
                }
                let formal = if self.take(".") {
                    if !formals.insert(self.peek()) {
                        return Err(format!("Duplicate binding for '{}'.", self.peek()));
                    }
                    let port = self.name()?.to_owned();
                    self.require("(")?;
                    Some(port)
                } else {
                    None
                };
                let actual = self.name()?.to_owned();
                if named {
                    self.require(")")?;
                }
                ports.push((formal, actual));
                if self.take(")") {
                    break;
                }
                self.require(",")?;
            }
        }
        self.require(";")?;
        Ok(Instance {
            pos,
            module,
            name,
            ports,
        })
    }
}

fn reserved(name: &str) -> bool {
    const KEYWORDS: &str = "accept_on alias always always_comb always_ff always_latch and assert assign assume
    automatic before begin bind bins binsof bit break buf bufif0 bufif1 byte case casex casez cell chandle
    checker class clocking cmos config const constraint context continue cover covergroup coverpoint cross
    deassign default defparam design disable dist do edge else end endcase endchecker endclass endclocking
    endconfig endfunction endgenerate endgroup endinterface endmodule endpackage endprimitive endprogram
    endproperty endspecify endsequence endtable endtask enum event eventually expect export extends extern
    final first_match for force foreach forever fork forkjoin function generate genvar global highz0 highz1
    if iff ifnone ignore_bins illegal_bins implements implies import incdir include initial inout input inside
    instance int integer interconnect interface intersect join join_any join_none large let liblist library
    local localparam logic longint macromodule matches medium modport module nand negedge nettype new nexttime
    nmos nor noshowcancelled not notif0 notif1 null or output package packed parameter pmos posedge primitive
    priority program property protected pull0 pull1 pulldown pullup pulsestyle_onevent pulsestyle_ondetect
    pure rand randc randcase randsequence rcmos real realtime ref reg reject_on release repeat restrict return
    rnmos rpmos rtran rtranif0 rtranif1 s_always s_eventually s_nexttime s_until s_until_with scalared
    sequence shortint shortreal showcancelled signed small solve specify specparam static string strong strong0
    strong1 struct super supply0 supply1 sync_accept_on sync_reject_on table tagged task this throughout time
    timeprecision timeunit tran tranif0 tranif1 tri tri0 tri1 triand trior trireg type typedef union unique
    unique0 unsigned until until_with untyped use uwire var vectored virtual void wait wait_order wand weak
    weak0 weak1 while wildcard wire with within wor xnor xor";
    KEYWORDS.split_ascii_whitespace().any(|k| k == name)
}
