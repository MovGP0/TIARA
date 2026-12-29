//! Real-valued Post-processor line expressions on one captured sample grid.
//!
//! Compile signal references once. Never evaluate script source, interpolate
//! across grids, or substitute a value for an undefined operation.

use serde::Deserialize;

pub mod ac;
mod filter;

#[derive(Clone, Debug, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Definition {
    pub name: String,
    pub expression: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_expression: Option<String>,
}

enum Op {
    Number(f64),
    Read(usize),
    Unary(fn(f64) -> f64),
    Binary(fn(f64, f64) -> f64),
}

struct Parser<'a> {
    text: &'a str,
    columns: &'a [String],
    signals: Vec<(String, usize)>,
    code: Vec<Op>,
}

// Only infer a dimension where a source column states it. Custom labels
// and products may denote arbitrary quantities.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quantity {
    Volts,
    Amperes,
    Number,
    Unknown,
}

impl Quantity {
    fn column(label: &str) -> Self {
        if label.ends_with("[V]") || label.starts_with("V(") {
            Self::Volts
        } else if label.ends_with("[A]") || label.starts_with("I(") {
            Self::Amperes
        } else {
            Self::Unknown
        }
    }

    fn combine(self, operator: char, other: Self) -> Result<Self, String> {
        match (operator, self, other) {
            ('+' | '-', Self::Volts, Self::Amperes) | ('+' | '-', Self::Amperes, Self::Volts) => {
                Err("Cannot add or subtract voltage and current samples.".into())
            }
            ('+' | '-' | '*' | '/', unit, Self::Number) | ('+' | '-' | '*', Self::Number, unit) => {
                Ok(unit)
            }
            ('+' | '-', left, right) if left == right => Ok(left),
            _ => Ok(Self::Unknown),
        }
    }
}

impl Parser<'_> {
    fn take(&mut self, token: char) -> bool {
        self.text = self.text.trim_start();
        if let Some(tail) = self.text.strip_prefix(token) {
            self.text = tail.trim_start();
            true
        } else {
            false
        }
    }

    fn expression(&mut self, minimum: u8, depth: u8) -> Result<Quantity, String> {
        if depth > 48 {
            return Err("The curve expression is nested too deeply.".into());
        }
        let mut unit = if self.take('-') {
            let unit = self.expression(3, depth + 1)?;
            self.code.push(Op::Unary(|x| -x));
            unit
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
            let (priority, op) = match token {
                '+' => (1, Op::Binary(|x, y| x + y)),
                '-' => (1, Op::Binary(|x, y| x - y)),
                '*' => (2, Op::Binary(|x, y| x * y)),
                '/' => (2, Op::Binary(|x, y| x / y)),
                '^' => (4, Op::Binary(f64::powf)),
                _ => break,
            };
            if priority < minimum {
                break;
            }
            self.text = &self.text[1..];
            let right = self.expression(priority + u8::from(token != '^'), depth + 1)?;
            unit = unit.combine(token, right)?;
            self.code.push(op);
        }
        Ok(unit)
    }

    fn atom(&mut self, depth: u8) -> Result<Quantity, String> {
        if self.take('(') {
            let unit = self.expression(1, depth + 1)?;
            self.close()?;
            return Ok(unit);
        }
        if let Some((token, column)) = self.signals.iter().find(|(token, _)| {
            self.text.strip_prefix(token).is_some_and(|tail| {
                tail.chars()
                    .next()
                    .is_none_or(|c| c.is_whitespace() || "+-*/^)".contains(c))
            })
        }) {
            self.text = &self.text[token.len()..];
            self.code.push(Op::Read(*column));
            return Ok(Quantity::column(&self.columns[*column]));
        }
        if self
            .text
            .starts_with(|c: char| c.is_ascii_digit() || c == '.')
        {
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
            let value = self.text[..end]
                .parse::<f64>()
                .map_err(|why| why.to_string())?;
            self.code.push(Op::Number(value));
            self.text = &self.text[end..];
            return Ok(Quantity::Number);
        }
        let length = self
            .text
            .bytes()
            .take_while(u8::is_ascii_alphanumeric)
            .count();
        let (name, tail) = self.text.split_at(length);
        let function = match name {
            "sin" => f64::sin,
            "cos" => f64::cos,
            "tan" => f64::tan,
            "log10" => f64::log10,
            "atan" => f64::atan,
            "radtodeg" => f64::to_degrees,
            "degtorad" => f64::to_radians,
            "ln" => f64::ln,
            "exp" => f64::exp,
            "abs" => f64::abs,
            "arc" => {
                return Err(
                    "arc requires a complex response. Only real samples are supported.".into(),
                );
            }
            _ => {
                return Err(format!(
                    "Unknown signal or unsupported expression near '{}'.",
                    self.text
                ));
            }
        };
        self.text = tail;
        if !self.take('(') {
            return Err(format!("Expected '(' after {name}."));
        }
        let unit = self.expression(1, depth + 1)?;
        self.close()?;
        self.code.push(Op::Unary(function));
        Ok(if name == "abs" {
            unit
        } else {
            Quantity::Unknown
        })
    }

    fn close(&mut self) -> Result<(), String> {
        if self.take(')') {
            Ok(())
        } else {
            Err("Missing ')' in curve expression.".into())
        }
    }
}

struct Formula(Vec<Op>);

impl Formula {
    fn compile(text: &str, columns: &[String], time: bool) -> Result<Self, String> {
        if text.trim().is_empty() || text.len() > 4096 {
            return Err("Enter a line expression of up to 4096 bytes.".into());
        }
        let mut signals = Vec::new();
        for (index, column) in columns.iter().enumerate() {
            if column.trim().is_empty() {
                return Err("An input curve has no name.".into());
            }
            let name = match (time, index) {
                (true, 0) => "t".into(),
                (true, _) => format!("{}(t)", column.to_ascii_lowercase()),
                _ => column.to_ascii_lowercase(),
            };
            if !time && index > 0 {
                signals.push((format!("{name}(x)"), index));
            }
            signals.push((name, index));
        }
        if !time && !signals.iter().any(|(name, _)| name == "x") {
            signals.push(("x".to_owned(), 0));
        }
        // A label can contain parentheses, spaces or an indexed pin pair.
        // Match the complete source token before trying arithmetic or functions.
        signals.sort_unstable_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        if signals.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Err("Ambiguous input curve names.".into());
        }
        let source = text.trim().to_ascii_lowercase();
        let mut parser = Parser {
            text: &source,
            columns,
            signals,
            code: Vec::new(),
        };
        parser.expression(1, 0)?;
        if !parser.text.is_empty() {
            return Err(format!(
                "Unexpected text in curve expression: '{}'.",
                parser.text
            ));
        }
        Ok(Self(parser.code))
    }

    fn sample(&self, row: &[f64], stack: &mut Vec<f64>) -> Option<f64> {
        stack.clear();
        for op in &self.0 {
            let value = match *op {
                Op::Number(value) => value,
                Op::Read(index) => *row.get(index)?,
                Op::Unary(function) => function(stack.pop()?),
                Op::Binary(function) => {
                    let right = stack.pop()?;
                    function(stack.pop()?, right)
                }
            };
            if !value.is_finite() {
                return None;
            }
            stack.push(value);
        }
        stack.pop()
    }
}

/// Samples and the exact signal bindings used to produce them.
pub struct Evaluation {
    pub points: Vec<[f64; 2]>,
    /// Column indices in expression order, including repeated reads.
    pub inputs: Vec<usize>,
}

impl Definition {
    /// Evaluate each original sample in order, preserving repeated coordinates.
    ///
    /// The first column holds the independent variable. Transient signals use
    /// the documented `name(t)` syntax. Sweep signals use the column labels
    /// or the native `name(x)` syntax.
    ///
    /// # Errors
    /// Rejects ambiguous names, invalid expressions, malformed rows and
    /// non-finite intermediate or final samples. Never publishes a partial curve.
    pub fn evaluate(
        &self,
        columns: &[String],
        rows: &[Vec<f64>],
        time: bool,
    ) -> Result<Vec<[f64; 2]>, String> {
        self.evaluate_with_inputs(columns, rows, time)
            .map(|result| result.points)
    }

    /// Like [`Self::evaluate`], also returning the matched signal indices.
    /// The caller can record the corresponding labels and reject a different
    /// interpretation of the same expression after a solver configuration change.
    ///
    /// # Errors
    /// Reports the same invalid expressions, names and samples as [`Self::evaluate`].
    pub fn evaluate_with_inputs(
        &self,
        columns: &[String],
        rows: &[Vec<f64>],
        time: bool,
    ) -> Result<Evaluation, String> {
        let mut chars = self.name.chars();
        if !chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
            || !chars.all(|c| c.is_alphanumeric() || c == '_')
        {
            return Err("Wrong function name!".into());
        }
        if columns
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&self.name))
        {
            return Err("A curve with that name already exists.".into());
        }
        if columns.len() < 2 || rows.is_empty() {
            return Err("No recorded curve samples.".into());
        }
        let x = self
            .x_expression
            .as_deref()
            .map(|text| Formula::compile(text, columns, time))
            .transpose()?;
        let (expression, filter) = filter::parse(&self.expression, time)?;
        if x.is_some() && filter.is_some() {
            return Err("Filter a trace first, then use its name in an XY plot.".into());
        }
        let y = Formula::compile(expression, columns, time)?;
        let mut stack = Vec::new();
        let mut result = Vec::with_capacity(rows.len());
        for (i, row) in rows.iter().enumerate() {
            if row.len() != columns.len() || !row[0].is_finite() {
                return Err(format!("Invalid result row {}.", i + 1));
            }
            let invalid = || {
                format!(
                    "{} is undefined at sample {} ({} = {}).",
                    self.name,
                    i + 1,
                    columns[0],
                    row[0]
                )
            };
            let horizontal = if let Some(formula) = &x {
                formula.sample(row, &mut stack).ok_or_else(invalid)?
            } else {
                row[0]
            };
            let vertical = y.sample(row, &mut stack).ok_or_else(invalid)?;
            result.push([horizontal, vertical]);
        }
        if let Some(filter) = filter {
            filter.apply(&mut result)?;
        }
        let inputs = x
            .iter()
            .chain([&y])
            .flat_map(|formula| &formula.0)
            .filter_map(|op| match op {
                Op::Read(index) => Some(*index),
                _ => None,
            })
            .collect();
        Ok(Evaluation {
            points: result,
            inputs,
        })
    }
}

#[cfg(test)]
mod tests;
