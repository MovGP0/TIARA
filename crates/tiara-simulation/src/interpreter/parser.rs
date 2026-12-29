//! Source spans stay with the program so diagnostics also work inside calls.
use super::assessment::Request;
use super::calculus::Calculus;
use super::{
    Block, Expr, Function, Operation, Program, Result, Statement, StatementKind, Token, finite,
};
use std::collections::BTreeMap;

const MAX_NESTING: usize = 24;
const MAX_TOKENS: usize = 16_384;

fn tokens(source: &str) -> Result<Vec<Token<'_>>> {
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut column = 1;
    let mut comment = None;
    let mut iter = source.char_indices().peekable();
    while let Some((at, ch)) = iter.next() {
        let start = Token {
            text: &source[at..at + ch.len_utf8()],
            line,
            column,
        };
        column += 1;
        if ch == '\n' || ch == '\r' {
            if ch == '\r' {
                iter.next_if(|&(_, x)| x == '\n');
            }
            line += 1;
            column = 1;
            tokens.push(Token {
                text: "\n",
                ..start
            });
        } else if comment.is_some() {
            if ch == '}' {
                comment = None;
            }
        } else if ch == '{' {
            comment = Some(start);
        } else if !ch.is_whitespace() {
            let name = ch.is_ascii_alphabetic() || ch == '_';
            let number = ch.is_ascii_digit() || ch == '.';
            if name || number {
                while let Some(&(i, next)) = iter.peek() {
                    let exponent_sign =
                        number && matches!(next, '+' | '-') && source[..i].ends_with(['e', 'E']);
                    if !(next.is_ascii_alphanumeric()
                        || (name && next == '_')
                        || (number && next == '.')
                        || exponent_sign)
                    {
                        break;
                    }
                    column += 1;
                    iter.next();
                }
            } else if iter
                .next_if(|&(_, next)| matches!((ch, next), (':' | '<' | '>', '=') | ('<', '>')))
                .is_some()
            {
                column += 1;
            }
            let end = iter.peek().map_or(source.len(), |&(n, _)| n);
            if name && end - at > 128 {
                return Err(start.error("Identifier exceeds 128 characters."));
            }
            tokens.push(Token {
                text: &source[at..end],
                ..start
            });
        }
        if tokens.len() > MAX_TOKENS {
            return Err(start.error("Interpreter token limit exceeded."));
        }
    }
    if let Some(start) = comment {
        return Err(start.error("Unclosed comment."));
    }
    tokens.push(Token {
        text: "",
        line,
        column,
    });
    Ok(tokens)
}

struct Parser<'s> {
    tokens: Vec<Token<'s>>,
    at: usize,
    assessment: bool,
}

pub(super) fn identifier(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}

pub(super) fn compile(source: &str, evaluate: bool) -> Result<Program<'_>> {
    parse_source(source, evaluate, false)
}

pub(super) fn compile_assessment(source: &str) -> Result<Program<'_>> {
    parse_source(source, false, true)
}

fn parse_source(source: &str, evaluate: bool, assessment: bool) -> Result<Program<'_>> {
    if source.len() > super::MAX_SOURCE {
        return Err(super::START.error("Interpreter source exceeds 65,536 UTF-8 bytes."));
    }
    let mut parser = Parser {
        tokens: tokens(source)?,
        at: 0,
        assessment,
    };
    parser.separators();
    let mut functions = BTreeMap::new();
    let mut body = Vec::new();
    if evaluate {
        let start = parser.current();
        let expression = parser.expression(false)?;
        parser.result_marker()?;
        body.push(Statement {
            start,
            kind: StatementKind::Output(String::new(), expression),
        });
        parser.separators();
        if !parser.current().text.is_empty() {
            return Err(parser.current().error("Evaluate requires one expression."));
        }
    } else {
        while !parser.current().text.is_empty() {
            if parser.take("function") {
                let name = parser.current();
                let key = parser.name()?;
                let routine = parser.function()?;
                if routine.parameters.contains(&key) {
                    return Err(name.error("Function name cannot also be a parameter."));
                }
                if functions.insert(key, routine).is_some() {
                    return Err(name.error("Duplicate function."));
                }
            } else {
                body.push(parser.statement(0)?);
            }
            parser.finish()?;
        }
    }
    Ok(Program { functions, body })
}

impl<'s> Parser<'s> {
    fn current(&self) -> Token<'s> {
        self.tokens[self.at]
    }

    fn take(&mut self, word: &str) -> bool {
        let matches = self.current().is(word);
        self.at += usize::from(matches);
        matches
    }

    fn require(&mut self, word: &str) -> Result<()> {
        if self.take(word) {
            Ok(())
        } else {
            Err(self.current().error(format!("Expected '{word}'.")))
        }
    }

    fn separators(&mut self) {
        while self.take(";") || self.take("\n") {}
    }

    fn finish(&mut self) -> Result<()> {
        if !matches!(self.current().text, "" | ";" | "\n") && !self.current().is("end") {
            return Err(self.current().error(format!(
                "Unexpected '{}'. Expected a line break or ';'.",
                self.current().text
            )));
        }
        self.separators();
        Ok(())
    }

    fn name(&mut self) -> Result<String> {
        let token = self.current();
        if !identifier(token.text) {
            return Err(token.error("Expected an identifier."));
        }
        self.at += 1;
        Ok(token.text.to_ascii_lowercase())
    }

    fn function(&mut self) -> Result<Function<'s>> {
        self.require("(")?;
        let mut parameters = Vec::new();
        if !self.take(")") {
            loop {
                let at = self.current();
                let parameter = self.name()?;
                if parameters.contains(&parameter) {
                    return Err(at.error("Duplicate function parameter."));
                }
                if parameters.len() >= 32 {
                    return Err(at.error("Function parameter limit exceeded."));
                }
                parameters.push(parameter);
                if !self.take(",") {
                    break;
                }
            }
            self.require(")")?;
        }
        self.separators();
        self.require("begin")?;
        Ok(Function {
            parameters,
            body: self.group(1)?,
        })
    }

    fn group(&mut self, depth: usize) -> Result<Block<'s>> {
        let mut body = Vec::new();
        self.separators();
        while !self.take("end") {
            if self.current().text.is_empty() {
                return Err(self.current().error("Expected 'End' to close the block."));
            }
            body.push(self.statement(depth)?);
            self.finish()?;
        }
        Ok(body)
    }

    fn branch(&mut self, depth: usize) -> Result<Block<'s>> {
        while self.take("\n") {}
        Ok(vec![self.statement(depth)?])
    }

    fn system(&mut self) -> Result<StatementKind<'s>> {
        let mut names = Vec::new();
        loop {
            let at = self.current();
            let name = self.name()?;
            if names.contains(&name) {
                return Err(at.error("Duplicate Sys unknown."));
            }
            if names.len() >= 64 {
                return Err(at.error("Sys supports at most 64 unknowns."));
            }
            names.push(name);
            if !self.take(",") {
                break;
            }
        }
        self.finish()?;
        let mut equations = Vec::new();
        while !self.take("end") {
            if self.current().text.is_empty() {
                return Err(self.current().error("Expected 'End' to close Sys."));
            }
            if equations.len() >= names.len() {
                return Err(self
                    .current()
                    .error("Sys has more equations than unknowns."));
            }
            let left = self.expression(false)?;
            self.require("=")?;
            equations.push((left, self.expression(false)?));
            self.finish()?;
        }
        if equations.len() != names.len() {
            return Err(self
                .current()
                .error("Sys requires one equation per unknown."));
        }
        Ok(StatementKind::System(names, equations))
    }

    fn draw(&mut self) -> Result<StatementKind<'s>> {
        self.require("(")?;
        let expr = self.expression(false)?;
        self.require(",")?;
        let label = self.current();
        self.name()?;
        self.require(")")?;
        Ok(StatementKind::Draw(expr, label.text.to_owned()))
    }

    // Keep unit spelling and case. A Unicode prefix or ohm sign may be
    // tokenized separately, but a comment or space cannot join two units.
    fn quantity(&mut self) -> Result<(Expr<'s>, String)> {
        let value = self.expression(false)?;
        self.require("[")?;
        let first = self.current();
        let mut unit = String::new();
        let mut column = first.column;
        while !self.take("]") {
            let token = self.current();
            if matches!(token.text, "" | "\n")
                || token.column != column
                || !token.text.chars().all(|c| c.is_alphabetic() || c == '°')
            {
                return Err(token.error("Expected a single unit followed by ']'."));
            }
            unit.push_str(token.text);
            column += token.text.chars().count();
            self.at += 1;
        }
        if unit.is_empty() {
            return Err(first.error("Enter a unit between '[' and ']'."));
        }
        Ok((value, unit))
    }

    fn assessment_request(&mut self) -> Result<StatementKind<'s>> {
        let name = self.current();
        self.at += 1;
        self.require("(")?;
        let value = self.quantity()?;
        let phase = if name.is("result2") || name.is("submit2") {
            self.require(",")?;
            Some(self.quantity()?)
        } else {
            None
        };
        self.require(")")?;
        Ok(StatementKind::Assessment(Request {
            value,
            phase,
            submit: name.is("submit") || name.is("submit2"),
        }))
    }

    fn statement(&mut self, depth: usize) -> Result<Statement<'s>> {
        let start = self.current();
        if depth >= MAX_NESTING {
            return Err(start.error("Statement nesting limit exceeded."));
        }
        let kind = if self.take("begin") {
            StatementKind::Group(self.group(depth + 1)?)
        } else if self.take("sys") {
            self.system()?
        } else if self.assessment
            && (start.is("result")
                || start.is("result2")
                || start.is("submit")
                || start.is("submit2"))
            && self.tokens[self.at + 1].text == "("
        {
            self.assessment_request()?
        } else if start.is("draw") && self.tokens[self.at + 1].text == "(" {
            self.at += 1;
            self.draw()?
        } else if self.take("while") {
            let condition = self.expression(true)?;
            self.require("do")?;
            StatementKind::While(condition, self.branch(depth + 1)?)
        } else if self.take("if") {
            let condition = self.expression(true)?;
            self.require("then")?;
            let yes = self.branch(depth + 1)?;
            let restore = self.at;
            self.separators();
            let no = if self.take("else") {
                self.branch(depth + 1)?
            } else {
                self.at = restore;
                Vec::new()
            };
            StatementKind::If(condition, yes, no)
        } else if self.take("for") {
            let variable = self.name()?;
            self.require(":=")?;
            let first = self.expression(false)?;
            self.require("to")?;
            let last = self.expression(false)?;
            self.require("do")?;
            StatementKind::For(variable, first, last, self.branch(depth + 1)?)
        } else if identifier(start.text) && self.tokens[self.at + 1].text == ":=" {
            let name = self.name()?;
            self.require(":=")?;
            StatementKind::Assign(name, self.expression(false)?)
        } else if self.take("print") || self.take("writeln") {
            StatementKind::Output(String::new(), self.expression(false)?)
        } else {
            let begin = self.at;
            let value = self.expression(false)?;
            let end = self.at;
            let label = if self.result_marker()? {
                self.tokens[begin..end].iter().map(|t| t.text).collect()
            } else {
                String::new()
            };
            StatementKind::Output(label, value)
        };
        Ok(Statement { start, kind })
    }

    /// An existing `=[...]` result is display data and is never executed.
    fn result_marker(&mut self) -> Result<bool> {
        if !self.take("=") {
            return Ok(false);
        }
        if self.take("[") {
            while !self.take("]") {
                if matches!(self.current().text, "" | "\n") {
                    return Err(self.current().error("Missing ']' after the saved result."));
                }
                self.at += 1;
            }
        }
        Ok(true)
    }

    fn expression(&mut self, condition: bool) -> Result<Expr<'s>> {
        let mut ops = Vec::new();
        self.parse(&mut ops, 0, 0, condition)?;
        Ok(ops)
    }

    // The integrand is compiled but not evaluated until the integration
    // variable is bound. Carry depth through special forms, too.
    fn operand(&mut self, depth: usize) -> Result<Expr<'s>> {
        let mut expr = Vec::new();
        self.parse(&mut expr, depth + 1, 0, false)?;
        Ok(expr)
    }

    fn call(
        &mut self,
        ops: &mut Expr<'s>,
        token: Token<'s>,
        depth: usize,
        condition: bool,
    ) -> Result<()> {
        let request = if token.is("integ") {
            let body = self.operand(depth)?;
            self.require(",")?;
            let lo = self.operand(depth)?;
            self.require(",")?;
            let hi = self.operand(depth)?;
            self.require(",")?;
            Calculus::Integral(body, lo, hi, self.name()?)
        } else if token.is("d") || token.is("sum") {
            let function = self.current();
            self.name()?;
            self.require("(")?;
            let argument = self.operand(depth)?;
            self.require(")")?;
            if token.is("d") {
                Calculus::Derivative(function, argument)
            } else {
                Calculus::Sum(function, argument)
            }
        } else {
            let mut count = 0;
            if !self.take(")") {
                loop {
                    self.parse(ops, depth + 1, 0, condition)?;
                    count += 1;
                    if !self.take(",") {
                        break;
                    }
                }
                self.require(")")?;
            }
            ops.push(Operation::Call(token, count));
            return Ok(());
        };
        self.require(")")?;
        ops.push(Operation::Calculus(token, Box::new(request)));
        Ok(())
    }

    fn parse(
        &mut self,
        ops: &mut Expr<'s>,
        depth: usize,
        minimum: u8,
        condition: bool,
    ) -> Result<()> {
        let token = self.current();
        if depth >= MAX_NESTING {
            return Err(token.error("Expression nesting limit exceeded."));
        }
        if self.take("-") || self.take("+") {
            self.parse(ops, depth + 1, 6, condition)?;
            if token.text == "-" {
                ops.push(Operation::Negate(token));
            }
        } else if self.take("(") {
            self.parse(ops, depth + 1, 0, condition)?;
            self.require(")")?;
        } else if identifier(token.text) {
            self.at += 1;
            if self.take("(") {
                self.call(ops, token, depth, condition)?;
            } else {
                ops.push(Operation::Name(token));
            }
        } else if token
            .text
            .starts_with(|c: char| c.is_ascii_digit() || c == '.')
        {
            self.at += 1;
            ops.push(Operation::Number(number(token)?));
        } else {
            return Err(token.error("Expected a numeric expression."));
        }
        loop {
            let operator = self.current();
            let power = match operator.text {
                "=" if !condition => break,
                "=" | "<>" | "<" | ">" | "<=" | ">=" => 3,
                "+" | "-" => 4,
                "*" | "/" => 5,
                "^" => 7,
                _ if operator.is("and") => 2,
                _ if operator.is("or") => 1,
                _ => break,
            };
            if power < minimum {
                break;
            }
            self.at += 1;
            // Generated equation programs break long sums after an operator.
            while self.take("\n") {}
            self.parse(
                ops,
                depth + 1,
                power + u8::from(operator.text != "^"),
                condition,
            )?;
            ops.push(Operation::Binary(operator));
        }
        Ok(())
    }
}

fn number(token: Token<'_>) -> Result<f64> {
    let text = token.text;
    let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let suffix = &text[digits.len()..];
    let invalid = || token.error(format!("Invalid number or unsupported scale '{text}'."));
    let value = digits.parse::<f64>().map_err(|_| invalid())?;
    if suffix == "M" {
        return finite(token, value * 1e6);
    }
    if !matches!(
        suffix.to_ascii_lowercase().as_str(),
        "" | "meg" | "t" | "g" | "k" | "m" | "u" | "n" | "p" | "f"
    ) {
        return Err(invalid());
    }
    tiara_circuit::spice_commands::parse_number(text).map_err(|_| invalid())
}
