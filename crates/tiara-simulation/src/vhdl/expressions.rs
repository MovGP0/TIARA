use super::{Gate, Parser, Scalar};
use crate::logic_gate::Logic;

impl<'s> Parser<'s, '_> {
    pub(super) fn assignment(&mut self) -> Result<(), String> {
        let start = self.locations.at(self.words);
        self.error_at = Some(start);
        let target = self.name()?;
        let output = self.lookup(target)?;
        if self.design.ports.get(output).is_some_and(|p| p.input) {
            return Err(format!("Cannot drive input port '{target}'."));
        }
        self.error_at = None;
        if !self.source[self.offset()..].starts_with("<=") {
            return Err(format!("Expected '<=' after '{target}'."));
        }
        self.require("<")?;
        self.require("=")?;
        let before = self.design.gates.len();
        let value = self.expression(self.types[output], 0)?;
        let delay_ps = if self.take("after") { self.delay()? } else { 0 };
        self.require(";")?;
        self.design.statements.push(start.statement(output));
        // A bare signal or literal needs its own driver. For a compound
        // expression, drive the assigned signal with the last operation.
        if self.design.gates.len() == before {
            self.design.gates.push(Gate {
                logic: Logic::Buffer,
                inputs: vec![value],
                output,
                delay_ps,
            });
        } else if let Some(last) = self.design.gates.last_mut() {
            debug_assert_eq!(last.output, value);
            debug_assert_eq!(self.design.nets, value + 1);
            last.output = output;
            last.delay_ps = delay_ps;
            self.design.nets -= 1;
        }
        Ok(())
    }

    fn gate(&mut self, logic: Logic, inputs: Vec<usize>) -> usize {
        let output = self.design.nets;
        self.design.nets += 1;
        self.design.gates.push(Gate {
            logic,
            inputs,
            output,
            delay_ps: 0,
        });
        output
    }

    fn operand(&mut self, ty: Scalar, depth: usize) -> Result<usize, String> {
        let negate = self.take("not");
        let value = if self.take("(") {
            if depth >= 32 {
                return Err("VHDL expressions allow at most 32 nested parentheses.".into());
            }
            let net = self.expression(ty, depth + 1)?;
            self.require(")")?;
            net
        } else if matches!(self.peek(), "'0'" | "'1'") {
            let high = self.peek() == "'1'";
            self.words = &self.words[1..];
            let net = self.design.nets;
            self.design.nets += 1;
            self.design.constants.push((net, high));
            net
        } else {
            self.error_at = Some(self.locations.at(self.words));
            let name = self.name()?;
            let net = self.lookup(name)?;
            if self.types[net] != ty {
                return Err(format!(
                    "Signal '{name}' mixes bit and std_logic without conversion."
                ));
            }
            self.error_at = None;
            net
        };
        Ok(if negate {
            self.gate(Logic::Not, vec![value])
        } else {
            value
        })
    }

    fn expression(&mut self, ty: Scalar, depth: usize) -> Result<usize, String> {
        let mut left = self.operand(ty, depth)?;
        let operator = self.peek().to_ascii_lowercase();
        let logic = match operator.as_str() {
            "and" => Logic::And,
            "or" => Logic::Or,
            "xor" | "xnor" => Logic::Xor,
            "nand" => Logic::Nand,
            "nor" => Logic::Nor,
            _ => return Ok(left),
        };
        // One chain of the same operator is legal at this level. NAND and
        // NOR are non-associative. A different operator requires parentheses.
        while self.take(&operator) {
            let right = self.operand(ty, depth)?;
            left = self.gate(logic, vec![left, right]);
            if operator == "xnor" {
                left = self.gate(Logic::Not, vec![left]);
            }
            if matches!(logic, Logic::Nand | Logic::Nor) {
                break;
            }
        }
        Ok(left)
    }

    fn delay(&mut self) -> Result<u64, String> {
        let start = self.offset();
        let whole = self.digits()?;
        let fraction = if self.take(".") { self.digits()? } else { "" };
        if !fraction.is_empty()
            && !self.source[start + whole.len()..].starts_with(&format!(".{fraction}"))
        {
            return Err("Do not split a decimal delay literal.".into());
        }
        let places = match self.peek().to_ascii_lowercase().as_str() {
            "ps" => 0,
            "ns" => 3,
            "us" => 6,
            "ms" => 9,
            "sec" => 12,
            _ => return Err("Use a delay in ps, ns, us, ms or sec.".into()),
        };
        let fraction = fraction.trim_end_matches('0');
        if fraction.len() > places {
            return Err("VHDL delays must be whole picoseconds.".into());
        }
        // Build integer ticks directly. Rounding a floating-point time can
        // merge two distinct edges or erase a narrow pulse.
        let ticks = format!("{whole}{fraction}{}", "0".repeat(places - fraction.len()))
            .parse::<u64>()
            .ok()
            .filter(|&t| t < 1 << 53)
            .ok_or("VHDL delay exceeds the supported time range.")?;
        self.words = &self.words[1..];
        Ok(ticks)
    }

    fn digits(&mut self) -> Result<&'s str, String> {
        let word = self.peek();
        if word.is_empty() || !word.bytes().all(|c| c.is_ascii_digit()) {
            return Err("Expected a non-negative decimal delay followed by a time unit.".into());
        }
        self.words = &self.words[1..];
        Ok(word)
    }
}
