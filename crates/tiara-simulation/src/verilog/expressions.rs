use super::{Gate, Logic, Parser};

impl Parser<'_, '_> {
    fn gate(&mut self, logic: Logic, inputs: Vec<usize>) -> usize {
        let output = self.design.nets;
        self.design.nets += 1;
        self.design.gates.push(Gate {
            output,
            inputs,
            logic,
            delay_ps: 0,
        });
        output
    }
    fn operand(&mut self, depth: usize) -> Result<usize, String> {
        if depth >= 64 {
            return Err("Verilog expression nesting exceeds 64 levels.".into());
        }
        if self.take("~") || self.take("!") {
            let net = self.operand(depth + 1)?;
            return Ok(self.gate(Logic::Not, vec![net]));
        }
        if self.take("(") {
            let net = self.expression(1, depth + 1)?;
            self.require(")")?;
            return Ok(net);
        }
        if matches!(self.peek(), "0" | "1") {
            let mut high = self.peek() == "1";
            self.words = &self.words[1..];
            if self.take("'") {
                if !high {
                    return Err("Use a one-bit literal.".into());
                }
                high = match self.peek() {
                    "b0" | "B0" => false,
                    "b1" | "B1" => true,
                    _ => return Err("Expected 1'b0 or 1'b1.".into()),
                };
                self.words = &self.words[1..];
            }
            let net = self.design.nets;
            self.design.nets += 1;
            self.design.constants.push((net, high));
            return Ok(net);
        }
        self.signal()
    }

    fn expression(&mut self, min: u8, depth: usize) -> Result<usize, String> {
        let start = self.words;
        let mut left = self.operand(depth)?;
        loop {
            let tail = &self.source[self.offset()..];
            let (rank, logic, invert, count) = match self.peek() {
                "|" if tail.starts_with("||") => (1, Logic::Or, false, 2),
                "&" if tail.starts_with("&&") => (2, Logic::And, false, 2),
                "|" => (3, Logic::Or, false, 1),
                "^" | "~" if tail.starts_with("^~") || tail.starts_with("~^") => {
                    (4, Logic::Xor, true, 2)
                }
                "^" => (4, Logic::Xor, false, 1),
                "&" => (5, Logic::And, false, 1),
                _ => break,
            };
            if rank < min {
                break;
            }
            self.words = &self.words[count..];
            let right = self.expression(rank + 1, depth + 1)?;
            left = self.gate(logic, vec![left, right]);
            if invert {
                left = self.gate(Logic::Not, vec![left]);
            }
        }
        if depth == 0 {
            check_width(&start[..start.len() - self.words.len()])?;
        }
        Ok(left)
    }

    pub(super) fn assign(&mut self, output: usize, delay_ps: u64) -> Result<(), String> {
        let before = self.design.gates.len();
        let value = self.expression(1, 0)?;
        if self.design.gates.len() == before {
            self.design.gates.push(Gate {
                output,
                delay_ps,
                logic: Logic::Buffer,
                inputs: vec![value],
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

    pub(super) fn primitive(&mut self) -> Result<(), String> {
        let mut start = self.locations.at(self.words);
        let kind = self.peek();
        self.words = &self.words[1..];
        let delay_ps = self.delay()?;
        loop {
            if self.peek() != "(" {
                let name = self.name()?;
                if self.nets.contains_key(name) || !self.instances.insert(name) {
                    return Err(format!("Duplicate instance '{name}'."));
                }
            }
            self.require("(")?;
            let output = self.target()?;
            self.require(",")?;
            let mut inputs = vec![self.expression(1, 0)?];
            while self.take(",") {
                inputs.push(self.expression(1, 0)?);
            }
            self.require(")")?;
            let logic = match kind {
                "buf" | "not" if inputs.len() != 1 => {
                    return Err("Use a single output for buf or not.".into());
                }
                "buf" => Logic::Buffer,
                "not" => Logic::Not,
                "and" => Logic::And,
                "or" => Logic::Or,
                "xor" => Logic::Xor,
                "nand" => Logic::Nand,
                "nor" => Logic::Nor,
                "xnor" => {
                    let xor = self.gate(Logic::Xor, inputs);
                    inputs = vec![xor];
                    Logic::Not
                }
                _ => return Err(format!("Unsupported gate '{kind}'.")),
            };
            self.design.gates.push(Gate {
                logic,
                inputs,
                output,
                delay_ps,
            });
            self.design.statements.push(start.statement(output));
            if !self.take(",") {
                break;
            }
            start = self.locations.at(self.words);
        }
        Ok(())
    }
}

// Unsized decimals can introduce upper bits. Complement and XNOR can set
// those bits, and a logical operator tests the entire vector for nonzero.
// In that case the scalar least significant bit is insufficient.
fn check_width(words: &[&str]) -> Result<(), String> {
    let logical = words.contains(&"!")
        || words
            .windows(2)
            .any(|w| matches!(w, ["&", "&"] | ["|", "|"]));
    if logical
        && words.contains(&"~")
        && words
            .iter()
            .enumerate()
            .any(|(index, &word)| matches!(word, "0" | "1") && words.get(index + 1) != Some(&"'"))
    {
        return Err("Use 1'b0 or 1'b1 instead of unsized integers when mixing complement and logical operators.".into());
    }
    Ok(())
}
