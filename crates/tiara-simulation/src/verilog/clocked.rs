use super::{Drive, Parser, Position, expressions::scalar};
use crate::hdl::{Register, Reset};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Edge {
    net: usize,
    rising: bool,
}

struct Update {
    output: usize,
    data: usize,
    position: Position,
}

impl Parser<'_, '_> {
    fn edge(&mut self) -> Result<Edge, String> {
        let rising = self.take("posedge");
        if !rising && !self.take("negedge") {
            return Err("Clocked Verilog requires a posedge or negedge event.".into());
        }
        Ok(Edge {
            net: scalar(&self.signal()?)?,
            rising,
        })
    }

    fn condition(&mut self) -> Result<Edge, String> {
        self.require("(")?;
        let negated = self.take("!") || self.take("~");
        let net = scalar(&self.signal()?)?;
        let rising = if !negated && self.source[self.offset()..].starts_with("==") {
            self.require("=")?;
            self.require("=")?;
            let bits = self.literal(Some(1))?;
            let [value] = bits.as_slice() else {
                return Err("Compare the reset bit with zero or one.".into());
            };
            *value
        } else {
            !negated
        };
        self.require(")")?;
        Ok(Edge { net, rising })
    }

    fn nonblocking(&mut self) -> Result<Vec<usize>, String> {
        let targets = self.target(Drive::Clocked)?;
        if !self.source[self.offset()..].starts_with("<=") {
            return Err("Use nonblocking <= assignments in clocked Verilog.".into());
        }
        self.require("<")?;
        self.require("=")?;
        Ok(targets)
    }

    fn reset_values(&mut self) -> Result<BTreeMap<usize, (bool, Position)>, String> {
        let block = self.take("begin");
        let mut values = BTreeMap::new();
        loop {
            let position = self.locations.at(self.words);
            let targets = self.nonblocking()?;
            let bits = self.literal(Some(targets.len()))?;
            if targets.len() != bits.len() {
                return Err("Verilog reset width mismatch.".into());
            }
            for (output, value) in targets.into_iter().zip(bits) {
                if values.insert(output, (value, position)).is_some() {
                    return Err("Overlapping Verilog reset assignments.".into());
                }
            }
            self.require(";")?;
            if !block || self.take("end") {
                break;
            }
        }
        Ok(values)
    }

    fn updates(&mut self, block: bool) -> Result<Vec<Update>, String> {
        let mut updates = vec![];
        loop {
            let position = self.locations.at(self.words);
            let targets = self.nonblocking()?;
            let inputs = self.rhs(targets.len())?;
            updates.extend(
                targets
                    .into_iter()
                    .zip(inputs)
                    .map(|(output, data)| Update {
                        output,
                        data,
                        position,
                    }),
            );
            self.require(";")?;
            if !block || self.take("end") {
                break;
            }
        }
        Ok(updates)
    }

    pub(super) fn clocked(&mut self) -> Result<(), String> {
        self.words = &self.words[1..];
        self.require("@")?;
        self.require("(")?;
        let mut clock = self.edge()?;
        let mut extra = if self.take("or") || self.take(",") {
            Some(self.edge()?)
        } else {
            None
        };
        self.require(")")?;
        let block = self.take("begin");
        let mut values = BTreeMap::new();
        let (reset, updates) = if self.take("if") {
            let reset = self.condition()?;
            if let Some(edge) = &mut extra {
                if clock.net == reset.net {
                    std::mem::swap(&mut clock, edge);
                }
                if edge.net != reset.net || edge.rising != reset.rising {
                    return Err("Asynchronous Verilog reset and sensitivity edge disagree.".into());
                }
            }
            if clock.net == reset.net {
                return Err("Clock and reset must be distinct Verilog signals.".into());
            }
            values = self.reset_values()?;
            self.require("else")?;
            let nested = self.take("begin");
            let updates = self.updates(nested)?;
            if block {
                self.require("end")?;
            }
            (Some(reset), updates)
        } else {
            if extra.is_some() {
                return Err(
                    "An additional sensitivity edge requires an explicit asynchronous reset."
                        .into(),
                );
            }
            (None, self.updates(block)?)
        };

        // Data and target IDs are resolved in declaration order. Nothing is
        // assigned here: the event scheduler samples every RHS before commit.
        for Update {
            output,
            data,
            position,
        } in updates
        {
            let (reset, reset_statement) = if let Some(edge) = reset {
                let (value, at) = values
                    .remove(&output)
                    .ok_or("Reset and data branches must assign the same Verilog bits.")?;
                (
                    Some(Reset {
                        net: edge.net,
                        active_high: edge.rising,
                        asynchronous: extra.is_some(),
                        value,
                    }),
                    Some(at.statement(output)),
                )
            } else {
                (None, None)
            };
            self.design.registers.push(Register {
                clock: clock.net,
                rising: clock.rising,
                data,
                output,
                reset,
                reset_statement,
                initial_low: false,
            });
            self.design.statements.push(position.statement(output));
        }
        if !values.is_empty() {
            return Err("Reset and data branches must assign the same Verilog bits.".into());
        }
        Ok(())
    }
}
