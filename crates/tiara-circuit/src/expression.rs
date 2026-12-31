//! Working out what an expression comes to.
//!
//! The global parameters are written as expressions - `2*Vcc`, `1k`,
//! `sqrt(2)*Vin/2` - and until now nothing in the port could work one out:
//! the trait was there and only the tests implemented it, by parsing a bare
//! number. This is the engine behind it.
//!
//! It is the port's own, not a recovery of the original's parser. What it
//! accepts is what an electronics program has to accept for the expressions
//! people actually write: the four operators and a power, brackets, a leading
//! minus, the usual functions, and numbers with the engineering suffixes -
//! `1k`, `4u7` is not accepted but `4.7u` is, `1meg` rather than `1M` for a
//! million, since `M` means a thousandth in SPICE and getting that wrong by a
//! factor of a billion is not a small mistake.
//!
//! Names are looked up case-insensitively, because the parameter editor
//! already refuses two parameters whose names differ only in case.

use std::collections::BTreeMap;

use crate::spice_commands::scaled_value;

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Something was expected and the expression ended instead.
    EndedTooSoon,
    /// A character that means nothing here.
    Unexpected(char),
    /// A number that could not be read.
    NotANumber(String),
    /// A name nothing in the context defines.
    Unknown(String),
    /// A function nothing defines, or one given the wrong number of
    /// arguments.
    NoSuchFunction(String),
    /// A bracket that was opened and not closed, or the other way round.
    Unbalanced,
    /// Something was left over after a complete expression.
    LeftOver(String),
    /// A name that is defined in terms of itself, however far round.
    Circular(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EndedTooSoon => write!(f, "the expression ends too soon"),
            Self::Unexpected(what) => write!(f, "'{what}' means nothing here"),
            Self::NotANumber(what) => write!(f, "'{what}' is not a number"),
            Self::Unknown(name) => write!(f, "nothing defines '{name}'"),
            Self::NoSuchFunction(name) => write!(f, "there is no function '{name}'"),
            Self::Unbalanced => write!(f, "the brackets do not match"),
            Self::LeftOver(what) => write!(f, "'{what}' is left over"),
            Self::Circular(name) => write!(f, "'{name}' is defined in terms of itself"),
        }
    }
}

impl std::error::Error for Error {}

type UnaryFunction = fn(f64) -> f64;
type BinaryFunction = fn(f64, f64) -> f64;

const UNARY_FUNCTIONS: [(&str, UnaryFunction); 19] = [
    ("sin", f64::sin),
    ("cos", f64::cos),
    ("tan", f64::tan),
    ("asin", f64::asin),
    ("acos", f64::acos),
    ("atan", f64::atan),
    ("sinh", f64::sinh),
    ("cosh", f64::cosh),
    ("tanh", f64::tanh),
    ("exp", f64::exp),
    ("ln", f64::ln),
    ("log", f64::log10),
    ("log10", f64::log10),
    ("sqrt", f64::sqrt),
    ("abs", f64::abs),
    ("floor", f64::floor),
    ("ceil", f64::ceil),
    ("round", f64::round),
    ("sgn", f64::signum),
];

const BINARY_FUNCTIONS: [(&str, BinaryFunction); 4] = [
    ("atan2", f64::atan2),
    ("pow", f64::powf),
    ("min", f64::min),
    ("max", f64::max),
];

/// What a name stands for while an expression is worked out.
pub type Names = BTreeMap<String, f64>;

/// Works out what an expression comes to, with nothing defined.
///
/// # Errors
///
/// Whatever [`Error`] says went wrong.
pub fn evaluate(expression: &str) -> Result<f64, Error> {
    evaluate_with(expression, &Names::new())
}

/// Evaluate an expression from a native schematic's analysis controls.
/// The prefix is attached to each literal, including inside functions.
/// SPICE commands and draft fields keep using [`evaluate`].
///
/// # Errors
/// Rejects invalid expressions, unknown names and excessive input.
pub fn evaluate_native(expression: &str) -> Result<f64, Error> {
    if expression.len() > 256 {
        return Err(Error::NotANumber("oversized analysis expression".into()));
    }
    evaluate_mode(expression, Mode::Analysis, &mut |_| Ok(None))
}

/// Works out what an expression comes to, with names to look up.
///
/// # Errors
///
/// Whatever [`Error`] says went wrong.
pub fn evaluate_with(expression: &str, names: &Names) -> Result<f64, Error> {
    let lowered: Names = names
        .iter()
        .map(|(name, value)| (name.to_lowercase(), *value))
        .collect();
    evaluate_resolving(expression, false, &mut |name| {
        Ok(lowered.get(name).copied())
    })
}

pub(crate) fn evaluate_resolving(
    expression: &str,
    tina_suffixes: bool,
    resolve: &mut dyn FnMut(&str) -> Result<Option<f64>, Error>,
) -> Result<f64, Error> {
    evaluate_mode(
        expression,
        if tina_suffixes {
            Mode::Tina
        } else {
            Mode::General
        },
        resolve,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Analysis,
    Design,
    Tina,
    General,
    Subcircuit,
}

/// Design procedures use strict SI values. Reject misspelled suffixes and
/// bound all recursive syntax, including right-associative powers.
pub(crate) fn design_value(
    expression: &str,
    resolve: &mut dyn FnMut(&str) -> Result<Option<f64>, Error>,
) -> Result<f64, Error> {
    if expression.len() > 1024
        || expression
            .bytes()
            .filter(|b| matches!(b, b'(' | b'+' | b'-' | b'^'))
            .count()
            > 48
    {
        return Err(Error::NotANumber("oversized design expression".into()));
    }
    evaluate_mode(expression, Mode::Design, resolve)
}

/// Only scalar arithmetic over the current instance's parameters is allowed
/// in a library. Bound the text and all recursive syntax before descending.
pub(crate) fn subcircuit_resolving(
    expression: &str,
    resolve: &mut dyn FnMut(&str) -> Result<Option<f64>, Error>,
) -> Result<f64, Error> {
    if expression.len() > 1024
        || !expression.is_ascii()
        || expression
            .bytes()
            .filter(|b| matches!(b, b'(' | b'+' | b'-'))
            .count()
            > 48
    {
        return Err(Error::NotANumber(
            "oversized or non-ASCII subcircuit expression".into(),
        ));
    }
    evaluate_mode(expression, Mode::Subcircuit, resolve)
}

fn evaluate_mode(
    expression: &str,
    mode: Mode,
    resolve: &mut dyn FnMut(&str) -> Result<Option<f64>, Error>,
) -> Result<f64, Error> {
    let mut reader = Reader {
        text: expression.chars().collect(),
        at: 0,
        mode,
        resolve,
    };
    reader.skip_space();
    let value = reader.sum()?;
    reader.skip_space();
    if reader.at < reader.text.len() {
        return Err(Error::LeftOver(reader.text[reader.at..].iter().collect()));
    }
    Ok(value)
}

/// Where in an expression the reading has got to.
struct Reader<'a> {
    text: Vec<char>,
    at: usize,
    mode: Mode,
    resolve: &'a mut dyn FnMut(&str) -> Result<Option<f64>, Error>,
}

impl Reader<'_> {
    fn check_intermediate(&self, value: f64) -> Result<(), Error> {
        if self.mode == Mode::Design && !value.is_finite() {
            return Err(Error::NotANumber("nonfinite design result".into()));
        }
        if self.mode == Mode::Subcircuit && !value.is_finite() {
            return Err(Error::NotANumber("nonfinite subcircuit result".into()));
        }
        Ok(())
    }

    /// What is at the reading position, if anything.
    fn peek(&self) -> Option<char> {
        self.text.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    /// Whether the next character is this one, and steps past it if so.
    fn takes(&mut self, wanted: char) -> bool {
        if self.peek() == Some(wanted) {
            self.at += 1;
            self.skip_space();
            return true;
        }
        false
    }

    /// Additions and subtractions, which bind least tightly.
    fn sum(&mut self) -> Result<f64, Error> {
        let mut value = self.product()?;
        loop {
            if self.takes('+') {
                value += self.product()?;
            } else if self.takes('-') {
                value -= self.product()?;
            } else {
                return Ok(value);
            }
            self.check_intermediate(value)?;
        }
    }

    /// Multiplications and divisions.
    fn product(&mut self) -> Result<f64, Error> {
        let mut value = self.sign()?;
        loop {
            if self.takes('*') {
                value *= self.sign()?;
            } else if self.takes('/') {
                value /= self.sign()?;
            } else {
                return Ok(value);
            }
            self.check_intermediate(value)?;
        }
    }

    /// A leading plus or minus.
    ///
    /// Looser than a power, so `-2^2` is minus four rather than four, which
    /// is what every calculator and every SPICE says it is.
    fn sign(&mut self) -> Result<f64, Error> {
        if self.takes('-') {
            return Ok(-self.sign()?);
        }
        if self.takes('+') {
            return self.sign();
        }
        self.power()
    }

    /// Powers, which group to the right: `2^3^2` is two to the ninth.
    ///
    /// The exponent is read as a signed thing, so `2^-3` is an eighth.
    fn power(&mut self) -> Result<f64, Error> {
        let base = self.term()?;
        if self.mode == Mode::Design {
            self.check_intermediate(base)?;
        }
        if self.mode != Mode::Subcircuit && self.takes('^') {
            let exponent = self.sign()?;
            let result = base.powf(exponent);
            self.check_intermediate(result)?;
            return Ok(result);
        }
        Ok(base)
    }

    /// A number, a name, a function call, or a bracketed expression.
    fn term(&mut self) -> Result<f64, Error> {
        self.skip_space();
        let Some(next) = self.peek() else {
            return Err(Error::EndedTooSoon);
        };

        if next == '(' {
            self.at += 1;
            self.skip_space();
            let value = self.sum()?;
            self.skip_space();
            if !self.takes(')') {
                return Err(Error::Unbalanced);
            }
            return Ok(value);
        }
        if next.is_ascii_digit() || next == '.' {
            return self.number();
        }
        if next.is_alphabetic() || next == '_' {
            return self.name_or_call();
        }
        Err(Error::Unexpected(next))
    }

    /// A number, with an engineering suffix where it has one.
    fn number(&mut self) -> Result<f64, Error> {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            self.at += 1;
        }
        // An exponent, which is part of the number and not a suffix.
        if matches!(self.peek(), Some('e' | 'E')) {
            let before = self.at;
            self.at += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.at += 1;
            }
            if self.peek().is_some_and(|c| c.is_ascii_digit()) {
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.at += 1;
                }
            } else {
                // Not an exponent after all - `2e` is two with no suffix that
                // means anything, and the letters are read as one below.
                self.at = before;
            }
        }
        let digits: String = self.text[from..self.at].iter().collect();

        // Letters straight after a number are its suffix. The rest of the
        // word is ignored, which is what lets `1kOhm` and `10uF` be read.
        let letters_from = self.at;
        while self.peek().is_some_and(char::is_alphanumeric) {
            self.at += 1;
        }
        let letters: String = self.text[letters_from..self.at].iter().collect();
        self.skip_space();

        if self.mode == Mode::Design {
            let raw = digits + &letters;
            return tiara_formats::numeric_format::parse_engineering_number(&raw)
                .map_err(|_| Error::NotANumber(raw));
        }
        if self.mode == Mode::Subcircuit {
            let raw = digits + &letters;
            return crate::spice_commands::library_number(&raw).map_err(|_| Error::NotANumber(raw));
        }
        let suffix = match self.mode {
            Mode::Analysis if letters.starts_with(['µ', 'μ']) => "u",
            // Optional unit text follows the prefix, e.g. MHz, mHz or MV.
            Mode::Analysis if letters.starts_with('M') => "meg",
            Mode::Tina if letters == "M" => "meg",
            _ => &letters,
        };
        scaled_value(&digits, suffix).ok_or(Error::NotANumber(digits))
    }

    /// A name, or a function applied to arguments.
    fn name_or_call(&mut self) -> Result<f64, Error> {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            self.at += 1;
        }
        let word: String = self.text[from..self.at].iter().collect();
        let lowered = word.to_lowercase();
        self.skip_space();

        if self.mode == Mode::Subcircuit {
            return (self.resolve)(&lowered)?.ok_or(Error::Unknown(word));
        }
        if self.peek() == Some('(') {
            self.at += 1;
            self.skip_space();
            let mut arguments = Vec::new();
            if self.peek() != Some(')') {
                loop {
                    arguments.push(self.sum()?);
                    self.skip_space();
                    if !self.takes(',') {
                        break;
                    }
                }
            }
            if !self.takes(')') {
                return Err(Error::Unbalanced);
            }
            return apply(&lowered, &arguments);
        }

        if let Some(value) = (self.resolve)(&lowered)? {
            return Ok(value);
        }
        if let Some(value) = constant(&lowered) {
            return Ok(value);
        }
        Err(Error::Unknown(word))
    }
}

/// The names that always stand for something.
fn constant(name: &str) -> Option<f64> {
    match name {
        "pi" => Some(std::f64::consts::PI),
        "e" => Some(std::f64::consts::E),
        _ => None,
    }
}

/// A function applied to its arguments.
fn apply(name: &str, arguments: &[f64]) -> Result<f64, Error> {
    if let Some((_, function)) = UNARY_FUNCTIONS
        .iter()
        .find(|(candidate, _)| *candidate == name)
    {
        return match arguments {
            [only] => Ok(function(*only)),
            _ => Err(Error::NoSuchFunction(name.to_owned())),
        };
    }
    if let Some((_, function)) = BINARY_FUNCTIONS
        .iter()
        .find(|(candidate, _)| *candidate == name)
    {
        return match arguments {
            [left, right] => Ok(function(*left, *right)),
            _ => Err(Error::NoSuchFunction(name.to_owned())),
        };
    }
    Err(Error::NoSuchFunction(name.to_owned()))
}

#[cfg(test)]
#[path = "expression_tests.rs"]
mod expression_tests;
