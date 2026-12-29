//! Synthesize the single-clock process idioms the timing engine can execute.
//! Reset and capture must drive exactly the same bits. Implicit enables,
//! additional branches and delayed sequential assignments are not inferred.
use super::{Parser, Scalar};
use crate::hdl::{Register, Reset, Statement};
use std::collections::{BTreeMap, BTreeSet};

type Resets = BTreeMap<usize, (Reset, Statement)>;

impl Parser<'_, '_> {
    pub(super) fn process(&mut self, label: Option<&str>) -> Result<(), String> {
        self.require("(")?;
        let all = self.take("all");
        let mut sensitivity = BTreeSet::new();
        if !all {
            loop {
                let net = self.control()?;
                if !sensitivity.insert(net) {
                    return Err("Repeated process sensitivity signal.".into());
                }
                if !self.take(",") {
                    break;
                }
            }
        }
        self.require(")")?;
        self.take("is");
        self.require("begin")?;
        if !self.take("if") {
            return Err(format!(
                "Processes must start with an edge or reset condition, found '{}'.",
                self.peek()
            ));
        }
        let condition = self
            .words
            .strip_prefix(&["("])
            .unwrap_or(self.words)
            .first()
            .copied()
            .unwrap_or("");
        let asynchronous = !condition.eq_ignore_ascii_case("rising_edge")
            && !condition.eq_ignore_ascii_case("falling_edge");
        let mut resets = if asynchronous {
            let reset = self.reset(true, &sensitivity, all)?;
            self.require("elsif")?;
            Some(reset)
        } else {
            None
        };
        let grouped = self.take("(");
        let rising = self.take("rising_edge");
        if !rising {
            self.require("falling_edge")?;
        }
        self.require("(")?;
        let clock = self.control()?;
        if !all && !sensitivity.contains(&clock) {
            return Err("The clock must appear in the process sensitivity list.".into());
        }
        self.require(")")?;
        if grouped {
            self.require(")")?;
        }
        self.require("then")?;
        let synchronous = !asynchronous && self.take("if");
        if synchronous {
            resets = Some(self.reset(false, &sensitivity, all)?);
            self.require("else")?;
        }
        self.capture(clock, rising, resets)?;
        if synchronous {
            self.end_if()?;
        }
        self.end_if()?;
        self.require("end")?;
        self.require("process")?;
        if let Some(name) = label {
            self.take(name);
        }
        self.require(";")
    }

    fn control(&mut self) -> Result<usize, String> {
        let signal = self.selection()?;
        if signal.vector {
            return Err(
                "Use a scalar signal or a single bit for the clock, reset or sensitivity list."
                    .into(),
            );
        }
        Ok(signal.nets[0])
    }

    fn end_if(&mut self) -> Result<(), String> {
        self.require("end")?;
        self.require("if")?;
        self.require(";")
    }

    fn reset(
        &mut self,
        asynchronous: bool,
        sensitivity: &BTreeSet<usize>,
        all: bool,
    ) -> Result<Resets, String> {
        let grouped = self.take("(");
        let net = self.control()?;
        if asynchronous && !all && !sensitivity.contains(&net) {
            return Err(
                "The asynchronous reset must appear in the process sensitivity list.".into(),
            );
        }
        self.require("=")?;
        let active_high = self.take("'1'");
        if !active_high {
            self.require("'0'")?;
        }
        if grouped {
            self.require(")")?;
        }
        self.require("then")?;
        let mut resets = BTreeMap::new();
        while !self
            .peek()
            .eq_ignore_ascii_case(if asynchronous { "elsif" } else { "else" })
        {
            let (pos, target) = self.target()?;
            let (vector, bits) = self
                .literal(&target)?
                .ok_or("Reset assignments require constant binary literals.")?;
            target.compatible(vector, bits.len())?;
            self.require(";")?;
            for (output, value) in target.nets.into_iter().zip(bits) {
                let reset = Reset {
                    net,
                    active_high,
                    asynchronous,
                    value,
                };
                if resets
                    .insert(output, (reset, pos.statement(output)))
                    .is_some()
                {
                    self.error_at = Some(pos);
                    return Err("Repeated reset assignment to the same bit.".into());
                }
            }
        }
        if resets.is_empty() {
            return Err("Missing reset assignment.".into());
        }
        Ok(resets)
    }

    fn capture(
        &mut self,
        clock: usize,
        rising: bool,
        mut resets: Option<Resets>,
    ) -> Result<(), String> {
        let before = self.design.registers.len();
        while !self.peek().eq_ignore_ascii_case("end") {
            let (pos, target) = self.target()?;
            let bits = self.data(&target)?;
            if self.peek().eq_ignore_ascii_case("after") {
                return Err("Delayed assignments after a clock edge are unsupported.".into());
            }
            self.require(";")?;
            for (output, data) in target.nets.into_iter().zip(bits) {
                let (reset, reset_statement) = if let Some(values) = &mut resets {
                    let Some(reset) = values.remove(&output) else {
                        self.error_at = Some(pos);
                        return Err(
                            "Reset and clocked assignments must drive the same bits once.".into(),
                        );
                    };
                    (Some(reset.0), Some(reset.1))
                } else {
                    (None, None)
                };
                self.design.statements.push(pos.statement(output));
                self.design.registers.push(Register {
                    clock,
                    rising,
                    data,
                    output,
                    reset,
                    reset_statement,
                    initial_low: target.element == Scalar::Bit,
                });
            }
        }
        if self.design.registers.len() == before {
            return Err("Missing clocked assignment.".into());
        }
        if resets.is_some_and(|values| !values.is_empty()) {
            return Err("Reset and clocked assignments must drive the same bits once.".into());
        }
        Ok(())
    }
}
