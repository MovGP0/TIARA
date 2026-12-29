use super::{Argument, Id, Kernel, Message, Position, Task, diagnostic};
use std::fmt::Write;

impl Kernel<'_> {
    pub(super) fn summary(&self, name: &str) -> String {
        let reason = if self.done { "Stopped" } else { "Ran to end" };
        let time = if self.done { self.now } else { self.end };
        format!(
            "Top: {name}  ·  {reason} at {time} ps\nAssertions: {} passed, {} failed  ·  Errors: {}\n{}",
            self.passed, self.failed, self.errors, self.report
        )
    }

    pub(super) fn output(
        &mut self,
        id: Id,
        pos: Position,
        message: Option<&Message>,
        assertion: bool,
    ) -> Result<(), String> {
        let kind = message.map_or(Task::Error, |m| m.kind);
        let mut line = String::new();
        if let Some(message) = message {
            let mut chars = message.text.chars().peekable();
            let mut args = message.args.iter();
            while let Some(c) = chars.next() {
                if c != '%' {
                    line.push(c);
                    continue;
                }
                if chars.next_if_eq(&'%').is_some() {
                    line.push('%');
                    continue;
                }
                let short = chars.next_if_eq(&'0').is_some();
                let format = chars
                    .next()
                    .ok_or("Missing format after '%'.")?
                    .to_ascii_lowercase();
                let arg = args
                    .next()
                    .ok_or("Missing SystemVerilog format argument.")?;
                let value = self.format_arg(id, arg, format)?;
                if short && matches!(format, 'b' | 'h' | 'o') {
                    let trimmed = value.trim_start_matches('0');
                    line.push_str(if trimmed.is_empty() { "0" } else { trimmed });
                } else {
                    line.push_str(&value);
                }
            }
            for arg in args {
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(&self.format_arg(id, arg, 'd')?);
            }
        }
        if self.report.len() + line.len() > 256 * 1024 {
            return Err("SystemVerilog report exceeds 256 KiB. Shorten the run.".into());
        }
        if kind == Task::Display && !assertion {
            self.report.push_str(&line);
            self.report.push('\n');
        } else {
            if !assertion {
                self.errors += 1;
            }
            let label = if assertion {
                "Assertion failed"
            } else if kind == Task::Fatal {
                "$fatal"
            } else {
                "$error"
            };
            let why = format!("{label} at {} ps. {line}", self.now);
            let _ = writeln!(self.report, "{}", diagnostic(pos, why.trim()));
            self.done = kind == Task::Fatal;
        }
        Ok(())
    }

    fn format_arg(&mut self, id: Id, arg: &Argument, format: char) -> Result<String, String> {
        let thread = &self.threads[id];
        match arg {
            Argument::Value(expr) if matches!(format, 'b' | 'd' | 'h' | 'o') => {
                Ok(self.eval(thread.scope, expr, None)?.format(format))
            }
            Argument::Time if matches!(format, 'd' | 't') => {
                let unit = thread.unit_ps;
                let time = (self.now + unit / 2) / unit;
                Ok(if format == 't' {
                    time * (unit / self.precision)
                } else {
                    time
                }
                .to_string())
            }
            _ => Err(format!(
                "Unsupported SystemVerilog format '%{format}' for this argument."
            )),
        }
    }
}
