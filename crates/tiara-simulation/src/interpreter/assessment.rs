//! Typed assessment output. Keep the unrounded quantities separate from
//! Print and saved result text, neither of which can submit a solution.
use super::{Bindings, Expr, Frame, Options, Result, Runtime, START, Token, parser, real};
use std::sync::atomic::AtomicBool;

pub(super) struct Request<'s> {
    pub(super) value: (Expr<'s>, String),
    pub(super) phase: Option<(Expr<'s>, String)>,
    pub(super) submit: bool,
}

#[derive(Clone, Debug)]
pub struct AssessmentResult {
    pub value: f64,
    pub unit: String,
    pub phase: Option<(f64, String)>,
    pub submit: bool,
}

/// Run a student program with fresh variables and the normal runtime limits.
/// A caller receives one requested result only after the entire program succeeds.
/// # Errors
/// Returns diagnostics for invalid programs, resource limits or missing or
/// ambiguous assessment results.
pub fn run_assessment(source: &str, bindings: &Bindings) -> Result<AssessmentResult> {
    let program = parser::compile_assessment(source)?;
    let options = Options::default();
    let cancelled = AtomicBool::new(false);
    let mut machine = Runtime::new(&program, bindings, &options, &cancelled);
    let mut frame = Frame::default();
    machine.execute(&program.body, &mut frame)?;
    frame
        .assessment
        .ok_or_else(|| START.error("Use Result or Submit for DC, or Result2 or Submit2 for AC."))
}

impl Runtime<'_> {
    pub(super) fn assess(
        &mut self,
        at: Token<'_>,
        request: &Request<'_>,
        frame: &mut Frame,
    ) -> Result<()> {
        if frame.depth != 0 || self.sampling != 0 {
            return Err(at.error("Produce the answer in the main program, outside functions."));
        }
        if frame.assessment.is_some() {
            return Err(at.error("Return exactly one answer per run."));
        }
        let value = real(at, self.value(&request.value.0, frame)?)?;
        let phase = if let Some((expression, unit)) = &request.phase {
            Some((real(at, self.value(expression, frame)?)?, unit.clone()))
        } else {
            None
        };
        frame.assessment = Some(AssessmentResult {
            value,
            unit: request.value.1.clone(),
            phase,
            submit: request.submit,
        });
        Ok(())
    }
}
