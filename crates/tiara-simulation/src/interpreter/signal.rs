//! Compile once per excitation. All samples share the normal execution budget.
use super::{
    AtomicBool, Bindings, Options, Program, Result, Runtime, START, Token, compile, finite, real,
};

#[cfg(test)]
mod tests;

pub struct SignalProgram<'a>(Program<'a>);

const SIGNAL: Token<'static> = Token {
    text: "Signal",
    ..START
};

impl<'a> SignalProgram<'a> {
    /// Compile the generator entry point and any auxiliary functions.
    ///
    /// # Errors
    /// Rejects syntax errors, executable top-level statements and missing or
    /// incorrectly declared entry points.
    pub fn compile(source: &'a str) -> Result<Self> {
        let program = compile(source, false)?;
        if let Some(statement) = program.body.first() {
            return Err(statement
                .start
                .error("Only function definitions are allowed in a signal program."));
        }
        if program
            .functions
            .get("signal")
            .is_none_or(|f| f.parameters.len() != 1)
        {
            return Err(START.error("Define Function Signal(t) with one time argument."));
        }
        Ok(Self(program))
    }

    // Solver trial steps may be retried or evaluated out of order. Give each
    // evaluation its own bounded runtime, retaining only the compiled syntax.
    pub(crate) fn at(&self, time: f64, bindings: &Bindings) -> Result<f64> {
        let options = Options::default();
        let cancelled = AtomicBool::new(false);
        let mut runtime = Runtime::new(&self.0, bindings, &options, &cancelled);
        runtime.sampling = 1;
        evaluate(&mut runtime, time)
    }

    /// Return the signal level before DC bias at each time in seconds.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid times, complex or non-finite output,
    /// side effects, cancellation and exhausted execution budgets.
    pub fn sample(
        &self,
        times: impl IntoIterator<Item = f64>,
        bindings: &Bindings,
        cancelled: &AtomicBool,
    ) -> Result<Vec<[f64; 2]>> {
        let options = Options::default();
        let mut runtime = Runtime::new(&self.0, bindings, &options, cancelled);
        runtime.sampling = 1;
        let mut points = Vec::new();
        for t in times {
            points.push([t, evaluate(&mut runtime, t)?]);
        }
        Ok(points)
    }

    /// Generate a bounded, uniformly spaced preview, including both endpoints.
    ///
    /// # Errors
    /// Rejects negative, degenerate or non-finite time ranges, excessive sample
    /// counts and any failure evaluating the requested samples.
    pub fn preview(
        &self,
        start: f64,
        end: f64,
        subdivisions: u32,
        bindings: &Bindings,
        cancelled: &AtomicBool,
    ) -> Result<Vec<[f64; 2]>> {
        if !(start >= 0.0 && end.is_finite() && start < end && (1..=1000).contains(&subdivisions)) {
            return Err(START.error("Use increasing, non-negative times and 1 to 1000 intervals."));
        }
        let times = (0..=subdivisions).map(|i| {
            if i == subdivisions {
                end
            } else {
                (end - start).mul_add(f64::from(i) / f64::from(subdivisions), start)
            }
        });
        let result = self.sample(times, bindings, cancelled)?;
        if !result.is_sorted_by(|a, b| a[0] < b[0]) {
            return Err(START.error("Sample times are indistinguishable. Increase the time range."));
        }
        Ok(result)
    }
}

fn evaluate(runtime: &mut Runtime<'_>, time: f64) -> Result<f64> {
    runtime.step(SIGNAL)?;
    let value = runtime.call(SIGNAL, &[finite(SIGNAL, time)?.into()], 0)?;
    finite(SIGNAL, real(SIGNAL, value)?)
}
