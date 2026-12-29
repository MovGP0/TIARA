use super::{Direction, Module, Parser, Port, Position, Signal};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Implicit,
    Wire,
    Reg,
    Logic,
}

#[derive(Clone, Copy)]
pub(super) enum Drive {
    Continuous,
    Comb,
    Clocked,
}

#[derive(Clone, Copy)]
pub(super) struct Bus {
    first: usize,
    bounds: Option<(u16, u16)>,
    kind: Kind,
}

fn index(word: &str) -> Result<u16, String> {
    word.parse()
        .map_err(|_| format!("Expected a literal Verilog index in 0..=65535, found '{word}'."))
}

fn qualifiers(words: &[&str]) -> Result<(Kind, Option<(u16, u16)>), String> {
    let (kind, words) = match words {
        ["wire", tail @ ..] => (Kind::Wire, tail),
        ["reg", tail @ ..] => (Kind::Reg, tail),
        ["logic", tail @ ..] => (Kind::Logic, tail),
        _ => (Kind::Implicit, words),
    };
    let words = words.strip_prefix(&["unsigned"]).unwrap_or(words);
    let bounds = match words {
        [] => None,
        ["[", left, ":", right, "]"] => {
            let (a, b) = (index(left)?, index(right)?);
            if a.abs_diff(b) >= 64 {
                return Err("Use a Verilog vector width of 1 to 64 bits.".into());
            }
            Some((a, b))
        }
        _ => {
            return Err(format!(
                "Unsupported Verilog port type or packed range '{}'.",
                words.join(" ")
            ));
        }
    };
    Ok((kind, bounds))
}

impl Bus {
    fn nets(self, selection: Option<(u16, u16)>) -> Result<Vec<usize>, String> {
        let Some((left, right)) = self.bounds else {
            if selection.is_some() {
                return Err("Cannot select a bit of a scalar Verilog signal.".into());
            }
            return Ok(vec![self.first]);
        };
        let (a, b) = selection.unwrap_or((left, right));
        let valid = left.min(right)..=left.max(right);
        if !valid.contains(&a) || !valid.contains(&b) || (a != b && (a < b) != (left < right)) {
            return Err(format!(
                "Selection [{a}:{b}] is outside [{left}:{right}] or reverses its direction."
            ));
        }
        let start = self.first + usize::from(a.abs_diff(left));
        Ok((start..=start + usize::from(a.abs_diff(b))).collect())
    }
}

impl Parser<'_, '_> {
    pub(super) fn qualifiers(&mut self) -> Result<(Kind, Option<(u16, u16)>), String> {
        let start = self.words;
        if matches!(self.peek(), "wire" | "logic" | "reg") {
            self.words = &self.words[1..];
        }
        self.take("unsigned");
        if self.take("[") {
            self.index()?;
            self.require(":")?;
            self.index()?;
            self.require("]")?;
        }
        qualifiers(&start[..start.len() - self.words.len()])
    }

    fn index(&mut self) -> Result<u16, String> {
        let value = index(self.peek())?;
        self.words = &self.words[1..];
        Ok(value)
    }

    fn declare(
        &mut self,
        name: &str,
        pos: Position,
        bus: Bus,
        terminals: Vec<String>,
    ) -> Result<(), String> {
        if self.instances.contains(name) || self.nets.insert(name.to_owned(), bus).is_some() {
            self.error_at = Some(pos);
            return Err(format!("Duplicate declaration '{name}'."));
        }
        self.capacity(terminals.len())?;
        for name in terminals {
            self.declarations.push(pos);
            self.design.signals.push(Signal {
                name,
                net: self.design.nets,
            });
            self.design.nets += 1;
        }
        Ok(())
    }

    pub(super) fn capacity(&self, additional: usize) -> Result<(), String> {
        if self.design.nets + additional > 32768 {
            return Err("Expanded Verilog design exceeds 32768 nets.".into());
        }
        Ok(())
    }

    pub(super) fn signal(&mut self) -> Result<Vec<usize>, String> {
        self.error_at = Some(self.locations.at(self.words));
        let name = self.name()?;
        let bus = *self
            .nets
            .get(name)
            .ok_or_else(|| format!("Undeclared Verilog signal '{name}'."))?;
        let selection = if self.take("[") {
            let a = self.index()?;
            let b = if self.take(":") { self.index()? } else { a };
            self.require("]")?;
            Some((a, b))
        } else {
            None
        };
        let nets = bus.nets(selection)?;
        self.error_at = None;
        Ok(nets)
    }

    pub(super) fn target(&mut self, drive: Drive) -> Result<Vec<usize>, String> {
        let pos = self.locations.at(self.words);
        let name = self.peek();
        let outputs = self.signal()?;
        self.error_at = Some(pos);
        if let Some(port) = self.design.ports.get(outputs[0]).filter(|p| p.input) {
            return Err(format!("Cannot drive input '{}'.", port.name));
        }
        let kind = self.nets[name].kind;
        match drive {
            Drive::Continuous if kind == Kind::Reg => {
                return Err(format!("Cannot continuously drive Verilog reg '{name}'."));
            }
            Drive::Comb if kind != Kind::Logic => {
                return Err("Use a logic variable as the always_comb output.".into());
            }
            Drive::Clocked if !matches!(kind, Kind::Reg | Kind::Logic) => {
                return Err(format!("Declare clocked output '{name}' as reg or logic."));
            }
            _ => {}
        }
        self.error_at = None;
        Ok(outputs)
    }

    pub(super) fn header(&mut self, module: &Module) -> Result<bool, String> {
        self.require("module")?;
        self.name()?;
        self.require("(")?;
        let ansi = matches!(self.peek(), "input" | "output");
        for (i, port) in module.ports.iter().enumerate() {
            if i > 0 {
                self.require(",")?;
            }
            if ansi && (self.take("input") || self.take("output")) {
                self.qualifiers()?;
            }
            let pos = self.locations.at(self.words);
            let name = self.name()?;
            if name != port.name {
                return Err("Inconsistent Verilog port order.".into());
            }
            let (kind, bounds) =
                qualifiers(&port.qualifiers.split_whitespace().collect::<Vec<_>>())?;
            if port.electrical
                || port.direction == Direction::InOut
                || (port.direction == Direction::Input && kind == Kind::Reg)
            {
                return Err(format!("Use digital input or output ports for '{name}'."));
            }
            let names = port.terminal_names().map_err(|e| e.to_string())?;
            if self.design.ports.len() + names.len() > 512 {
                return Err("Use at most 512 expanded Verilog terminals.".into());
            }
            let bus = Bus {
                first: self.design.nets,
                bounds,
                kind,
            };
            self.design.ports.extend(names.iter().map(|name| Port {
                name: name.clone(),
                input: port.direction == Direction::Input,
            }));
            self.declare(name, pos, bus, names)?;
        }
        self.require(")")?;
        self.require(";")?;
        if self.design.ports.iter().all(|p| p.input) {
            return Err("Declare at least one Verilog output.".into());
        }
        Ok(ansi)
    }

    pub(super) fn internal(&mut self, mut start: Position, ansi: bool) -> Result<(), String> {
        let (kind, bounds) = self.qualifiers()?;
        loop {
            let pos = self.locations.at(self.words);
            let name = self.name()?;
            let bus = Bus {
                first: self.design.nets,
                bounds,
                kind,
            };
            // Old-style modules may declare the variable separately from
            // the port, e.g. output [3:0] q; reg [3:0] q;
            if !ansi
                && kind == Kind::Reg
                && let Some(old) = self.nets.get_mut(name)
                && old.bounds == bounds
                && old.kind == Kind::Implicit
                && self.design.ports.get(old.first).is_some_and(|p| !p.input)
            {
                old.kind = kind;
            } else {
                let names = if let Some((a, b)) = bounds {
                    (0..=a.abs_diff(b))
                        .map(|d| {
                            let i = if a > b { a - d } else { a + d };
                            format!("{name}[{i}]")
                        })
                        .collect()
                } else {
                    vec![name.to_owned()]
                };
                self.declare(name, pos, bus, names)?;
            }
            if self.take("=") {
                if kind != Kind::Wire {
                    return Err("A variable initializer runs once. Use a continuous assign or the SystemVerilog Test Bench.".into());
                }
                self.assign(&bus.nets(None)?, 0, start)?;
            }
            if !self.take(",") {
                break;
            }
            start = self.locations.at(self.words);
        }
        Ok(())
    }
}
