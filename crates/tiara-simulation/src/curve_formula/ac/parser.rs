//! Compile once to a small reverse Polish program. Only the provided
//! labels, the frequency axis and the named AC functions are addressable.

use super::{
    Complex64, Op, Signal,
    operations::{self, Kind},
};
use std::collections::BTreeMap;

struct Parser<'a> {
    text: &'a str,
    signals: BTreeMap<String, Option<(usize, Kind)>>,
    longest: usize,
    code: Vec<Op>,
}

pub(super) fn compile(text: &str, signals: &[Signal]) -> Result<(Vec<Op>, Kind), String> {
    if text.trim().is_empty() || text.len() > 4096 {
        return Err("Enter an AC expression of up to 4096 bytes.".into());
    }
    let source = text.trim().to_ascii_lowercase();
    let mut names = BTreeMap::new();
    let mut longest = 0;
    for (index, signal) in signals.iter().enumerate() {
        let name = signal.name.to_ascii_lowercase();
        let kind = Kind::signal(signal)?;
        let label = ["v(", "i(", "h("]
            .iter()
            .find_map(|prefix| name.strip_prefix(prefix)?.strip_suffix(')'))
            .unwrap_or(&name);
        for token in [format!("{label}(s)"), name] {
            longest = longest.max(token.len());
            names
                .entry(token)
                .and_modify(|entry| *entry = None)
                .or_insert(Some((index, kind)));
        }
    }
    let mut parser = Parser {
        text: &source,
        signals: names,
        longest,
        code: Vec::new(),
    };
    let kind = parser.expression(1, 0)?;
    if !parser.text.is_empty() {
        return Err(format!("Unexpected AC expression text '{}'.", parser.text));
    }
    Ok((parser.code, kind))
}

impl Parser<'_> {
    fn take(&mut self, symbol: char) -> bool {
        self.text = self.text.trim_start();
        if let Some(tail) = self.text.strip_prefix(symbol) {
            self.text = tail.trim_start();
            true
        } else {
            false
        }
    }

    fn expression(&mut self, minimum: u8, depth: u8) -> Result<Kind, String> {
        if depth > 48 {
            return Err("The AC expression is nested too deeply.".into());
        }
        let mut left = if self.take('-') {
            let inner = self.expression(3, depth + 1)?;
            self.code.push(Op::Unary(|x| -x));
            inner
        } else if self.take('+') {
            self.expression(3, depth + 1)?
        } else {
            self.atom(depth)?
        };
        loop {
            self.text = self.text.trim_start();
            let Some(token) = self.text.chars().next() else {
                break;
            };
            let precedence = match token {
                '+' | '-' => 1,
                '*' | '/' => 2,
                '^' => 4,
                _ => break,
            };
            if precedence < minimum {
                break;
            }
            self.text = &self.text[1..];
            let right_start = self.code.len();
            let right = self.expression(precedence + u8::from(token != '^'), depth + 1)?;
            let (kind, op) = operations::binary(token, left, right, &self.code[right_start..])?;
            self.code.push(op);
            left = kind;
        }
        Ok(left)
    }

    fn atom(&mut self, depth: u8) -> Result<Kind, String> {
        if self.take('(') {
            return self.parenthesized(depth);
        }
        // A label can contain parentheses, spaces or arithmetic signs.
        // Find the longest complete token without scanning the whole sweep.
        let token = self
            .text
            .char_indices()
            .chain([(self.text.len(), ' ')])
            .take_while(|(end, _)| *end <= self.longest)
            .filter(|(_, c)| c.is_whitespace() || "+-*/^)".contains(*c))
            .filter_map(|(end, _)| self.signals.get_key_value(&self.text[..end]))
            .last();
        if let Some((name, binding)) = token {
            let (index, kind) = binding.as_ref().ok_or_else(|| {
                format!("Ambiguous AC signal '{name}'. Use an explicit column label.")
            })?;
            self.text = &self.text[name.len()..];
            self.code.push(Op::Read(*index));
            return Ok(*kind);
        }
        if self
            .text
            .starts_with(|c: char| c.is_ascii_digit() || c == '.')
        {
            return self.number();
        }
        let length = self
            .text
            .bytes()
            .take_while(u8::is_ascii_alphanumeric)
            .count();
        let (name, tail) = self.text.split_at(length);
        self.text = tail;
        let (kind, op) = match name {
            "frequency" | "f" => (Kind::real("Hz"), Op::Frequency),
            "pi" => (Kind::real(""), Op::Constant(std::f64::consts::PI.into())),
            "j" => (Kind::complex(""), Op::Constant(Complex64::i())),
            _ if !name.is_empty() && self.take('(') => {
                let input = self.parenthesized(depth)?;
                operations::unary(name, input)?
            }
            _ => {
                return Err(format!(
                    "Unknown signal or unsupported AC expression near '{name}{tail}'."
                ));
            }
        };
        self.code.push(op);
        Ok(kind)
    }

    fn parenthesized(&mut self, depth: u8) -> Result<Kind, String> {
        let kind = self.expression(1, depth + 1)?;
        if !self.take(')') {
            return Err("Missing ')' in AC expression.".into());
        }
        Ok(kind)
    }

    fn number(&mut self) -> Result<Kind, String> {
        let mut end = self
            .text
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(self.text.len());
        if self.text[end..].starts_with('e') {
            end += 1;
            if self.text[end..].starts_with(['+', '-']) {
                end += 1;
            }
            end += self.text[end..]
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count();
        }
        let n = self.text[..end]
            .parse::<f64>()
            .map_err(|why| why.to_string())?;
        if !n.is_finite() {
            return Err("The AC expression contains a non-finite number.".into());
        }
        self.code.push(Op::Constant(n.into()));
        self.text = &self.text[end..];
        Ok(Kind::real(""))
    }
}
