use super::{Gate, MAX_NETS, Parser, Scalar};
use crate::hdl::Position;
use crate::logic_gate::Logic;

pub(super) struct Bits {
    pub nets: Vec<usize>,
    pub vector: bool,
    pub element: Scalar,
}

impl Bits {
    pub fn compatible(&self, vector: bool, width: usize) -> Result<(), String> {
        if self.vector != vector {
            return Err("Cannot mix a scalar and a vector without selection or conversion.".into());
        }
        if self.nets.len() != width {
            return Err(format!(
                "VHDL width mismatch. Expected {} bits, found {width}.",
                self.nets.len()
            ));
        }
        Ok(())
    }
}

impl<'s> Parser<'s, '_> {
    pub(super) fn selection(&mut self) -> Result<Bits, String> {
        self.error_at = Some(self.locations.at(self.words));
        let name = self.name()?;
        let decl = self
            .names
            .get(&name.to_ascii_lowercase())
            .copied()
            .ok_or_else(|| format!("Unknown VHDL signal '{name}'."))?;
        let mut start = 0;
        let mut width = decl.ty.width();
        let mut vector = decl.ty.range.is_some();
        if self.take("(") {
            let range = decl
                .ty
                .range
                .ok_or_else(|| format!("'{name}' is a scalar."))?;
            let offset = |word: &str| {
                word.parse::<u32>()
                    .ok()
                    .and_then(|i| range.offset(i))
                    .ok_or_else(|| {
                        format!("Expected an in-range literal index for '{name}', found '{word}'.")
                    })
            };
            start = offset(self.peek())?;
            self.words = &self.words[1..];
            if self.take(")") {
                vector = false;
                width = 1;
            } else {
                self.require(if range.ascending() { "to" } else { "downto" })?;
                let end = offset(self.peek())?;
                self.words = &self.words[1..];
                self.require(")")?;
                width = end
                    .checked_sub(start)
                    .ok_or("Null VHDL slices are unsupported.")?
                    + 1;
            }
        }
        self.charge(width)?;
        let first = decl.first + start;
        self.error_at = None;
        Ok(Bits {
            nets: (first..first + width).collect(),
            vector,
            element: decl.ty.element,
        })
    }

    pub(super) fn target(&mut self) -> Result<(Position, Bits), String> {
        let start = self.locations.at(self.words);
        let target = self.peek();
        let bits = self.selection()?;
        if self.design.ports.get(bits.nets[0]).is_some_and(|p| p.input) {
            self.error_at = Some(start);
            return Err(format!("Cannot drive input port '{target}'."));
        }
        if !self.source[self.offset()..].starts_with("<=") {
            return Err(format!("Expected '<=' after '{target}'."));
        }
        self.require("<")?;
        self.require("=")?;
        Ok((start, bits))
    }

    pub(super) fn assignment(&mut self) -> Result<(), String> {
        let (start, target) = self.target()?;
        let before = self.design.gates.len();
        let data = self.data(&target)?;
        let delay_ps = if self.take("after") { self.delay()? } else { 0 };
        self.require(";")?;
        for (output, value) in target.nets.into_iter().zip(data) {
            self.design.statements.push(start.statement(output));
            // Preserve the scalar fast path. For a concatenation the last
            // operation may produce a different bit than the last output.
            if !target.vector
                && self.design.gates.len() != before
                && let Some(last) = self.design.gates.last_mut()
            {
                debug_assert_eq!(last.output, value);
                last.output = output;
                last.delay_ps = delay_ps;
                self.design.nets -= 1;
            } else {
                self.design.gates.push(Gate {
                    logic: Logic::Buffer,
                    inputs: vec![value],
                    output,
                    delay_ps,
                });
            }
        }
        Ok(())
    }

    fn net(&mut self) -> Result<usize, String> {
        if self.design.nets >= MAX_NETS {
            return Err("VHDL design exceeds 32768 expanded nets.".into());
        }
        let net = self.design.nets;
        self.design.nets += 1;
        Ok(net)
    }

    fn gate(&mut self, logic: Logic, inputs: Vec<usize>) -> Result<usize, String> {
        let output = self.net()?;
        self.design.gates.push(Gate {
            logic,
            inputs,
            output,
            delay_ps: 0,
        });
        Ok(output)
    }

    pub(super) fn data(&mut self, target: &Bits) -> Result<Vec<usize>, String> {
        let result = self.expression(target, 0)?;
        target.compatible(result.vector, result.nets.len())?;
        Ok(result.nets)
    }

    pub(super) fn literal(&mut self, target: &Bits) -> Result<Option<(bool, Vec<bool>)>, String> {
        let word = self.peek();
        let (vector, bits) = if matches!(word, "'0'" | "'1'") {
            self.words = &self.words[1..];
            (false, vec![word == "'1'"])
        } else if word.starts_with('"') {
            let text = &word[1..word.len() - 1];
            if text.is_empty() || !text.bytes().all(|c| matches!(c, b'0' | b'1')) {
                return Err("VHDL vector literals require one or more binary digits.".into());
            }
            self.words = &self.words[1..];
            (true, text.bytes().map(|b| b == b'1').collect())
        } else if word == "("
            && self
                .words
                .get(1)
                .is_some_and(|s| s.eq_ignore_ascii_case("others"))
        {
            self.require("(")?;
            self.require("others")?;
            if !self.source[self.offset()..].starts_with("=>") {
                return Err("Expected '=>' after others.".into());
            }
            self.require("=")?;
            self.require(">")?;
            let high = self.take("'1'");
            if !high {
                self.require("'0'")?;
            }
            self.require(")")?;
            (true, vec![high; target.nets.len()])
        } else {
            return Ok(None);
        };
        self.charge(bits.len())?;
        Ok(Some((vector, bits)))
    }

    fn operand(&mut self, target: &Bits, depth: usize) -> Result<Bits, String> {
        let negate = self.take("not");
        let mut value = if let Some((vector, bits)) = self.literal(target)? {
            let mut nets = Vec::with_capacity(bits.len());
            for high in bits {
                let net = self.net()?;
                self.design.constants.push((net, high));
                nets.push(net);
            }
            Bits {
                nets,
                vector,
                element: target.element,
            }
        } else if self.take("(") {
            if depth >= 32 {
                return Err("VHDL expressions allow at most 32 nested parentheses.".into());
            }
            let bits = self.expression(target, depth + 1)?;
            self.require(")")?;
            bits
        } else {
            let name = self.peek();
            let bits = self.selection()?;
            if bits.element != target.element {
                return Err(format!(
                    "Signal '{name}' mixes bit and std_logic without conversion."
                ));
            }
            bits
        };
        if negate {
            for id in &mut value.nets {
                *id = self.gate(Logic::Not, vec![*id])?;
            }
        }
        Ok(value)
    }

    fn concatenate(&mut self, target: &Bits, depth: usize) -> Result<Bits, String> {
        let mut value = self.operand(target, depth)?;
        while self.take("&") {
            let right = self.operand(target, depth)?;
            if value.nets.len() + right.nets.len() > 512 {
                return Err("VHDL concatenation exceeds 512 bits.".into());
            }
            value.nets.extend(right.nets);
            value.vector = true;
        }
        Ok(value)
    }

    fn expression(&mut self, target: &Bits, depth: usize) -> Result<Bits, String> {
        let mut left = self.concatenate(target, depth)?;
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
            let right = self.concatenate(target, depth)?;
            left.compatible(right.vector, right.nets.len())?;
            for (id, other) in left.nets.iter_mut().zip(right.nets) {
                *id = self.gate(logic, vec![*id, other])?;
                if operator == "xnor" {
                    *id = self.gate(Logic::Not, vec![*id])?;
                }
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
