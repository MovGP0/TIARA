use super::Rows;

pub(super) fn evaluate(variables: u8, expression: &str) -> Result<Rows, String> {
    if expression.len() > 8192 {
        return Err("The logic expression exceeds 8192 bytes.".into());
    }
    let mut parser = Parser {
        length: expression.len(),
        rest: expression.trim_start(),
        inputs: (0..variables)
            .rev()
            .map(|bit| Rows::matching(|row| row & (1 << bit) != 0))
            .collect(),
    };
    let result = parser.sum(0)?;
    if let Some(ch) = parser.peek() {
        return Err(format!(
            "Unexpected '{ch}' at position {}.",
            parser.position()
        ));
    }
    Ok(result)
}

struct Parser<'a> {
    length: usize,
    rest: &'a str,
    inputs: Vec<Rows>,
}

impl Parser<'_> {
    const fn position(&self) -> usize {
        self.length - self.rest.len() + 1
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next().map(|ch| ch.to_ascii_uppercase())
    }

    fn take(&mut self, ch: char) -> bool {
        if let Some(rest) = self.rest.strip_prefix(ch) {
            self.rest = rest.trim_start();
            return true;
        }
        false
    }

    fn sum(&mut self, depth: u8) -> Result<Rows, String> {
        let mut value = self.xor(depth)?;
        while self.take('+') {
            value = value.combine(self.xor(depth)?, |a, b| a | b);
        }
        Ok(value)
    }

    fn xor(&mut self, depth: u8) -> Result<Rows, String> {
        let mut value = self.product(depth)?;
        while self.take('^') {
            value = value.combine(self.product(depth)?, |a, b| a ^ b);
        }
        Ok(value)
    }

    fn product(&mut self, depth: u8) -> Result<Rows, String> {
        let mut value = self.factor(depth)?;
        while self.take('*') || matches!(self.peek(), Some('A'..='Z' | '0' | '1' | '(' | '/')) {
            value = value.combine(self.factor(depth)?, |a, b| a & b);
        }
        Ok(value)
    }

    fn factor(&mut self, depth: u8) -> Result<Rows, String> {
        let mut negate = false;
        while self.take('/') {
            negate = !negate;
        }
        let position = self.position();
        let value = if self.take('(') {
            if depth >= 32 {
                return Err("Logic expressions support up to 32 nested parentheses.".into());
            }
            let inner = self.sum(depth + 1)?;
            if !self.take(')') {
                return Err(format!("Missing ')' for '(' at position {position}."));
            }
            inner
        } else if self.take('0') {
            Rows::default()
        } else if self.take('1') {
            Rows([u64::MAX; 4])
        } else if let Some(ch @ 'A'..='Z') = self.peek() {
            let input = self
                .inputs
                .get(usize::from(ch as u8 - b'A'))
                .ok_or_else(|| {
                    format!(
                        "Variable {ch} at position {position} is outside the {} selected inputs.",
                        self.inputs.len()
                    )
                })?;
            self.rest = self.rest[1..].trim_start();
            *input
        } else {
            return Err(format!(
                "Expected an input, constant or '(' at position {position}."
            ));
        };
        while self.take('\'') || self.take('"') {
            negate = !negate;
        }
        Ok(if negate {
            Rows(value.0.map(|word| !word))
        } else {
            value
        })
    }
}
