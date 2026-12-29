use super::{Binary, Expr, Node, Unary, Value, check_width};
use tiara_hdl_syntax::{Language, identifier};

impl Expr {
    pub(in super::super) fn parse(words: &mut &[&str]) -> Result<Self, String> {
        let mut parser = Parser {
            words,
            nodes: vec![],
        };
        parser.expression(0, 0)?;
        *words = parser.words;
        Ok(Self(parser.nodes))
    }
}

struct Parser<'a, 's> {
    words: &'a [&'s str],
    nodes: Vec<Node>,
}

// The lexer returns single punctuation tokens borrowed from the source.
// An intervening space or comment must not turn two operators into one.
fn adjacent(a: &str, b: &str) -> bool {
    a.as_bytes().as_ptr_range().end == b.as_ptr()
}

fn binary(words: &[&str]) -> Option<(Binary, u8, usize)> {
    use Binary as B;
    let (&first, rest) = words.split_first()?;
    let second = rest
        .first()
        .copied()
        .filter(|s| adjacent(first, s))
        .unwrap_or("");
    let third = rest
        .get(1)
        .copied()
        .filter(|s| adjacent(second, s))
        .unwrap_or("");
    Some(match (first, second, third) {
        ("|", "|", _) => (B::LogicalOr, 2, 2),
        ("&", "&", _) => (B::LogicalAnd, 3, 2),
        ("|", _, _) => (B::Or, 4, 1),
        ("^", "~", _) | ("~", "^", _) => (B::Xnor, 5, 2),
        ("^", _, _) => (B::Xor, 5, 1),
        ("&", _, _) => (B::And, 6, 1),
        ("=", "=", "=") => (B::CaseEq, 7, 3),
        ("!", "=", "=") => (B::CaseNe, 7, 3),
        ("=", "=", _) => (B::Eq, 7, 2),
        ("!", "=", _) => (B::Ne, 7, 2),
        ("<", "=", _) => (B::LessEq, 8, 2),
        (">", "=", _) => (B::GreaterEq, 8, 2),
        ("<", "<", "<") => (B::ShiftLeft, 9, 3),
        (">", ">", ">") => (B::ShiftRight, 9, 3),
        ("<", "<", _) => (B::ShiftLeft, 9, 2),
        (">", ">", _) => (B::ShiftRight, 9, 2),
        ("<", _, _) => (B::Less, 8, 1),
        (">", _, _) => (B::Greater, 8, 1),
        ("+", _, _) => (B::Add, 10, 1),
        ("-", _, _) => (B::Subtract, 10, 1),
        ("*", _, _) => (B::Multiply, 11, 1),
        ("/", _, _) => (B::Divide, 11, 1),
        ("%", _, _) => (B::Modulo, 11, 1),
        _ => return None,
    })
}

fn unary(first: &str, second: &str) -> Option<(Unary, usize)> {
    use Unary as U;
    let next = if adjacent(first, second) { second } else { "" };
    Some(match (first, next) {
        ("~", "&") => (U::Nand, 2),
        ("~", "|") => (U::Nor, 2),
        ("~", "^") | ("^", "~") => (U::Xnor, 2),
        ("~", _) => (U::Invert, 1),
        ("!", _) => (U::Not, 1),
        ("+", _) => (U::Plus, 1),
        ("-", _) => (U::Minus, 1),
        ("&", _) => (U::And, 1),
        ("|", _) => (U::Or, 1),
        ("^", _) => (U::Xor, 1),
        _ => return None,
    })
}

fn decimal(word: &str) -> Result<u64, String> {
    if !word.starts_with(|c: char| c.is_ascii_digit()) {
        return Err("Expected an unsigned decimal constant".into());
    }
    word.replace('_', "")
        .parse()
        .map_err(|_| "Invalid decimal constant or overflow beyond 64 bits".into())
}

fn decimal_value(digits: &str, width: Option<usize>) -> Result<Value, String> {
    let n = decimal(digits)?;
    let natural = (64 - n.leading_zeros() as usize).max(32);
    Ok(Value::new(n, 0, width.unwrap_or(natural)))
}

fn based(base: char, digits: &str, width: Option<usize>) -> Result<Value, String> {
    if digits.is_empty() || digits.starts_with('_') {
        return Err("Missing digits in SystemVerilog literal".into());
    }
    let digits = digits.replace('_', "");
    let first = digits
        .chars()
        .next()
        .ok_or("Missing digits")?
        .to_ascii_lowercase();
    let size = match base {
        'b' => 1,
        'o' => 3,
        'h' => 4,
        'd' if digits.len() == 1 && matches!(first, 'x' | 'z') => {
            return Ok(Value::fill(width.unwrap_or(32), first));
        }
        'd' => return decimal_value(&digits, width),
        's' => return Err("Signed SystemVerilog literals are unsupported".into()),
        _ => return Err(format!("Unsupported SystemVerilog literal base '{base}")),
    };
    let width = check_width(width.unwrap_or_else(|| digits.len().saturating_mul(size).max(32)))?;
    // Pad the supplied digits with the leading X/Z, otherwise zero. Shifting
    // through both planes also gives the specified truncation for sized literals.
    let mut data = if first == 'z' { u64::MAX } else { 0 };
    let mut xz = if matches!(first, 'x' | 'z') {
        u64::MAX
    } else {
        0
    };
    let group = (1 << size) - 1;
    for digit in digits.chars() {
        data <<= size;
        xz <<= size;
        match digit.to_ascii_lowercase() {
            'x' => xz |= group,
            'z' => {
                data |= group;
                xz |= group;
            }
            d => {
                data |= u64::from(
                    d.to_digit(1 << size)
                        .ok_or("Invalid digit in SystemVerilog literal")?,
                );
            }
        }
    }
    Ok(Value::new(data, xz, width))
}

impl<'s> Parser<'_, 's> {
    fn take(&mut self) -> Result<&'s str, String> {
        let (&first, rest) = self
            .words
            .split_first()
            .ok_or("Incomplete SystemVerilog expression")?;
        self.words = rest;
        Ok(first)
    }

    fn eat(&mut self, word: &str) -> bool {
        if self.words.first() == Some(&word) {
            self.words = &self.words[1..];
            true
        } else {
            false
        }
    }

    fn require(&mut self, word: &str) -> Result<(), String> {
        if self.eat(word) {
            Ok(())
        } else {
            Err(format!("Expected '{word}' in SystemVerilog expression"))
        }
    }

    fn push(&mut self, node: Node) -> Result<usize, String> {
        let i = self.nodes.len();
        if i >= 1024 {
            return Err("SystemVerilog expression exceeds 1024 nodes".into());
        }
        self.nodes.push(node);
        Ok(i)
    }

    fn literal(&mut self, first: &str) -> Result<Node, String> {
        let width = if first == "'" {
            None
        } else if self.eat("'") {
            Some(check_width(
                usize::try_from(decimal(first)?).map_err(|_| "Invalid literal width")?,
            )?)
        } else {
            return Ok(Node::Constant(decimal_value(first, None)?));
        };
        let token = self.take()?;
        let mut chars = token.chars();
        let base = chars.next().ok_or("Missing base")?.to_ascii_lowercase();
        if width.is_none() && chars.as_str().is_empty() && matches!(base, '0' | '1' | 'x' | 'z') {
            return Ok(Node::Fill(base));
        }
        let digits = if chars.as_str().is_empty() {
            self.take()?
        } else {
            chars.as_str()
        };
        Ok(Node::Constant(based(base, digits, width)?))
    }

    fn reject_mutation(&self) -> Result<(), String> {
        if let [a, b, ..] = self.words
            && a == b
            && matches!(*a, "+" | "-" | "*")
            && adjacent(a, b)
        {
            return Err(format!("Unsupported SystemVerilog operator {a}{b}"));
        }
        Ok(())
    }

    fn primary(&mut self, depth: usize) -> Result<usize, String> {
        self.reject_mutation()?;
        let first = self.take()?;
        if let Some((op, count)) = unary(first, self.words.first().copied().unwrap_or("")) {
            self.words = &self.words[count - 1..];
            let operand = self.expression(12, depth)?;
            return self.push(Node::Unary(op, operand));
        }
        let node = match first {
            "(" => {
                let inner = self.expression(0, depth)?;
                self.require(")")?;
                return Ok(inner);
            }
            "{" => {
                let mut parts = vec![self.expression(0, depth)?];
                while self.eat(",") {
                    parts.push(self.expression(0, depth)?);
                }
                if self.words.first() == Some(&"{") {
                    return Err("SystemVerilog replication is unsupported".into());
                }
                self.require("}")?;
                Node::Concat(parts)
            }
            word if word == "'" || word.starts_with(|c: char| c.is_ascii_digit()) => {
                self.literal(word)?
            }
            word => {
                let name = identifier(Some(&word), Language::Verilog)
                    .map_err(|_| format!("Unsupported SystemVerilog expression token '{word}'"))?;
                if matches!(self.words.first(), Some(&"(" | &".")) {
                    return Err(format!(
                        "Unsupported SystemVerilog call or hierarchical reference '{name}'"
                    ));
                }
                Node::Name(name.into())
            }
        };
        self.push(node)
    }

    fn select(&mut self, base: usize, depth: usize) -> Result<usize, String> {
        let node = if self.words.get(1) == Some(&":") {
            let high =
                usize::try_from(decimal(self.take()?)?).map_err(|_| "Invalid slice index")?;
            self.require(":")?;
            let low = usize::try_from(decimal(self.take()?)?).map_err(|_| "Invalid slice index")?;
            if high >= 64 || low > high {
                return Err("Expected descending SystemVerilog slice [high:low] in 63..0".into());
            }
            Node::Slice(base, high, low)
        } else {
            let index = self.expression(0, depth)?;
            Node::Index(base, index)
        };
        self.require("]")?;
        self.push(node)
    }

    fn expression(&mut self, min: u8, depth: usize) -> Result<usize, String> {
        if depth >= 48 {
            return Err("SystemVerilog expression nesting exceeds 48".into());
        }
        let mut lhs = self.primary(depth + 1)?;
        while self.eat("[") {
            lhs = self.select(lhs, depth + 1)?;
        }
        loop {
            self.reject_mutation()?;
            if min <= 1 && self.eat("?") {
                let yes = self.expression(0, depth + 1)?;
                self.require(":")?;
                let no = self.expression(1, depth + 1)?;
                lhs = self.push(Node::Conditional(lhs, yes, no))?;
            } else if let Some((op, priority, count)) = binary(self.words)
                && priority >= min
            {
                self.words = &self.words[count..];
                let rhs = self.expression(priority + 1, depth + 1)?;
                lhs = self.push(Node::Binary(op, lhs, rhs))?;
            } else {
                return Ok(lhs);
            }
        }
    }
}
