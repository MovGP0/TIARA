use super::{Argument, Edge, Expr, Kind, Message, Op, Parser, Process, Stmt, Task, Trigger};

impl Parser<'_, '_> {
    pub(super) fn process(&mut self) -> Result<Process, String> {
        let pos = self.pos();
        let kind = if self.take("initial") {
            Kind::Initial
        } else if self.take("always") {
            Kind::Always
        } else if self.take("always_comb") {
            Kind::Comb
        } else if self.take("always_ff") {
            Kind::FlipFlop(self.events()?)
        } else {
            self.require("assign")?;
            Kind::Continuous(if self.peek() == "#" {
                self.delay(true)?
            } else {
                0
            })
        };
        let body = if matches!(kind, Kind::Continuous(_)) {
            Stmt {
                pos,
                op: self.assignment(true)?,
            }
        } else {
            self.statement(0)?
        };
        Ok(Process { pos, kind, body })
    }

    fn events(&mut self) -> Result<Vec<Edge>, String> {
        self.require("@")?;
        self.require("(")?;
        let mut edges = Vec::new();
        loop {
            let trigger = if self.take("posedge") {
                Trigger::Rise
            } else if self.take("negedge") {
                Trigger::Fall
            } else {
                Trigger::Change
            };
            let name = self.name()?.to_owned();
            edges.push(Edge { trigger, name });
            if self.take(")") {
                return Ok(edges);
            }
            if !self.take("or") && !self.take(",") {
                return Err(format!(
                    "Expected event separator or ')', found '{}'.",
                    self.peek()
                ));
            }
        }
    }

    fn condition(&mut self) -> Result<Expr, String> {
        self.require("(")?;
        let expr = Expr::parse(&mut self.words)?;
        self.require(")")?;
        Ok(expr)
    }

    fn statement(&mut self, depth: usize) -> Result<Stmt, String> {
        if depth >= 40 {
            return Err("Statement nesting exceeds 40 levels.".into());
        }
        let pos = self.pos();
        let op = match self.peek() {
            "begin" => {
                self.require("begin")?;
                let mut statements = Vec::new();
                while !self.take("end") {
                    statements.push(self.statement(depth + 1)?);
                }
                Op::Block(statements)
            }
            "if" => {
                self.require("if")?;
                let test = self.condition()?;
                let yes = Box::new(self.statement(depth + 1)?);
                let no = if self.take("else") {
                    Some(Box::new(self.statement(depth + 1)?))
                } else {
                    None
                };
                Op::If(test, yes, no)
            }
            "repeat" => {
                self.require("repeat")?;
                self.require("(")?;
                let count = self.number()?;
                if count > 1_000_000 {
                    return Err("repeat exceeds 1000000 iterations.".into());
                }
                self.require(")")?;
                Op::Repeat(count, Box::new(self.statement(depth + 1)?))
            }
            "forever" => {
                self.require("forever")?;
                Op::Forever(Box::new(self.statement(depth + 1)?))
            }
            "#" => Op::Delay(self.delay(false)?, Box::new(self.statement(depth + 1)?)),
            "@" => Op::Wait(self.events()?, Box::new(self.statement(depth + 1)?)),
            "assert" => {
                self.require("assert")?;
                let condition = self.condition()?;
                let failure = if self.take("else") {
                    if !matches!(self.peek(), "$fatal" | "$error") {
                        return Err(format!(
                            "Expected $fatal or $error, found '{}'.",
                            self.peek()
                        ));
                    }
                    Some(self.message()?)
                } else {
                    self.require(";")?;
                    None
                };
                Op::Assert(condition, failure)
            }
            "$finish" => {
                self.require("$finish")?;
                if self.take("(") {
                    if matches!(self.peek(), "0" | "1" | "2") {
                        self.words = &self.words[1..];
                    }
                    self.require(")")?;
                }
                self.require(";")?;
                Op::Finish
            }
            word if word.starts_with('$') => Op::Print(self.message()?),
            ";" => {
                self.require(";")?;
                Op::Empty
            }
            _ => self.assignment(false)?,
        };
        Ok(Stmt { pos, op })
    }

    fn assignment(&mut self, continuous: bool) -> Result<Op, String> {
        let name = self.name()?.to_owned();
        let nonblocking = if !continuous && let ["<", "=", ..] = self.words {
            if self.words[0].as_ptr().addr() + 1 != self.words[1].as_ptr().addr() {
                return Err("Expected contiguous '<=' for nonblocking assignment.".into());
            }
            self.words = &self.words[2..];
            true
        } else {
            self.require("=")?;
            false
        };
        let delay_ps = if !continuous && self.peek() == "#" {
            self.delay(false)?
        } else {
            0
        };
        let value = Expr::parse(&mut self.words)?;
        self.require(";")?;
        Ok(Op::Assign {
            name,
            value,
            nonblocking,
            delay_ps,
        })
    }

    fn message(&mut self) -> Result<Message, String> {
        let kind = match self.peek() {
            "$display" => Task::Display,
            "$error" => Task::Error,
            "$fatal" => Task::Fatal,
            task => return Err(format!("Unsupported system task '{task}'.")),
        };
        self.words = &self.words[1..];
        let mut text = String::new();
        let mut args = Vec::new();
        if self.take("(") && !self.take(")") {
            let status = kind == Task::Fatal && matches!(self.peek(), "0" | "1" | "2");
            if status {
                self.words = &self.words[1..];
            }
            if !status || self.take(",") {
                if self.peek().starts_with('"') || kind != Task::Display {
                    text = string(self.peek())?;
                    self.words = &self.words[1..];
                } else {
                    args.push(self.argument()?);
                }
                while self.take(",") {
                    args.push(self.argument()?);
                }
            }
            self.require(")")?;
        }
        self.require(";")?;
        Ok(Message { kind, text, args })
    }

    fn argument(&mut self) -> Result<Argument, String> {
        if self.take("$time") {
            if self.take("(") {
                self.require(")")?;
            }
            Ok(Argument::Time)
        } else {
            Expr::parse(&mut self.words).map(Argument::Value)
        }
    }
}

fn string(token: &str) -> Result<String, String> {
    let Some(source) = token.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return Err(format!("Expected a quoted message, found '{token}'."));
    };
    let mut chars = source.chars();
    let mut text = String::new();
    while let Some(c) = chars.next() {
        text.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some(ch @ ('\\' | '"')) => ch,
                _ => return Err("Unsupported escape in message.".into()),
            },
            '\n' | '\r' => return Err("Unescaped newline in message.".into()),
            _ => c,
        });
    }
    Ok(text)
}
