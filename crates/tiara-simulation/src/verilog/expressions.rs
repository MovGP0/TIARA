use super::{Drive, Gate, Logic, Parser, Position};

pub(super) fn scalar(bits: &[usize]) -> Result<usize, String> {
    let [bit] = bits else {
        return Err("Expected one Verilog bit. Select an individual bit of the vector.".into());
    };
    Ok(*bit)
}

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
    pub(super) fn literal(&mut self, context: Option<usize>) -> Result<Vec<bool>, String> {
        if self.take("'") {
            let width = context.ok_or("An unbased literal needs an assignment width.")?;
            let value = match self.peek() {
                "0" => false,
                "1" => true,
                _ => return Err("Use '0 or '1 for a binary register value.".into()),
            };
            self.words = &self.words[1..];
            return Ok(vec![value; width]);
        }
        let size = self
            .peek()
            .replace('_', "")
            .parse::<u64>()
            .map_err(|_| "Expected an unsigned constant.")?;
        self.words = &self.words[1..];
        let (width, value) = if self.take("'") {
            if !(1..=64).contains(&size) {
                return Err("Expected a literal width from 1 to 64 bits.".into());
            }
            let token = self.peek();
            let radix = match token.as_bytes().first() {
                Some(b'b' | b'B') => 2,
                Some(b'h' | b'H') => 16,
                Some(b'o' | b'O') => 8,
                Some(b'd' | b'D') => 10,
                _ => {
                    return Err(
                        "Use a sized unsigned binary, octal, decimal or hexadecimal literal."
                            .into(),
                    );
                }
            };
            self.words = &self.words[1..];
            let mut digits = &token[1..];
            if digits.is_empty() {
                digits = self.peek();
                self.words = self.words.get(1..).unwrap_or_default();
            }
            if digits.starts_with('_') {
                return Err("Missing leading digit in Verilog literal.".into());
            }
            let value = u64::from_str_radix(&digits.replace('_', ""), radix)
                .map_err(|_| "Expected a known binary value without X or Z, up to 64 bits.")?;
            (
                usize::try_from(size).map_err(|_| "Invalid literal width.")?,
                value,
            )
        } else {
            self.unsized_literals += 1;
            (context.unwrap_or(1), size)
        };
        if width < 64 && value >= 1 << width {
            return Err(format!("Constant {value} exceeds its {width}-bit width."));
        }
        Ok((0..width)
            .rev()
            .map(|bit| value & (1 << bit) != 0)
            .collect())
    }

    fn logical(&mut self, bits: Vec<usize>) -> usize {
        if bits.len() == 1 {
            bits[0]
        } else {
            self.gate(Logic::Or, bits)
        }
    }

    fn operand(&mut self, depth: usize, context: Option<usize>) -> Result<Vec<usize>, String> {
        if depth >= 64 {
            return Err("Verilog expression nesting exceeds 64 levels.".into());
        }
        self.capacity(128)?;
        if self.take("~") {
            let bits = self.operand(depth + 1, None)?;
            return Ok(bits
                .into_iter()
                .map(|n| self.gate(Logic::Not, vec![n]))
                .collect());
        }
        if self.take("!") {
            let bits = self.operand(depth + 1, None)?;
            let net = self.logical(bits);
            return Ok(vec![self.gate(Logic::Not, vec![net])]);
        }
        if self.take("(") {
            let bits = self.expression(1, depth + 1, context)?;
            self.require(")")?;
            return Ok(bits);
        }
        if self.take("{") {
            let mut bits = Vec::new();
            loop {
                if self.peek().starts_with(|c: char| c.is_ascii_digit())
                    && self.words.get(1) != Some(&"'")
                {
                    return Err("Use sized literals in a Verilog concatenation.".into());
                }
                bits.extend(self.expression(1, depth + 1, None)?);
                if bits.len() > 64 {
                    return Err("Verilog concatenation exceeds 64 bits.".into());
                }
                if !self.take(",") {
                    break;
                }
            }
            self.require("}")?;
            return Ok(bits);
        }
        if self.peek() == "'" || self.peek().starts_with(|c: char| c.is_ascii_digit()) {
            let values = self.literal(context)?;
            let mut bits = Vec::with_capacity(values.len());
            for value in values {
                let net = self.design.nets;
                self.design.nets += 1;
                self.design.constants.push((net, value));
                bits.push(net);
            }
            return Ok(bits);
        }
        self.signal()
    }

    // Bits are stored most significant first, even for an ascending range.
    // Add/subtract from the right and discard carry out at the declared width.
    fn arithmetic(&mut self, depth: usize, context: Option<usize>) -> Result<Vec<usize>, String> {
        // A bare decimal normally widens arithmetic to at least 32 bits.
        // Check both operands, including literals nested in parentheses.
        let unsized_before = self.unsized_literals;
        let mut left = self.operand(depth, context)?;
        while matches!(self.peek(), "+" | "-") {
            let subtract = self.peek() == "-";
            self.words = &self.words[1..];
            let right = self.operand(depth, None)?;
            if self.unsized_literals != unsized_before || left.len() != right.len() {
                return Err(
                    "Arithmetic operands require equal widths. Use a sized unsigned literal."
                        .into(),
                );
            }
            self.capacity(6 * left.len() + 2)?;
            // Arithmetic on a word containing X or Z returns an entirely
            // unknown word. XORing each operand bit with itself produces
            // zero for known inputs and X otherwise, even above a carry cut.
            let mask = self.gate(
                Logic::Xor,
                left.iter().chain(&right).flat_map(|&n| [n, n]).collect(),
            );
            let mut carry = self.design.nets;
            self.design.nets += 1;
            self.design.constants.push((carry, subtract));
            for (i, (bit, b)) in left.iter_mut().zip(right).enumerate().rev() {
                let a = *bit;
                let b = if subtract {
                    self.gate(Logic::Not, vec![b])
                } else {
                    b
                };
                let parity = self.gate(Logic::Xor, vec![a, b]);
                *bit = self.gate(Logic::Xor, vec![parity, carry, mask]);
                if i != 0 {
                    let generate = self.gate(Logic::And, vec![a, b]);
                    let propagate = self.gate(Logic::And, vec![parity, carry]);
                    carry = self.gate(Logic::Or, vec![generate, propagate]);
                }
            }
        }
        Ok(left)
    }

    fn expression(
        &mut self,
        min: u8,
        depth: usize,
        context: Option<usize>,
    ) -> Result<Vec<usize>, String> {
        let start = self.words;
        let mut left = self.arithmetic(depth, context)?;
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
            let right = self.expression(rank + 1, depth + 1, None)?;
            self.capacity(128)?;
            if rank <= 2 {
                let inputs = vec![self.logical(left), self.logical(right)];
                left = vec![self.gate(logic, inputs)];
            } else {
                if left.len() != right.len() {
                    return Err("Bitwise Verilog operands require matching widths.".into());
                }
                for (a, b) in left.iter_mut().zip(right) {
                    *a = self.gate(logic, vec![*a, b]);
                    if invert {
                        *a = self.gate(Logic::Not, vec![*a]);
                    }
                }
            }
        }
        if depth == 0 {
            check_width(&start[..start.len() - self.words.len()])?;
        }
        Ok(left)
    }

    pub(super) fn rhs(&mut self, width: usize) -> Result<Vec<usize>, String> {
        let bits = self.expression(1, 0, Some(width))?;
        if bits.len() != width {
            return Err(format!(
                "Verilog assignment width mismatch: expected {width} bits, found {}.",
                bits.len()
            ));
        }
        Ok(bits)
    }

    pub(super) fn assign(
        &mut self,
        outputs: &[usize],
        delay_ps: u64,
        start: Position,
    ) -> Result<(), String> {
        let before = self.design.nets;
        let values = self.rhs(outputs.len())?;
        for (&output, value) in outputs.iter().zip(values) {
            // Preserve the single output gate and delay of scalar expressions.
            if outputs.len() == 1
                && value >= before
                && value + 1 == self.design.nets
                && let Some(last) = self.design.gates.last_mut().filter(|g| g.output == value)
            {
                last.output = output;
                last.delay_ps = delay_ps;
                self.design.nets -= 1;
            } else {
                self.design.gates.push(Gate {
                    output,
                    delay_ps,
                    logic: Logic::Buffer,
                    inputs: vec![value],
                });
            }
            self.design.statements.push(start.statement(output));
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
            let output = scalar(&self.target(Drive::Continuous)?)?;
            self.require(",")?;
            let mut inputs = vec![scalar(&self.expression(1, 0, None)?)?];
            while self.take(",") {
                inputs.push(scalar(&self.expression(1, 0, None)?)?);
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
        && words.iter().enumerate().any(|(index, &word)| {
            matches!(word, "0" | "1")
                && words.get(index + 1) != Some(&"'")
                && !matches!(words[..index].last(), Some(&("[" | ":" | "'")))
        })
    {
        return Err("Use 1'b0 or 1'b1 instead of unsized integers when mixing complement and logical operators.".into());
    }
    Ok(())
}
